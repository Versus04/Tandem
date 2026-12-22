use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::{ffi::OsString, fs, io};

use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::HSTRING;

use crate::{Facts, Files, Kind};

pub struct WindowsFiles;

impl Files for WindowsFiles {
    fn downloads(&self) -> io::Result<PathBuf> {
        unsafe {
            let path = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None)
                .map_err(os_error)?;
            let folder = OsString::from_wide(path.as_wide()).into();
            CoTaskMemFree(Some(path.as_ptr().cast()));
            Ok(folder)
        }
    }

    fn inspect(&self, path: &Path) -> io::Result<Facts> {
        let data = fs::symlink_metadata(path)?;
        let has = |flags: FILE_FLAGS_AND_ATTRIBUTES| data.file_attributes() & flags.0 != 0;
        Ok(Facts {
            kind: if has(FILE_ATTRIBUTE_REPARSE_POINT) {
                Kind::Link
            } else if data.is_dir() {
                Kind::Folder
            } else {
                Kind::File
            },
            size: data.len(),
            modified: data.last_write_time(),
            created: data.creation_time(),
            hidden: has(FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM),
            cloud_only: has(FILE_ATTRIBUTE_OFFLINE
                | FILE_ATTRIBUTE_RECALL_ON_OPEN
                | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS),
        })
    }

    fn create_folder(&self, path: &Path) -> io::Result<()> {
        fs::create_dir(path)
    }

    fn move_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        // `fs::rename` replaces the target. Without flags this call refuses to, and it also
        // refuses to copy to another volume.
        unsafe {
            MoveFileExW(
                &HSTRING::from(from),
                &HSTRING::from(to),
                MOVE_FILE_FLAGS::default(),
            )
        }
        .map_err(os_error)
    }

    fn remove_empty_folder(&self, path: &Path) -> io::Result<()> {
        fs::remove_dir(path)
    }
}

/// Keeps the plain Windows error code, so `ErrorKind` works.
fn os_error(e: windows::core::Error) -> io::Error {
    match WIN32_ERROR::from_error(&e) {
        Some(code) => io::Error::from_raw_os_error(code.0 as i32),
        None => io::Error::other(e),
    }
}
