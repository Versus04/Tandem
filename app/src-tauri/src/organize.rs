//! Commands for "Organize my downloads folder". The UI sends numbers, never paths, so it can
//! only approve what it was shown. All file work is in `tandem_executor`.

use std::path::PathBuf;

use tandem_executor::{Organizer, Preview, Report, Undone};
use tandem_platform::WindowsFiles;
use tauri::State;

/// `data` is Tandem's own folder on this computer. Debug builds can sort another folder,
/// so nobody has to try this on real downloads.
pub fn organizer(data: PathBuf) -> Organizer {
    let folder = if cfg!(debug_assertions) { std::env::var_os("TANDEM_DOWNLOADS").map(PathBuf::from) } else { None };
    Organizer::new(Box::new(WindowsFiles), folder, data.join("organize"))
}

#[tauri::command(async)]
pub fn read_downloads(organizer: State<'_, Organizer>) -> Result<Preview, String> {
    organizer.preview()
}

#[tauri::command(async)]
pub fn move_downloads(organizer: State<'_, Organizer>, id: u32) -> Result<Report, String> {
    organizer.approve(id)
}

#[tauri::command(async)]
pub fn undo_downloads(organizer: State<'_, Organizer>, id: u64) -> Result<Undone, String> {
    organizer.undo(id)
}
