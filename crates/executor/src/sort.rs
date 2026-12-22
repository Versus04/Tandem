//! Which file goes where, by its extension alone. Never opens a file.

const TYPES: [(&str, &[&str]); 6] = [
    (
        "Documents",
        &[
            "pdf", "doc", "docx", "docm", "odt", "rtf", "txt", "md", "xls", "xlsx", "xlsm", "ods",
            "csv", "tsv", "ppt", "pptx", "pps", "ppsx", "odp", "epub", "mobi",
        ],
    ),
    (
        "Images",
        &[
            "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif",
            "svg", "jfif",
        ],
    ),
    (
        "Videos",
        &[
            "mp4", "m4v", "mkv", "mov", "avi", "webm", "wmv", "mpg", "mpeg", "3gp", "flv",
        ],
    ),
    (
        "Music",
        &[
            "mp3", "wav", "flac", "m4a", "aac", "ogg", "opus", "wma", "aif", "aiff",
        ],
    ),
    (
        "Archives",
        &[
            "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "iso",
        ],
    ),
    (
        "Installers",
        &["exe", "msi", "msix", "msixbundle", "appx", "appxbundle"],
    ),
];

const SHORTCUTS: [&str; 4] = ["lnk", "url", "website", "appref-ms"];
const UNFINISHED: [&str; 6] = [
    "crdownload",
    "part",
    "partial",
    "download",
    "opdownload",
    "tmp",
];

/// In the order they are shown.
pub fn folders() -> impl Iterator<Item = &'static str> {
    TYPES.iter().map(|(folder, _)| *folder)
}

fn extension(name: &str) -> String {
    std::path::Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// The folder for a file, or `None` for types Tandem doesn't sort.
pub fn folder_for(name: &str) -> Option<&'static str> {
    let ext = extension(name);
    TYPES
        .iter()
        .find(|(_, types)| types.contains(&ext.as_str()))
        .map(|(folder, _)| *folder)
}

pub fn is_shortcut(name: &str) -> bool {
    SHORTCUTS.contains(&extension(name).as_str())
}

/// `exists` answers for a lower case name in the same folder. Firefox keeps `a.zip` as a
/// placeholder next to `a.zip.part`.
pub fn is_unfinished(name: &str, exists: impl Fn(&str) -> bool) -> bool {
    UNFINISHED.contains(&extension(name).as_str())
        || UNFINISHED
            .iter()
            .any(|ext| exists(&format!("{}.{ext}", name.to_lowercase())))
}

/// `report.pdf` becomes `report (2).pdf`, and `a.tar.gz` becomes `a (2).tar.gz`.
pub fn numbered(name: &str, n: usize) -> String {
    let dot = name.rfind('.').filter(|i| *i > 0).unwrap_or(name.len());
    let (mut stem, mut ext) = name.split_at(dot);
    if stem.len() > 4
        && let Some((before, tar)) = stem.split_at_checked(stem.len() - 4)
        && tar.eq_ignore_ascii_case(".tar")
    {
        stem = before;
        ext = &name[before.len()..];
    }
    format!("{stem} ({n}){ext}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_by_extension_whatever_its_case() {
        for (name, folder) in [
            ("a.PDF", Some("Documents")),
            ("photo.of.cat.JPeG", Some("Images")),
            ("a.mkv", Some("Videos")),
            ("a.mp3", Some("Music")),
            ("a.tar.gz", Some("Archives")),
            ("setup.exe", Some("Installers")),
            ("server.key", None),
            ("noextension", None),
            (".gitignore", None),
            (".pdf", None),
            ("pdf", None),
            ("page.html", None),
        ] {
            assert_eq!(folder_for(name), folder, "{name}");
        }
    }

    #[test]
    fn knows_unfinished_downloads_and_their_placeholders() {
        for name in ["a.crdownload", "a.PART", "a.partial", "a.download", "a.tmp"] {
            assert!(is_unfinished(name, |_| false), "{name}");
        }
        assert!(is_unfinished("A.zip", |n| n == "a.zip.part"));
        assert!(!is_unfinished("a.zip", |_| false));
    }

    #[test]
    fn numbers_go_before_the_extension() {
        for (name, expected) in [
            ("a.pdf", "a (2).pdf"),
            ("a.b.pdf", "a.b (2).pdf"),
            ("a.tar.gz", "a (2).tar.gz"),
            ("a", "a (2)"),
            ("é.tar", "é (2).tar"),
            ("ü名前.gz", "ü名前 (2).gz"),
        ] {
            assert_eq!(numbered(name, 2), expected);
        }
    }
}
