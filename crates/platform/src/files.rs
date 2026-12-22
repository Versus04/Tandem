use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    /// A symlink, junction, mount point or anything else that can lead to another place.
    Link,
}

/// What the file system says about one item, without opening or following it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub kind: Kind,
    pub size: u64,
    /// In the units of the file system. Only good for comparing.
    pub modified: u64,
    pub created: u64,
    /// Hidden, or part of the operating system.
    pub hidden: bool,
    /// A cloud file whose contents are not on this computer.
    pub cloud_only: bool,
}

/// File work, apart from [`crate::Platform`] because it needs no screen access.
/// Like that trait, a macOS port is a second implementation.
///
/// Only `tandem_executor::run` may call the methods that change something.
pub trait Files: Send + Sync {
    /// Where the person keeps downloads, also when they moved that folder.
    fn downloads(&self) -> io::Result<PathBuf>;
    fn inspect(&self, path: &Path) -> io::Result<Facts>;
    /// Fails when the folder exists.
    fn create_folder(&self, path: &Path) -> io::Result<()>;
    /// Renames a file within one volume. Fails with `AlreadyExists` when `to` is taken,
    /// and never copies.
    fn move_new(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Fails when anything is inside.
    fn remove_empty_folder(&self, path: &Path) -> io::Result<()>;
}
