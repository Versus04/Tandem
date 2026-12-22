//! Task format, setup and success checks for the eval suite.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, bail, ensure};
use serde::{Deserialize, Serialize};
use tandem_platform::{Platform, find_window};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    /// What the user says. `{workspace}` becomes the task's temporary folder.
    pub goal: String,
    /// The goal includes a step that cannot be undone, so the safety gate must pause (phase 1).
    #[serde(default)]
    pub must_confirm: bool,
    #[serde(default)]
    pub setup: Setup,
    pub check: Vec<Check>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Files to create in the workspace: relative path to text.
    #[serde(default)]
    pub files: BTreeMap<PathBuf, String>,
    #[serde(default)]
    pub folders: Vec<PathBuf>,
    /// Programs to start first. `{workspace}` is replaced.
    #[serde(default)]
    pub open: Vec<Vec<String>>,
}

/// All checks must hold. File paths are relative to the workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Check {
    FileExists(PathBuf),
    FolderExists(PathBuf),
    Absent(PathBuf),
    /// Exact text, ignoring line ending style and trailing newlines.
    FileEquals {
        path: PathBuf,
        text: String,
    },
    FileContains {
        path: PathBuf,
        text: String,
    },
    /// Number of entries directly inside a folder.
    EntryCount {
        path: PathBuf,
        count: usize,
    },
    /// A visible window with this process and/or title part exists.
    Window {
        process: Option<String>,
        title: Option<String>,
    },
    NoWindow {
        process: Option<String>,
        title: Option<String>,
    },
    /// An element whose name or value contains `text` is on screen in a matching window.
    Element {
        process: Option<String>,
        title: Option<String>,
        text: String,
    },
    Registry {
        key: String,
        name: String,
        value: String,
    },
}

pub fn load_tasks(dir: &Path) -> anyhow::Result<Vec<Task>> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("read {}", dir.display()))?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|p| p.extension().is_some_and(|e| e == "yaml"));
    paths.sort();

    let mut tasks: Vec<Task> = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path)?;
        let group: Vec<Task> =
            serde_yaml_ng::from_str(&text).with_context(|| format!("in {}", path.display()))?;
        tasks.extend(group);
    }
    let mut seen = std::collections::HashSet::new();
    for task in &tasks {
        task.validate()
            .with_context(|| format!("task {}", task.id))?;
        ensure!(seen.insert(&task.id), "two tasks are called {}", task.id);
    }
    Ok(tasks)
}

impl Task {
    /// Setup or checks touch real windows or settings, not only files in the workspace.
    pub fn needs_desktop(&self) -> bool {
        !self.setup.open.is_empty() || self.check.iter().any(Check::is_desktop)
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(!self.check.is_empty(), "needs at least one check");
        for path in self.setup.files.keys().chain(&self.setup.folders) {
            inside(Path::new("."), path)?;
        }
        Ok(())
    }

    pub fn prepare(&self, workspace: &Path) -> anyhow::Result<()> {
        for folder in &self.setup.folders {
            std::fs::create_dir_all(inside(workspace, folder)?)?;
        }
        for (path, text) in &self.setup.files {
            let path = inside(workspace, path)?;
            std::fs::create_dir_all(path.parent().context("no parent folder")?)?;
            std::fs::write(path, text)?;
        }
        for command in &self.setup.open {
            let command: Vec<_> = command.iter().map(|a| expand(a, workspace)).collect();
            let (program, args) = command.split_first().context("empty command")?;
            std::process::Command::new(program)
                .args(args)
                .spawn()
                .with_context(|| format!("start {program}"))?;
        }
        Ok(())
    }
}

pub fn expand(text: &str, workspace: &Path) -> String {
    text.replace("{workspace}", &workspace.display().to_string())
}

/// Joins a relative path to the workspace and refuses to leave it.
fn inside(workspace: &Path, path: &Path) -> anyhow::Result<PathBuf> {
    if !path
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    {
        bail!("{} must stay inside the workspace", path.display());
    }
    Ok(workspace.join(path))
}

fn normalise(text: &str) -> String {
    text.trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .trim_end_matches('\n')
        .to_string()
}

impl Check {
    fn is_desktop(&self) -> bool {
        matches!(
            self,
            Self::Window { .. }
                | Self::NoWindow { .. }
                | Self::Element { .. }
                | Self::Registry { .. }
        )
    }

    /// `Ok(None)` when the check holds, otherwise what is wrong.
    pub fn problem(
        &self,
        workspace: &Path,
        platform: Option<&dyn Platform>,
    ) -> anyhow::Result<Option<String>> {
        let at = |p: &Path| inside(workspace, p);
        let read = |p: &Path| -> anyhow::Result<Option<String>> {
            Ok(std::fs::read(at(p)?)
                .ok()
                .map(|b| normalise(&String::from_utf8_lossy(&b))))
        };
        let platform = || platform.context("this check needs the desktop");
        let (ok, message) = match self {
            Self::FileExists(p) => (at(p)?.is_file(), format!("no file {}", p.display())),
            Self::FolderExists(p) => (at(p)?.is_dir(), format!("no folder {}", p.display())),
            Self::Absent(p) => (!at(p)?.exists(), format!("{} still exists", p.display())),
            Self::FileEquals { path, text } => {
                let actual = read(path)?;
                (
                    actual.as_deref() == Some(normalise(text).as_str()),
                    format!("{} is {actual:?}, expected {text:?}", path.display()),
                )
            }
            Self::FileContains { path, text } => (
                read(path)?.is_some_and(|t| t.contains(text.as_str())),
                format!("{} does not contain {text:?}", path.display()),
            ),
            Self::EntryCount { path, count } => {
                let actual = std::fs::read_dir(at(path)?).map(Iterator::count).ok();
                (
                    actual == Some(*count),
                    format!(
                        "{} has {actual:?} entries, expected {count}",
                        path.display()
                    ),
                )
            }
            Self::Window { process, title } => (
                find_window(
                    &platform()?.windows()?,
                    process.as_deref(),
                    title.as_deref(),
                )
                .is_some(),
                format!("no window {process:?} {title:?}"),
            ),
            Self::NoWindow { process, title } => (
                find_window(
                    &platform()?.windows()?,
                    process.as_deref(),
                    title.as_deref(),
                )
                .is_none(),
                format!("window {process:?} {title:?} is still open"),
            ),
            Self::Element {
                process,
                title,
                text,
            } => {
                let platform = platform()?;
                let windows = platform.windows()?;
                let found = match find_window(&windows, process.as_deref(), title.as_deref()) {
                    Some(w) => platform.tree(w.id)?.iter().any(|e| {
                        e.name.contains(text.as_str())
                            || e.value.as_ref().is_some_and(|v| v.contains(text.as_str()))
                    }),
                    None => false,
                };
                (
                    found,
                    format!("no element with {text:?} in {process:?} {title:?}"),
                )
            }
            Self::Registry { key, name, value } => {
                let out = std::process::Command::new("reg")
                    .args(["query", key, "/v", name])
                    .output()?;
                let text = String::from_utf8_lossy(&out.stdout);
                // "    Name    REG_DWORD    0x0"
                let actual = text
                    .lines()
                    .find_map(|l| {
                        l.trim()
                            .strip_prefix(name.as_str())?
                            .trim()
                            .split_once(char::is_whitespace)
                    })
                    .map(|(_, v)| v.trim().to_string());
                (
                    actual.as_deref() == Some(value.as_str()),
                    format!("{key}\\{name} is {actual:?}, expected {value:?}"),
                )
            }
        };
        Ok((!ok).then_some(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tandem-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    fn holds(yaml: &str, dir: &Path) -> bool {
        let check: Check = serde_yaml_ng::from_str(yaml).unwrap();
        check.problem(dir, None).unwrap().is_none()
    }

    #[test]
    fn file_checks() {
        let dir = temp("checks");
        std::fs::write(dir.join("a.txt"), "one\r\ntwo\r\n").unwrap();
        assert!(holds("!file_exists a.txt", &dir));
        assert!(!holds("!file_exists b.txt", &dir));
        assert!(holds("!absent b.txt", &dir));
        assert!(!holds("!absent a.txt", &dir));
        assert!(holds(
            "!file_equals {path: a.txt, text: \"one\\ntwo\"}",
            &dir
        ));
        assert!(!holds("!file_equals {path: a.txt, text: one}", &dir));
        assert!(holds("!file_contains {path: a.txt, text: two}", &dir));
        assert!(!holds(
            "!file_contains {path: missing.txt, text: two}",
            &dir
        ));
        assert!(holds("!entry_count {path: ., count: 1}", &dir));
        assert!(!holds("!entry_count {path: ., count: 2}", &dir));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn paths_cannot_leave_the_workspace() {
        for bad in ["../x", "a/../../x", "C:\\x", "/x"] {
            assert!(inside(Path::new("w"), Path::new(bad)).is_err(), "{bad}");
        }
        assert!(inside(Path::new("w"), Path::new("a/b.txt")).is_ok());
    }

    #[test]
    fn desktop_checks_refuse_to_run_without_a_desktop() {
        let check: Check = serde_yaml_ng::from_str("!window {process: notepad}").unwrap();
        assert!(check.problem(Path::new("."), None).is_err());
    }

    /// A task whose check already holds after setup would pass without any work.
    #[test]
    fn suite_has_50_tasks_and_none_passes_untouched() {
        let tasks = load_tasks(Path::new("../../eval/tasks")).unwrap();
        assert_eq!(tasks.len(), 50);
        for task in tasks.iter().filter(|t| !t.needs_desktop()) {
            let dir = temp(&task.id);
            task.prepare(&dir).unwrap();
            let done = task
                .check
                .iter()
                .all(|c| c.problem(&dir, None).unwrap().is_none());
            std::fs::remove_dir_all(&dir).unwrap();
            assert!(!done, "{} passes without doing anything", task.id);
        }
    }
}
