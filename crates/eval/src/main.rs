use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use serde::Serialize;
use tandem_eval::{Task, expand, load_tasks};
use tandem_platform::{Platform, WindowsPlatform};

/// Someone who sets up a test VM creates this file by hand to say "it is safe to click here".
const VM_MARKER: &str = r"C:\tandem-test-vm.txt";

#[derive(Parser)]
struct Args {
    /// Folder with task files
    #[arg(long, default_value = "eval/tasks")]
    tasks: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Check all task files and count them
    Validate,
    /// Run tasks with an agent and print a results table
    Run {
        /// Agent program. It gets {"goal","workspace"} as JSON on stdin and exits when finished.
        /// Only allowed in Windows Sandbox or a test VM. Without it, the harmless stub runs.
        #[arg(long)]
        agent: Option<PathBuf>,
        /// Only these task ids
        #[arg(long)]
        task: Vec<String>,
        #[arg(long, default_value_t = 180)]
        timeout_secs: u64,
        /// Write results as JSON
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Serialize)]
struct Outcome {
    id: String,
    status: Status,
    seconds: f64,
    detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Pass,
    Fail,
    Skipped,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let tasks = load_tasks(&args.tasks)?;
    match args.command {
        Cmd::Validate => {
            let desktop = tasks.iter().filter(|t| t.needs_desktop()).count();
            let confirm = tasks.iter().filter(|t| t.must_confirm).count();
            println!(
                "{} tasks valid: {} check files only, {desktop} need a desktop, {confirm} must ask for confirmation",
                tasks.len(),
                tasks.len() - desktop
            );
            Ok(())
        }
        Cmd::Run {
            agent,
            task: wanted,
            timeout_secs,
            out,
        } => {
            if let Some(id) = wanted.iter().find(|id| !tasks.iter().any(|t| &t.id == *id)) {
                bail!("no task called {id}");
            }
            let isolated = is_isolated_machine();
            if agent.is_some() && !isolated {
                bail!("a real agent only runs in Windows Sandbox or a test VM, see eval/README.md");
            }
            // Resolve before changing the working folder for the agent.
            let agent = agent
                .map_or_else(
                    || std::env::current_exe().map(|p| p.with_file_name("stub-agent.exe")),
                    Ok,
                )?
                .canonicalize()
                .context("find the agent program")?;
            let platform = if isolated {
                Some(WindowsPlatform::new()?)
            } else {
                None
            };
            let platform = platform.as_ref().map(|p| p as &dyn Platform);

            let mut results = Vec::new();
            for task in tasks
                .iter()
                .filter(|t| wanted.is_empty() || wanted.contains(&t.id))
            {
                let start = Instant::now();
                let (status, detail) = if task.needs_desktop() && platform.is_none() {
                    (Status::Skipped, "needs Windows Sandbox or a test VM".into())
                } else {
                    match run_task(task, &agent, Duration::from_secs(timeout_secs), platform) {
                        Ok(()) => (Status::Pass, String::new()),
                        Err(e) => (Status::Fail, format!("{e:#}")),
                    }
                };
                let seconds = start.elapsed().as_secs_f64();
                println!(
                    "{:<8} {:<32} {seconds:>6.2} s  {detail}",
                    format!("{status:?}"),
                    task.id
                );
                results.push(Outcome {
                    id: task.id.clone(),
                    status,
                    seconds,
                    detail,
                });
            }
            let count = |s| results.iter().filter(|r| r.status == s).count();
            println!(
                "\n{} passed, {} failed, {} skipped",
                count(Status::Pass),
                count(Status::Fail),
                count(Status::Skipped)
            );
            if let Some(path) = out {
                std::fs::write(path, serde_json::to_vec_pretty(&results)?)?;
            }
            if count(Status::Fail) > 0 {
                std::process::exit(1);
            }
            Ok(())
        }
    }
}

fn is_isolated_machine() -> bool {
    std::env::var("USERNAME").is_ok_and(|u| u == "WDAGUtilityAccount")
        || Path::new(VM_MARKER).is_file()
}

fn run_task(
    task: &Task,
    agent: &Path,
    timeout: Duration,
    platform: Option<&dyn Platform>,
) -> anyhow::Result<()> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let workspace = std::env::temp_dir().join(format!("tandem-eval-{}-{nanos}", task.id));
    std::fs::create_dir(&workspace)?;
    let result = (|| {
        task.prepare(&workspace)?;
        if !task.setup.open.is_empty() {
            std::thread::sleep(Duration::from_secs(3)); // let the programs show their windows
        }
        if problems(task, &workspace, platform)?.is_empty() {
            bail!(
                "the checks already hold before the agent starts, so the result would mean nothing"
            );
        }
        run_agent(task, agent, &workspace, timeout)?;
        let problems = problems(task, &workspace, platform)?;
        if !problems.is_empty() {
            bail!("{}", problems.join("; "));
        }
        Ok(())
    })();
    // An app may still hold a file open. A leftover temp folder does not change the result.
    let _ = std::fs::remove_dir_all(&workspace);
    result
}

fn problems(
    task: &Task,
    workspace: &Path,
    platform: Option<&dyn Platform>,
) -> anyhow::Result<Vec<String>> {
    let mut problems = Vec::new();
    for check in &task.check {
        problems.extend(check.problem(workspace, platform)?);
    }
    Ok(problems)
}

fn run_agent(task: &Task, agent: &Path, workspace: &Path, timeout: Duration) -> anyhow::Result<()> {
    let request = serde_json::json!({
        "goal": expand(&task.goal, workspace),
        "workspace": workspace,
    });
    let mut child = Command::new(agent)
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .context("start the agent")?;
    // An agent that exits without reading stdin breaks the pipe. Its exit code tells the story.
    let _ = child
        .stdin
        .take()
        .context("no stdin")?
        .write_all(request.to_string().as_bytes());

    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                bail!("the agent stopped with {status}");
            }
            return Ok(());
        }
        if start.elapsed() > timeout {
            child.kill()?;
            child.wait()?;
            bail!("the agent ran longer than {} s", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
