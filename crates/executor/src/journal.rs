//! What a run did, written down as it happens, so it can be undone after a crash.
//! One file per run, one JSON record per line. It holds file names and stays on this computer.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tandem_platform::Files;

use crate::{Made, Move, child, is_shown};

/// Older runs are forgotten, because they hold private file names.
const KEEP: usize = 10;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Record {
    Start {
        root: PathBuf,
    },
    Made(Made),
    /// Written before the move. Item numbers follow the order of these records.
    Moving(Move),
    Moved(usize),
    NotMoved(usize),
    /// Undo is finished with this file: it is back, or it is not ours to touch any more.
    Settled(usize),
}

pub struct Run {
    pub id: u64,
    pub root: PathBuf,
    pub made: Vec<Made>,
    /// True when undo has nothing to do for the file.
    pub moves: Vec<(Move, bool)>,
}

impl Run {
    pub fn left_to_undo(&self) -> usize {
        self.moves.iter().filter(|(_, settled)| !settled).count()
    }

    /// Compares the records with the files. A crash can hide the last move or the last undo.
    fn look(&mut self, files: &dyn Files) {
        for (item, settled) in &mut self.moves {
            if *settled {
                continue;
            }
            let matches = |place: &crate::Place| {
                let folder = match &place.folder {
                    Some(f) => child(&self.root, f).ok()?,
                    None => self.root.clone(),
                };
                let path = child(&folder, &place.name).ok()?;
                is_shown(files, &path, item).ok()
            };
            if matches(&item.to) != Some(true) && matches(&item.from) == Some(true) {
                *settled = true;
            }
        }
    }
}

pub struct Journal {
    file: File,
    path: PathBuf,
    pub id: u64,
    items: usize,
    /// A failed write can leave half a line, so nothing may follow it.
    broken: bool,
}

impl Journal {
    /// `now` in milliseconds becomes the number of the run, so newer runs sort last.
    pub fn create(folder: &Path, root: &Path, now: u64) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let mut id = now.max(ids(folder)?.last().map_or(0, |last| last + 1));
        let (file, path) = loop {
            let path = file_of(folder, id);
            match File::create_new(&path) {
                Ok(file) => break (file, path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => id += 1,
                Err(e) => return Err(e),
            }
        };
        let mut journal = Self {
            file,
            path,
            id,
            items: 0,
            broken: false,
        };
        journal.write(&Record::Start { root: root.into() })?;
        Ok(journal)
    }

    pub fn reopen(folder: &Path, id: u64) -> io::Result<Self> {
        let path = file_of(folder, id);
        let mut file = OpenOptions::new().append(true).open(&path)?;
        // A crash can leave half a line. Never add to it.
        file.write_all(b"\n")?;
        Ok(Self {
            file,
            path,
            id,
            items: 0,
            broken: false,
        })
    }

    pub fn made(&mut self, made: &Made) -> io::Result<()> {
        self.write(&Record::Made(made.clone()))
    }

    /// Must succeed before the file is touched. Returns the number of the item.
    pub fn moving(&mut self, item: &Move) -> io::Result<usize> {
        self.write(&Record::Moving(item.clone()))?;
        self.items += 1;
        Ok(self.items - 1)
    }

    pub fn result(&mut self, item: usize, moved: bool) -> io::Result<()> {
        self.write(&if moved {
            Record::Moved(item)
        } else {
            Record::NotMoved(item)
        })
    }

    pub fn settled(&mut self, item: usize) -> io::Result<()> {
        self.write(&Record::Settled(item))
    }

    /// Forgets this run. Only Tandem's own record goes, never a file of the person.
    pub fn forget(self) {
        drop(self.file);
        let _ = fs::remove_file(self.path);
    }

    fn write(&mut self, record: &Record) -> io::Result<()> {
        if self.broken {
            return Err(io::Error::other("an earlier record could not be saved"));
        }
        let mut line = serde_json::to_vec(record)?;
        line.push(b'\n');
        let saved = self
            .file
            .write_all(&line)
            .and_then(|()| self.file.sync_data());
        self.broken = saved.is_err();
        saved
    }
}

/// The newest run that still has something to undo.
pub fn latest(folder: &Path, files: &dyn Files) -> Option<Run> {
    ids(folder).ok()?.into_iter().rev().find_map(|id| {
        let mut run = read(folder, id)?;
        run.look(files);
        (run.left_to_undo() > 0).then_some(run)
    })
}

pub fn forget_old(folder: &Path) {
    let Ok(ids) = ids(folder) else { return };
    for id in ids.iter().rev().skip(KEEP) {
        let _ = fs::remove_file(file_of(folder, *id));
    }
}

fn file_of(folder: &Path, id: u64) -> PathBuf {
    folder.join(format!("{id}.jsonl"))
}

/// Oldest first.
fn ids(folder: &Path) -> io::Result<Vec<u64>> {
    let entries = match fs::read_dir(folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        other => other?,
    };
    let mut ids: Vec<u64> = entries
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".jsonl")?.parse().ok()
        })
        .collect();
    ids.sort_unstable();
    Ok(ids)
}

/// Lines that can't be read are skipped, so half a line at the end does no harm.
fn read(folder: &Path, id: u64) -> Option<Run> {
    let bytes = fs::read(file_of(folder, id)).ok()?;
    let mut records = bytes
        .split(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice(line).ok());
    let Some(Record::Start { root }) = records.next() else {
        return None;
    };
    let mut run = Run {
        id,
        root,
        made: vec![],
        moves: vec![],
    };
    for record in records {
        let (item, settled) = match record {
            Record::Start { .. } => continue,
            Record::Made(made) => {
                run.made.push(made);
                continue;
            }
            Record::Moving(item) => {
                run.moves.push((item, false));
                continue;
            }
            Record::Moved(i) => (i, false),
            Record::NotMoved(i) | Record::Settled(i) => (i, true),
        };
        if let Some(slot) = run.moves.get_mut(item) {
            slot.1 = settled;
        }
    }
    Some(run)
}
