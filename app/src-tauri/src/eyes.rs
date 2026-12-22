//! Read-only view of open windows. One thread owns UI Automation, because its objects
//! must stay on the thread that made them.

use std::sync::mpsc::{Receiver, Sender, channel};

use anyhow::{Context, bail};
use serde::Serialize;
use tandem_planner::{ScreenItem, screen_items};
use tandem_platform::{Element, Platform, WindowId, WindowInfo, WindowsPlatform};

/// Tandem never reads these: password managers, consoles and system tools.
const ALWAYS_BLOCKED: [&str; 17] = [
    "1password", "bitwarden", "keepass", "keepassxc", "lastpass", "dashlane", "protonpass",
    "cmd", "powershell", "pwsh", "windowsterminal", "conhost", "regedit", "mmc", "taskmgr",
    "credentialuibroker", "consent",
];
const MAX_ROWS: usize = 200;

#[derive(Serialize)]
pub struct OpenApp {
    window: isize,
    title: String,
    process: String,
    blocked: bool,
}

#[derive(Serialize)]
pub struct Row {
    role: String,
    name: String,
    value: Option<String>,
    password: bool,
}

type Job = Box<dyn FnOnce(&anyhow::Result<WindowsPlatform>) + Send>;

pub struct Eyes(Sender<Job>);

impl Eyes {
    pub fn start() -> Self {
        let (tx, rx): (_, Receiver<Job>) = channel();
        std::thread::spawn(move || {
            let platform = WindowsPlatform::new();
            for job in rx {
                job(&platform);
            }
        });
        Self(tx)
    }

    fn ask<T: Send + 'static>(
        &self,
        f: impl FnOnce(&WindowsPlatform) -> anyhow::Result<T> + Send + 'static,
    ) -> anyhow::Result<T> {
        let (tx, rx) = channel();
        self.0.send(Box::new(move |platform| {
            let result = match platform {
                Ok(p) => f(p),
                Err(e) => Err(anyhow::anyhow!("{e:#}")),
            };
            let _ = tx.send(result);
        })).map_err(|_| anyhow::anyhow!("the screen reader stopped"))?;
        rx.recv().context("the screen reader stopped")?
    }

    pub fn open_apps(&self) -> anyhow::Result<Vec<OpenApp>> {
        self.ask(|p| {
            Ok(p.windows()?
                .into_iter()
                .filter(|w| !is_own_or_shell(w))
                .map(|w| OpenApp {
                    window: w.id.0,
                    blocked: is_blocked(&w.process),
                    title: w.title,
                    process: w.process,
                })
                .collect())
        })
    }

    pub fn read(&self, window: isize) -> anyhow::Result<Vec<Row>> {
        self.with_tree(window, |_, tree| rows(tree))
    }

    /// What the planner may learn about a window.
    pub fn look(&self, window: isize) -> anyhow::Result<(WindowInfo, Vec<ScreenItem>)> {
        self.with_tree(window, |info, tree| (info.clone(), screen_items(tree)))
    }

    /// The only way to a window's contents, so the block list always applies.
    fn with_tree<T: Send + 'static>(
        &self,
        window: isize,
        f: impl FnOnce(&WindowInfo, &Element) -> T + Send + 'static,
    ) -> anyhow::Result<T> {
        self.ask(move |p| {
            let windows = p.windows()?;
            let window = windows
                .iter()
                .find(|w| w.id == WindowId(window))
                .context("That window is closed.")?;
            if is_blocked(&window.process) {
                bail!("Tandem never reads {}.", window.process);
            }
            Ok(f(window, &p.tree(window.id)?))
        })
    }
}

fn stem(process: &str) -> String {
    process.to_lowercase().trim_end_matches(".exe").to_string()
}

/// An unknown process counts as blocked.
fn is_blocked(process: &str) -> bool {
    process.is_empty() || ALWAYS_BLOCKED.contains(&stem(process).as_str())
}

fn is_own_or_shell(w: &WindowInfo) -> bool {
    stem(&w.process) == "tandem" || (stem(&w.process) == "explorer" && w.title == "Program Manager")
}

fn rows(tree: &Element) -> Vec<Row> {
    tree.iter()
        .filter(|e| !e.offscreen && !e.rect.is_empty() && !e.name.trim().is_empty())
        .take(MAX_ROWS)
        .map(|e| Row {
            role: e.role.clone(),
            name: e.name.chars().take(120).collect(),
            value: e.value.as_ref().map(|v| v.chars().take(120).collect()),
            password: e.password,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_secrets_consoles_and_unknown() {
        for p in ["KeePassXC.exe", "WindowsTerminal.exe", "cmd.exe", "1Password.exe", ""] {
            assert!(is_blocked(p), "{p}");
        }
        for p in ["Notepad.exe", "chrome.exe", "explorer.exe"] {
            assert!(!is_blocked(p), "{p}");
        }
    }
}
