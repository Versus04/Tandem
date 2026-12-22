//! "Organize my downloads folder": read, show, move after a yes, undo.

use std::collections::HashSet;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tandem_platform::{Facts, Files, Kind};

use crate::journal::{self, Journal};
use crate::{Action, Approved, Gate, Made, Move, Place, Plan, Refused, is_inside, run, sort};

/// What the person sees before anything happens.
#[derive(Debug, Serialize)]
pub struct Preview {
    /// Send this back to approve exactly this plan.
    pub id: u32,
    pub path: String,
    pub groups: Vec<Group>,
    pub left: Vec<Left>,
    pub last: Option<Last>,
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub folder: String,
    /// The folder doesn't exist yet.
    pub new: bool,
    pub files: Vec<Listed>,
}

#[derive(Debug, Serialize)]
pub struct Listed {
    pub name: String,
    /// The new name, when the old one is taken in that folder.
    pub renamed: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Left {
    pub name: String,
    pub reason: String,
}

/// A run with files that can still go back.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Last {
    pub id: u64,
    pub files: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub name: String,
    /// True when something went wrong, false when Tandem chose to leave the file alone.
    pub failed: bool,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub moved: usize,
    pub problems: Vec<Problem>,
    /// Send this back to undo the run.
    pub undo: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct Undone {
    pub back: usize,
    pub problems: Vec<Problem>,
    /// Trying once more can help, for example after a file is closed.
    pub again: Option<Last>,
}

pub struct Organizer {
    files: Box<dyn Files>,
    folder: Option<PathBuf>,
    journals: PathBuf,
    /// Also keeps reading, moving and undoing from overlapping.
    gate: Mutex<Gate>,
}

impl Organizer {
    /// Without a `folder` the system says where Downloads is. `journals` is a folder of
    /// Tandem's own, for undo.
    pub fn new(files: Box<dyn Files>, folder: Option<PathBuf>, journals: PathBuf) -> Self {
        Self {
            files,
            folder,
            journals,
            gate: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads names, sizes and dates. Changes nothing.
    pub fn preview(&self) -> Result<Preview, String> {
        let mut gate = self.lock();
        let shown_path = match &self.folder {
            Some(folder) => folder.clone(),
            None => self
                .files
                .downloads()
                .map_err(|e| format!("Windows didn't say where your Downloads folder is. {e}"))?,
        };
        let unread = |e| format!("Tandem couldn't read your Downloads folder. {e}");
        let root = std::fs::canonicalize(&shown_path).map_err(unread)?;
        if root.parent().is_none() {
            return Err(
                "Your Downloads folder is a whole drive. Tandem only sorts a normal folder.".into(),
            );
        }
        let (plan, groups, left) = self.sort(root).map_err(unread)?;
        Ok(Preview {
            id: gate.show(plan),
            path: shown_path.display().to_string(),
            groups,
            left,
            last: journal::latest(&self.journals, &*self.files).map(|run| Last {
                id: run.id,
                files: run.left_to_undo(),
            }),
        })
    }

    fn sort(&self, root: PathBuf) -> io::Result<(Plan, Vec<Group>, Vec<Left>)> {
        let mut names = vec![];
        let mut left = vec![];
        for entry in std::fs::read_dir(&root)? {
            match entry?.file_name().into_string() {
                Ok(name) => names.push(name),
                Err(name) => left.push(Left {
                    name: name.to_string_lossy().into_owned(),
                    reason: "Its name has characters Tandem can't read".into(),
                }),
            }
        }
        names.sort_by_cached_key(|n| n.to_lowercase());
        let lower: HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();

        let mut found: Vec<(&str, String, Facts)> = vec![];
        for name in names {
            match self.place(&root, &name, &lower) {
                Ok((folder, facts)) => found.push((folder, name, facts)),
                // The folders that Tandem sorts into are not worth a mention.
                Err(reason) if reason == FOLDER && sort::folders().any(|f| f == name) => {}
                Err(reason) => left.push(Left { name, reason }),
            }
        }

        let mut plan = Plan {
            root,
            create: vec![],
            moves: vec![],
        };
        let mut groups = vec![];
        for folder in sort::folders() {
            let path = plan.root.join(folder);
            let mut mine = found.iter().filter(|f| f.0 == folder).peekable();
            if mine.peek().is_none() {
                continue;
            }
            let new = match self.files.inspect(&path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => true,
                _ if is_inside(&*self.files, &plan.root, &path) => false,
                _ => {
                    left.extend(mine.map(|(_, name, _)| Left {
                        name: name.clone(),
                        reason: format!("“{folder}” is a file or a link, not a normal folder"),
                    }));
                    continue;
                }
            };
            let mut taken = HashSet::new();
            let mut files = vec![];
            for (_, name, facts) in mine {
                let free = |n: &String| {
                    !taken.contains(&n.to_lowercase())
                        && (new || is_missing(&*self.files, &path.join(n)))
                };
                let names =
                    std::iter::once(name.clone()).chain((2..1000).map(|n| sort::numbered(name, n)));
                let Some(to) = names.into_iter().find(free) else {
                    left.push(Left {
                        name: name.clone(),
                        reason: format!("“{folder}” has too many files with this name"),
                    });
                    continue;
                };
                taken.insert(to.to_lowercase());
                files.push(Listed {
                    name: name.clone(),
                    renamed: (to != *name).then(|| to.clone()),
                });
                plan.moves.push(Move {
                    from: Place {
                        folder: None,
                        name: name.clone(),
                    },
                    to: Place {
                        folder: Some(folder.into()),
                        name: to,
                    },
                    size: facts.size,
                    modified: facts.modified,
                });
            }
            if files.is_empty() {
                continue;
            }
            if new {
                plan.create.push(folder.into());
            }
            groups.push(Group {
                folder: folder.into(),
                new,
                files,
            });
        }
        Ok((plan, groups, left))
    }

    /// Where a file goes, or why it stays.
    fn place(
        &self,
        root: &std::path::Path,
        name: &str,
        lower: &HashSet<String>,
    ) -> Result<(&'static str, Facts), String> {
        let facts = self
            .files
            .inspect(&root.join(name))
            .map_err(|_| "Windows wouldn't let Tandem check it")?;
        let reason = if facts.hidden {
            "Hidden or system file"
        } else if facts.cloud_only {
            "Only in the cloud, not on this computer"
        } else if facts.kind == Kind::Link {
            "A link to another place"
        } else if facts.kind == Kind::Folder {
            FOLDER
        } else if sort::is_shortcut(name) {
            "Shortcut"
        } else if sort::is_unfinished(name, |n| lower.contains(n)) {
            "Still downloading, or an unfinished download"
        } else if facts.size == 0 {
            "Empty, so it may still be downloading"
        } else if let Some(folder) = sort::folder_for(name) {
            return Ok((folder, facts));
        } else {
            "Tandem doesn't sort this type of file"
        };
        Err(reason.into())
    }

    /// Moves the files of the plan with this number, once. An error means nothing was moved.
    pub fn approve(&self, id: u32) -> Result<Report, String> {
        let mut gate = self.lock();
        let Some(mut approved) = gate.approve(id) else {
            return Err(
                "This list is out of date. Nothing was moved. Read the folder again.".into(),
            );
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let mut journal =
            Journal::create(&self.journals, &approved.plan.root, now).map_err(|e| {
                format!("Tandem couldn't save what it needs for undo, so nothing was moved. {e}")
            })?;

        let mut moved = 0;
        let mut problems = vec![];
        let mut used = HashSet::new();
        let moves = approved.plan.moves.clone();
        for (i, item) in moves.iter().enumerate() {
            let result = self
                .prepare(&mut approved, &mut journal, item)
                .and_then(|()| {
                    let number = journal
                        .moving(item)
                        .map_err(|_| (true, NO_JOURNAL.into()))?;
                    let result = run(&*self.files, &approved, Action::Move(i));
                    // If this can't be written, undo finds out by looking at the files.
                    let _ = journal.result(number, result.is_ok());
                    result.map_err(|r| explain(&r, item))
                });
            match result {
                Ok(()) => {
                    moved += 1;
                    used.insert(item.to.folder.clone());
                }
                Err((failed, reason)) => problems.push(Problem {
                    name: item.from.name.clone(),
                    failed,
                    reason,
                }),
            }
        }
        for (i, made) in approved.made.iter().enumerate() {
            if !used.contains(&Some(made.name.clone())) {
                let _ = run(&*self.files, &approved, Action::Remove(i));
            }
        }

        let undo = (moved > 0).then_some(journal.id);
        if undo.is_some() {
            journal::forget_old(&self.journals);
        } else {
            journal.forget();
        }
        Ok(Report {
            moved,
            problems,
            undo,
        })
    }

    /// Makes the folder for this file if the plan says so and it is not there yet.
    fn prepare(
        &self,
        approved: &mut Approved,
        journal: &mut Journal,
        item: &Move,
    ) -> Result<(), (bool, String)> {
        let Some(name) = &item.to.folder else {
            return Ok(());
        };
        let path = approved.plan.root.join(name);
        let Some(i) = approved.plan.create.iter().position(|n| n == name) else {
            return Ok(());
        };
        if !is_missing(&*self.files, &path) {
            return Ok(());
        }
        match run(&*self.files, approved, Action::Create(i)) {
            Ok(()) => {}
            // Someone else just made it. It is not ours to remove later.
            Err(Refused::Taken) => return Ok(()),
            Err(r) => return Err(explain(&r, item)),
        }
        if let Ok(facts) = self.files.inspect(&path) {
            let made = Made {
                name: name.clone(),
                created: facts.created,
            };
            // Without this record undo only leaves an empty folder behind.
            let _ = journal.made(&made);
            approved.add_made(made);
        }
        Ok(())
    }

    /// Puts the files of a run back. An error means nothing was moved.
    pub fn undo(&self, id: u64) -> Result<Undone, String> {
        let _gate = self.lock();
        let found = journal::latest(&self.journals, &*self.files);
        let Some((last, approved)) =
            found.and_then(|run| Gate::approve_undo(&run, id).map(|approved| (run, approved)))
        else {
            return Err("There is nothing left to undo here. Nothing was moved.".into());
        };
        // Undo still works without its journal. A repeat then looks at the files instead.
        let mut journal = Journal::reopen(&self.journals, id).ok();

        let mut back = 0;
        let mut again = 0;
        let mut problems = vec![];
        for (i, item) in approved.plan.moves.iter().enumerate().rev() {
            if last.moves[i].1 {
                continue;
            }
            match run(&*self.files, &approved, Action::Move(i)) {
                Ok(()) => back += 1,
                Err(r) => {
                    let (failed, reason) = explain(&r, item);
                    problems.push(Problem {
                        name: item.from.name.clone(),
                        failed,
                        reason,
                    });
                    if !matches!(r, Refused::Gone | Refused::Changed | Refused::NotApproved) {
                        again += 1;
                        continue;
                    }
                }
            }
            if let Some(journal) = &mut journal {
                let _ = journal.settled(i);
            }
        }
        problems.reverse();
        // Only works while the folder is empty.
        for i in 0..approved.made.len() {
            let _ = run(&*self.files, &approved, Action::Remove(i));
        }
        if again == 0
            && let Some(journal) = journal
        {
            journal.forget();
        }
        Ok(Undone {
            back,
            problems,
            again: (again > 0).then_some(Last { id, files: again }),
        })
    }
}

const FOLDER: &str = "Folder";
const NO_JOURNAL: &str = "Tandem couldn't save what it needs for undo";

fn is_missing(files: &dyn Files, path: &std::path::Path) -> bool {
    matches!(files.inspect(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// Whether it went wrong, and why in plain words.
fn explain(refused: &Refused, item: &Move) -> (bool, String) {
    let place = item.to.folder.as_deref().unwrap_or("Downloads");
    match refused {
        Refused::Gone => (false, "It is no longer there".into()),
        Refused::Changed => (false, "It changed in the meantime".into()),
        Refused::Taken => (
            false,
            format!("“{place}” now has another file named “{}”", item.to.name),
        ),
        Refused::Folder => (
            true,
            "The folder is missing, or is not a normal folder any more".into(),
        ),
        Refused::NotApproved => (true, "It was not part of the plan".into()),
        Refused::System(e) => (true, system(e)),
    }
}

fn system(e: &io::Error) -> String {
    // Sharing and lock violations. Windows words these as "the process cannot access".
    if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) {
        return "Another app is using it".into();
    }
    if e.kind() == io::ErrorKind::PermissionDenied {
        return "Windows wouldn't let Tandem move it".into();
    }
    format!("Windows couldn't move it. {e}")
}
