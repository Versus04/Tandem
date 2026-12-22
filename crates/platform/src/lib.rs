//! Everything that touches the operating system goes through [`Platform`].
//! A macOS port is a second implementation of this trait.
//!
//! There is no mouse or keyboard input here. The only part that changes the computer is
//! [`Files`], and only `tandem_executor::run` may call its changing methods.

use serde::{Deserialize, Serialize};

mod files;
pub use files::{Facts, Files, Kind};

#[cfg(windows)]
mod windows_files;
#[cfg(windows)]
pub use windows_files::WindowsFiles;
#[cfg(windows)]
mod windows_impl;
#[cfg(windows)]
pub use windows_impl::WindowsPlatform;

/// Whether the system can blur what is behind a window without slowing it down.
/// Windows 11 22H2 and later. The older way makes windows lag while they are dragged.
pub fn has_glass() -> bool {
    #[cfg(windows)]
    return windows_version::OsVersion::current().build >= 22621;
    #[cfg(not(windows))]
    false
}

/// Windows paints glass flat grey in a window that is not in front. This keeps the glass by
/// always drawing the frame as active. Focus itself does not change.
/// Call it once, on the thread that made `window`.
pub fn keep_glass(window: WindowId) {
    #[cfg(windows)]
    windows_impl::keep_frame_active(window);
    #[cfg(not(windows))]
    let _ = window;
}

/// Screen rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    /// True when `inner` lies completely inside this rectangle.
    pub fn encloses(&self, inner: &Rect) -> bool {
        inner.x >= self.x
            && inner.y >= self.y
            && inner.x + inner.width <= self.x + self.width
            && inner.y + inner.height <= self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowId(pub isize);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    /// Executable file name, e.g. `notepad.exe`.
    pub process: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Element {
    pub role: String,
    pub name: String,
    pub automation_id: String,
    pub rect: Rect,
    pub enabled: bool,
    pub offscreen: bool,
    pub password: bool,
    /// Text content. Always `None` for password fields.
    pub value: Option<String>,
    pub children: Vec<Element>,
}

impl Element {
    /// This element and everything below it, parents first.
    pub fn iter(&self) -> impl Iterator<Item = &Element> {
        let mut stack = vec![self];
        std::iter::from_fn(move || {
            let next = stack.pop()?;
            stack.extend(next.children.iter().rev());
            Some(next)
        })
    }
}

/// One captured window image, tightly packed RGBA.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Where the image sits on screen, so element rectangles can be mapped onto it.
    pub bounds: Rect,
}

pub trait Platform {
    fn foreground(&self) -> anyhow::Result<WindowInfo>;
    /// Visible top level windows, front to back.
    fn windows(&self) -> anyhow::Result<Vec<WindowInfo>>;
    fn tree(&self, window: WindowId) -> anyhow::Result<Element>;
    fn capture(&self, window: WindowId) -> anyhow::Result<Frame>;
}

/// Pick a window by process name and/or part of its title. Case does not matter.
pub fn find_window<'a>(
    windows: &'a [WindowInfo],
    process: Option<&str>,
    title: Option<&str>,
) -> Option<&'a WindowInfo> {
    let title = title.map(str::to_lowercase);
    windows.iter().find(|w| {
        process.is_none_or(|p| {
            let p = p.trim_end_matches(".exe");
            w.process.trim_end_matches(".exe").eq_ignore_ascii_case(p)
        }) && title
            .as_ref()
            .is_none_or(|t| w.title.to_lowercase().contains(t))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(process: &str, title: &str) -> WindowInfo {
        WindowInfo {
            id: WindowId(1),
            title: title.into(),
            process: process.into(),
        }
    }

    #[test]
    fn finds_by_process_and_title() {
        let all = [
            window("chrome.exe", "Docs"),
            window("Notepad.exe", "a.txt - Notepad"),
        ];
        assert_eq!(
            find_window(&all, Some("notepad"), None).unwrap().title,
            "a.txt - Notepad"
        );
        assert_eq!(
            find_window(&all, None, Some("DOCS")).unwrap().process,
            "chrome.exe"
        );
        assert!(find_window(&all, Some("notepad"), Some("docs")).is_none());
    }

    #[test]
    fn rect_edges() {
        let r = Rect {
            x: 10,
            y: 10,
            width: 5,
            height: 5,
        };
        assert!(r.contains(10, 14));
        assert!(!r.contains(15, 10));
        assert!(r.encloses(&r));
        assert!(!r.encloses(&Rect { width: 6, ..r }));
    }

    #[test]
    fn iterates_parents_first() {
        let leaf = |n: &str, children| Element {
            role: String::new(),
            name: n.into(),
            automation_id: String::new(),
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            enabled: true,
            offscreen: false,
            password: false,
            value: None,
            children,
        };
        let tree = leaf(
            "a",
            vec![leaf("b", vec![leaf("c", vec![])]), leaf("d", vec![])],
        );
        let names: Vec<_> = tree.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "d"]);
    }
}
