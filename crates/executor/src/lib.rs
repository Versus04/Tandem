//! The only code in Tandem that changes anything. It can create a folder in one chosen
//! folder, move a file within it, and remove a folder it made while that is empty.
//!
//! Every change is one [`Action`] that goes through [`run`]. An action holds no path, only a
//! number that points into an [`Approved`] plan, and only the gate can make one of those.
//! So a change that was never shown to a person can't be expressed here.

mod gate;
mod journal;
mod organize;
mod sort;

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tandem_platform::{Files, Kind};

pub use gate::{Approved, Gate};
pub use organize::{Group, Last, Left, Listed, Organizer, Preview, Problem, Report, Undone};

/// A file directly in the chosen folder, or one folder down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub folder: Option<String>,
    pub name: String,
}

/// One file as it was shown, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: Place,
    pub to: Place,
    pub size: u64,
    pub modified: u64,
}

/// A folder that Tandem made. The creation time tells it from a later one with the same name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    pub name: String,
    pub created: u64,
}

/// Everything one approval covers.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The full path with every link resolved.
    pub root: PathBuf,
    pub create: Vec<String>,
    pub moves: Vec<Move>,
}

/// The numbers point into the approved plan. `Remove` points at the folders Tandem made.
#[derive(Debug, Clone, Copy)]
pub enum Action {
    Create(usize),
    Move(usize),
    Remove(usize),
}

/// Why an action did not happen. In every case nothing was changed.
#[derive(Debug)]
pub enum Refused {
    /// The file is no longer where it was.
    Gone,
    /// It is not the file that was shown.
    Changed,
    /// Something with that name is already there.
    Taken,
    /// The folder is missing, or is a link or a file now.
    Folder,
    /// The plan does not hold this.
    NotApproved,
    System(io::Error),
}

/// The one way to change something. Checks everything again right before it acts.
pub fn run(files: &dyn Files, approved: &Approved, action: Action) -> Result<(), Refused> {
    let plan = &approved.plan;
    if !std::fs::canonicalize(&plan.root).is_ok_and(|now| now == plan.root) {
        return Err(Refused::Folder);
    }
    match action {
        Action::Create(i) => {
            let name = plan.create.get(i).ok_or(Refused::NotApproved)?;
            files
                .create_folder(&child(&plan.root, name)?)
                .map_err(refused)
        }
        Action::Move(i) => {
            let item = plan.moves.get(i).ok_or(Refused::NotApproved)?;
            let from = locate(files, &plan.root, &item.from)?;
            let to = locate(files, &plan.root, &item.to)?;
            if !is_shown(files, &from, item)? {
                return Err(Refused::Changed);
            }
            files.move_new(&from, &to).map_err(refused)
        }
        Action::Remove(i) => {
            let made = approved.made.get(i).ok_or(Refused::NotApproved)?;
            let path = child(&plan.root, &made.name)?;
            let facts = files.inspect(&path).map_err(refused)?;
            if facts.kind != Kind::Folder || facts.created != made.created {
                return Err(Refused::Changed);
            }
            files.remove_empty_folder(&path).map_err(refused)
        }
    }
}

/// True when `path` still is the file described by `item`.
fn is_shown(files: &dyn Files, path: &Path, item: &Move) -> Result<bool, Refused> {
    let now = files.inspect(path).map_err(refused)?;
    Ok(now.kind == Kind::File && now.size == item.size && now.modified == item.modified)
}

/// Names also come from the saved journal, so none may lead out of the folder.
fn child(folder: &Path, name: &str) -> Result<PathBuf, Refused> {
    let plain = !matches!(name, "" | "." | "..") && !name.contains(['/', '\\', ':', '\0']);
    plain.then(|| folder.join(name)).ok_or(Refused::NotApproved)
}

fn locate(files: &dyn Files, root: &Path, place: &Place) -> Result<PathBuf, Refused> {
    let folder = match &place.folder {
        None => root.to_path_buf(),
        Some(name) => {
            let path = child(root, name)?;
            if !is_inside(files, root, &path) {
                return Err(Refused::Folder);
            }
            path
        }
    };
    child(&folder, &place.name)
}

/// A real folder directly in `root`, not a link to another place.
fn is_inside(files: &dyn Files, root: &Path, folder: &Path) -> bool {
    files.inspect(folder).is_ok_and(|f| f.kind == Kind::Folder)
        && std::fs::canonicalize(folder).is_ok_and(|real| real.parent() == Some(root))
}

fn refused(e: io::Error) -> Refused {
    match e.kind() {
        io::ErrorKind::NotFound => Refused::Gone,
        io::ErrorKind::AlreadyExists => Refused::Taken,
        _ => Refused::System(e),
    }
}

#[cfg(all(test, windows))]
mod tests;
