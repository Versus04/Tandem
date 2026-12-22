//! Every test works in fresh folders under the temp folder. None of them asks Windows where
//! the real Downloads folder is.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use tandem_platform::{Facts, Files, Kind, WindowsFiles};

use crate::{Action, Gate, Move, Organizer, Place, Plan, Preview, Problem, Refused, run};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("tandem-test-{}-{n}", std::process::id()));
        fs::create_dir_all(path.join("Downloads")).unwrap();
        fs::create_dir_all(path.join("elsewhere")).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
    fn dir(&self) -> PathBuf {
        self.0.join("Downloads")
    }
    fn elsewhere(&self) -> PathBuf {
        self.0.join("elsewhere")
    }
    fn journals(&self) -> PathBuf {
        self.0.join("journals")
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.dir().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    }
    fn has(&self, name: &str) -> bool {
        fs::symlink_metadata(self.dir().join(name)).is_ok()
    }
    /// Everything in the folder with its contents, to show that nothing got lost.
    fn all(&self) -> Vec<(String, String)> {
        fn walk(folder: &Path, prefix: &str, all: &mut Vec<(String, String)>) {
            for entry in fs::read_dir(folder).unwrap() {
                let entry = entry.unwrap();
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                if entry.file_type().unwrap().is_dir() {
                    all.push((format!("{name}/"), String::new()));
                    walk(&entry.path(), &format!("{name}/"), all);
                } else {
                    all.push((name, fs::read_to_string(entry.path()).unwrap()));
                }
            }
        }
        let mut all = vec![];
        walk(&self.dir(), "", &mut all);
        all.sort();
        all
    }
    fn organizer(&self) -> Organizer {
        self.organizer_with(|_, _| Ok(()))
    }
    /// `before` runs right before each move, after all checks.
    fn organizer_with(
        &self,
        before: impl Fn(&Path, &Path) -> io::Result<()> + Send + Sync + 'static,
    ) -> Organizer {
        let files = TestFiles {
            before: Box::new(before),
        };
        Organizer::new(Box::new(files), Some(self.dir()), self.journals())
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Before = Box<dyn Fn(&Path, &Path) -> io::Result<()> + Send + Sync>;

/// The real file system with room for bad luck.
struct TestFiles {
    before: Before,
}

impl Files for TestFiles {
    fn downloads(&self) -> io::Result<PathBuf> {
        panic!("tests never use the real Downloads folder")
    }
    fn inspect(&self, path: &Path) -> io::Result<Facts> {
        let mut facts = WindowsFiles.inspect(path)?;
        if path.ends_with("pretend-link.pdf") {
            facts.kind = Kind::Link;
        }
        Ok(facts)
    }
    fn create_folder(&self, path: &Path) -> io::Result<()> {
        WindowsFiles.create_folder(path)
    }
    fn move_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        (self.before)(from, to)?;
        WindowsFiles.move_new(from, to)
    }
    fn remove_empty_folder(&self, path: &Path) -> io::Result<()> {
        WindowsFiles.remove_empty_folder(path)
    }
}

fn attrib(flag: &str, path: &Path) {
    // `attrib` doesn't take the `\\?\` form.
    let path = path.display().to_string();
    let ok = Command::new("attrib")
        .args([flag, path.trim_start_matches(r"\\?\")])
        .status()
        .unwrap()
        .success();
    assert!(ok, "attrib {flag}");
}

fn junction(link: &Path, target: &Path) {
    let plain = |p: &Path| {
        p.display()
            .to_string()
            .trim_start_matches(r"\\?\")
            .to_string()
    };
    let out = Command::new("cmd")
        .args(["/c", "mklink", "/J", &plain(link), &plain(target)])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

fn left<'a>(preview: &'a Preview, name: &str) -> &'a str {
    let found = preview.left.iter().find(|l| l.name == name);
    &found
        .unwrap_or_else(|| panic!("{name} is not in the list"))
        .reason
}

fn names(problems: &[Problem]) -> Vec<(&str, bool)> {
    problems
        .iter()
        .map(|p| (p.name.as_str(), p.failed))
        .collect()
}

#[test]
fn shows_moves_and_puts_everything_back() {
    let t = Temp::new();
    for name in ["b.pdf", "A.PDF", "cat.jpg", "setup.exe", "odd.xyz"] {
        t.write(name, name);
    }
    t.write("Images/old.jpg", "old");
    let before = t.all();
    let organizer = t.organizer();

    let preview = organizer.preview().unwrap();
    assert_eq!(t.all(), before, "looking changes nothing");
    let groups: Vec<_> = preview
        .groups
        .iter()
        .map(|g| {
            let files: Vec<_> = g.files.iter().map(|f| f.name.as_str()).collect();
            (g.folder.as_str(), g.new, files)
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("Documents", true, vec!["A.PDF", "b.pdf"]),
            ("Images", false, vec!["cat.jpg"]),
            ("Installers", true, vec!["setup.exe"]),
        ]
    );
    // The existing Images folder is a destination, so it is not listed as left alone.
    assert_eq!(preview.left.len(), 1);
    assert!(left(&preview, "odd.xyz").contains("type of file"));
    assert!(preview.last.is_none());

    let report = organizer.approve(preview.id).unwrap();
    assert_eq!((report.moved, report.problems.len()), (4, 0));
    assert_eq!(t.read("Documents/A.PDF"), "A.PDF");
    assert_eq!(t.read("Installers/setup.exe"), "setup.exe");
    assert!(!t.has("A.PDF") && t.has("odd.xyz"));

    let undone = organizer.undo(report.undo.unwrap()).unwrap();
    assert_eq!((undone.back, undone.problems.len()), (4, 0));
    assert_eq!(undone.again, None);
    assert_eq!(t.all(), before);
    assert_eq!(
        fs::read_dir(t.journals()).unwrap().count(),
        0,
        "names are forgotten"
    );
    assert!(organizer.undo(report.undo.unwrap()).is_err());
}

#[test]
fn leaves_everything_that_is_not_a_plain_finished_file() {
    let t = Temp::new();
    for name in [
        "hidden.pdf",
        "system.pdf",
        "cloud.pdf",
        "movie.mp4.crdownload",
        "a.zip",
        "a.zip.part",
        "word.lnk",
        "site.url",
        "some folder/inner.pdf",
    ] {
        t.write(name, "x");
    }
    t.write("empty.pdf", "");
    attrib("+h", &t.dir().join("hidden.pdf"));
    attrib("+s", &t.dir().join("system.pdf"));
    attrib("+o", &t.dir().join("cloud.pdf"));
    fs::write(t.elsewhere().join("private.pdf"), "private").unwrap();
    junction(&t.dir().join("linked"), &t.elsewhere());

    let preview = t.organizer().preview().unwrap();
    assert!(preview.groups.is_empty(), "{:?}", preview.groups);
    for (name, reason) in [
        ("hidden.pdf", "Hidden"),
        ("system.pdf", "system"),
        ("cloud.pdf", "cloud"),
        ("movie.mp4.crdownload", "unfinished"),
        ("a.zip", "unfinished"),
        ("a.zip.part", "unfinished"),
        ("word.lnk", "Shortcut"),
        ("site.url", "Shortcut"),
        ("some folder", "Folder"),
        ("empty.pdf", "Empty"),
        ("linked", "link"),
    ] {
        assert!(
            left(&preview, name).contains(reason),
            "{name}: {}",
            left(&preview, name)
        );
    }
    assert_eq!(preview.left.len(), 11);
}

#[test]
fn leaves_file_links() {
    let t = Temp::new();
    t.write("pretend-link.pdf", "x");
    let target = t.elsewhere().join("private.pdf");
    fs::write(&target, "private").unwrap();
    // Windows only allows real ones with developer mode or as an administrator.
    let real = std::os::windows::fs::symlink_file(&target, t.dir().join("real.pdf")).is_ok();
    let preview = t.organizer().preview().unwrap();
    assert!(preview.groups.is_empty());
    assert!(left(&preview, "pretend-link.pdf").contains("link"));
    assert!(!real || left(&preview, "real.pdf").contains("link"));
}

#[test]
fn a_name_that_is_taken_gets_a_number_before_anything_moves() {
    let t = Temp::new();
    t.write("Report.pdf", "new");
    t.write("report (2).pdf", "second");
    t.write("Documents/report.pdf", "old");
    let organizer = t.organizer();
    let preview = organizer.preview().unwrap();
    let shown: Vec<_> = preview.groups[0]
        .files
        .iter()
        .map(|f| (f.name.as_str(), f.renamed.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            ("report (2).pdf", None),
            ("Report.pdf", Some("Report (3).pdf")),
        ]
    );
    let report = organizer.approve(preview.id).unwrap();
    assert_eq!(report.moved, 2);
    assert_eq!(t.read("Documents/report.pdf"), "old");
    assert_eq!(t.read("Documents/report (2).pdf"), "second");
    assert_eq!(t.read("Documents/Report (3).pdf"), "new");
    organizer.undo(report.undo.unwrap()).unwrap();
    assert_eq!(t.read("Report.pdf"), "new", "undo restores the first name");
    assert!(t.has("Documents/report.pdf"));
}

#[test]
fn a_name_taken_after_the_list_was_shown_is_never_replaced() {
    let t = Temp::new();
    for name in ["a.pdf", "b.pdf", "c.pdf"] {
        t.write(name, name);
    }
    t.write("Documents/keep.pdf", "keep");
    // Once before the run, and once in the last moment, after every check.
    let organizer = t.organizer_with(|_, to| {
        if to.ends_with("b.pdf") {
            fs::write(to, "theirs")?;
        }
        Ok(())
    });
    let preview = organizer.preview().unwrap();
    t.write("Documents/a.pdf", "theirs");
    let report = organizer.approve(preview.id).unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(
        names(&report.problems),
        [("a.pdf", false), ("b.pdf", false)]
    );
    for name in ["a.pdf", "b.pdf"] {
        assert_eq!(t.read(name), name);
        assert_eq!(t.read(&format!("Documents/{name}")), "theirs");
    }
    assert_eq!(t.read("Documents/c.pdf"), "c.pdf");
}

#[test]
fn skips_files_that_changed_or_went_away() {
    let t = Temp::new();
    for name in [
        "bigger.pdf",
        "newer.pdf",
        "gone.pdf",
        "swapped.pdf",
        "same.pdf",
    ] {
        t.write(name, "12345");
    }
    let organizer = t.organizer();
    let preview = organizer.preview().unwrap();
    t.write("bigger.pdf", "123456");
    fs::File::options()
        .write(true)
        .open(t.dir().join("newer.pdf"))
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    fs::remove_file(t.dir().join("gone.pdf")).unwrap();
    fs::remove_file(t.dir().join("swapped.pdf")).unwrap();
    fs::create_dir(t.dir().join("swapped.pdf")).unwrap();

    let report = organizer.approve(preview.id).unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(
        names(&report.problems),
        [
            ("bigger.pdf", false),
            ("gone.pdf", false),
            ("newer.pdf", false),
            ("swapped.pdf", false),
        ]
    );
    assert!(t.has("bigger.pdf") && t.has("newer.pdf") && t.has("swapped.pdf"));
}

#[test]
fn a_plan_works_once_and_only_the_latest_one() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    let organizer = t.organizer();
    assert!(organizer.approve(0).is_err());
    let old = organizer.preview().unwrap().id;
    let id = organizer.preview().unwrap().id;
    assert!(organizer.approve(old).is_err());
    assert!(organizer.approve(id + 1).is_err());
    assert!(t.has("a.pdf"));
    assert_eq!(organizer.approve(id).unwrap().moved, 1);
    t.write("a.pdf", "again");
    assert!(organizer.approve(id).is_err());
    assert!(t.has("a.pdf"));
}

#[test]
fn a_failure_does_not_stop_the_rest() {
    let t = Temp::new();
    for name in ["a.pdf", "b.pdf", "c.pdf", "song.mp3"] {
        t.write(name, name);
    }
    let organizer = t.organizer();
    let preview = organizer.preview().unwrap();
    // Open without sharing, like an app that is still writing.
    let open = {
        use std::os::windows::fs::OpenOptionsExt;
        |name: &str| {
            let mut options = fs::File::options();
            options.read(true).share_mode(0);
            options.open(t.dir().join(name)).unwrap()
        }
    };
    let busy = [open("b.pdf"), open("song.mp3")];
    let report = organizer.approve(preview.id).unwrap();
    assert_eq!(report.moved, 2);
    assert_eq!(
        names(&report.problems),
        [("b.pdf", true), ("song.mp3", true)]
    );
    assert_eq!(report.problems[0].reason, "Another app is using it");
    assert!(!t.has("Music"), "a folder made for nothing is removed");
    drop(busy);

    let busy = open("Documents/a.pdf");
    let undone = organizer.undo(report.undo.unwrap()).unwrap();
    assert_eq!(
        (undone.back, names(&undone.problems)),
        (1, vec![("a.pdf", true)])
    );
    assert_eq!(
        t.read("b.pdf"),
        "b.pdf",
        "a file that never moved is left alone"
    );
    drop(busy);
    let undone = organizer.undo(undone.again.unwrap().id).unwrap();
    assert_eq!((undone.back, undone.again), (1, None));
    assert!(t.has("a.pdf") && !t.has("Documents"));
}

#[test]
fn nothing_moved_leaves_no_folder_and_nothing_to_undo() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    let organizer = t.organizer_with(|_, _| Err(io::ErrorKind::PermissionDenied.into()));
    let report = organizer.approve(organizer.preview().unwrap().id).unwrap();
    assert_eq!((report.moved, report.undo), (0, None));
    assert_eq!(names(&report.problems), [("a.pdf", true)]);
    assert!(!t.has("Documents"));
    assert!(organizer.preview().unwrap().last.is_none());
}

#[test]
fn never_moves_through_a_link_or_a_file_with_the_folder_name() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    t.write("b.jpg", "b");
    t.write("c.mp3", "c");
    t.write("Images", "a file");
    junction(&t.dir().join("Documents"), &t.elsewhere());
    let organizer = t.organizer();
    let preview = organizer.preview().unwrap();
    assert_eq!(preview.groups.len(), 1);
    for name in ["a.pdf", "b.jpg"] {
        assert!(left(&preview, name).contains("not a normal folder"));
    }
    // The folder turns into a link after the list was shown.
    junction(&t.dir().join("Music"), &t.elsewhere());
    let report = organizer.approve(preview.id).unwrap();
    assert_eq!(
        (report.moved, names(&report.problems)),
        (0, vec![("c.mp3", true)])
    );
    assert_eq!(fs::read_dir(t.elsewhere()).unwrap().count(), 0);
    assert!(t.has("Music"), "a link that Tandem didn't make stays");
}

#[test]
fn stops_when_the_whole_folder_became_a_link() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    let organizer = t.organizer();
    let id = organizer.preview().unwrap().id;
    fs::rename(t.dir(), t.0.join("old")).unwrap();
    fs::write(t.elsewhere().join("a.pdf"), "other").unwrap();
    junction(&t.dir(), &t.elsewhere());
    let report = organizer.approve(id).unwrap();
    assert_eq!((report.moved, report.problems.len()), (0, 1));
    assert_eq!(fs::read_dir(t.elsewhere()).unwrap().count(), 1);
}

#[test]
fn the_gate_refuses_paths_that_lead_out_and_items_not_in_the_plan() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    fs::write(t.elsewhere().join("x.pdf"), "x").unwrap();
    let files = TestFiles {
        before: Box::new(|_, _| panic!("nothing may move")),
    };
    let facts = files.inspect(&t.dir().join("a.pdf")).unwrap();
    let place = |folder: Option<&str>, name: &str| Place {
        folder: folder.map(Into::into),
        name: name.into(),
    };
    let bad = [
        "..",
        ".",
        "",
        r"..\elsewhere",
        "../elsewhere",
        "C:",
        "a:b",
        r"\\?\C:\x",
    ];
    let mut targets: Vec<Place> = bad.iter().map(|b| place(None, b)).collect();
    targets.extend(bad.iter().map(|b| place(Some(b), "x.pdf")));
    let mut moves: Vec<Move> = vec![];
    for target in targets {
        for (from, to) in [
            (place(None, "a.pdf"), target.clone()),
            (target, place(None, "b.pdf")),
        ] {
            moves.push(Move {
                from,
                to,
                size: facts.size,
                modified: facts.modified,
            });
        }
    }
    let count = moves.len();
    let mut gate = Gate::default();
    let id = gate.show(Plan {
        root: t.dir(),
        create: bad.iter().map(|b| b.to_string()).collect(),
        moves,
    });
    let approved = gate.approve(id).unwrap();
    for i in 0..=count {
        let result = run(&files, &approved, Action::Move(i));
        assert!(
            matches!(result, Err(Refused::NotApproved)),
            "{i}: {result:?}"
        );
    }
    for i in 0..=bad.len() {
        assert!(matches!(
            run(&files, &approved, Action::Create(i)),
            Err(Refused::NotApproved)
        ));
    }
    assert!(matches!(
        run(&files, &approved, Action::Remove(0)),
        Err(Refused::NotApproved)
    ));
}

#[test]
fn undo_works_after_a_restart_and_goes_back_one_run_at_a_time() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    let first = t.organizer();
    first.approve(first.preview().unwrap().id).unwrap();
    drop(first);
    t.write("b.pdf", "b");
    t.write("c.jpg", "c");
    let second = t.organizer();
    second.approve(second.preview().unwrap().id).unwrap();
    drop(second);

    let organizer = t.organizer();
    let last = organizer.preview().unwrap().last.unwrap();
    assert_eq!(last.files, 2);
    assert_eq!(organizer.undo(last.id).unwrap().back, 2);
    assert!(t.has("b.pdf") && !t.has("Images"));
    assert!(
        t.has("Documents/a.pdf"),
        "the first run made this folder and still uses it"
    );
    let last = organizer.preview().unwrap().last.unwrap();
    assert_eq!(organizer.undo(last.id).unwrap().back, 1);
    assert!(t.has("a.pdf") && !t.has("Documents"));
    assert!(organizer.preview().unwrap().last.is_none());
}

/// Runs until the move of `file`, then stops dead, right before or right after it.
fn crash(t: &Temp, file: &'static str, after: bool, work: impl FnOnce(&Organizer)) {
    let organizer = t.organizer_with(move |from, to| {
        if from.ends_with(file) {
            if after {
                WindowsFiles.move_new(from, to).unwrap();
            }
            std::panic::panic_any("crash");
        }
        Ok(())
    });
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&organizer)));
    assert!(result.is_err());
}

#[test]
fn undo_knows_what_happened_in_a_crash() {
    for after in [false, true] {
        let t = Temp::new();
        for name in ["a.pdf", "b.pdf", "c.pdf"] {
            t.write(name, name);
        }
        let before = t.all();
        crash(&t, "b.pdf", after, |o| {
            let _ = o.approve(o.preview().unwrap().id);
        });
        assert_eq!(t.has("Documents/b.pdf"), after);
        // Power loss can also cut the last line short.
        let journal = fs::read_dir(t.journals())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut bytes = fs::read(&journal).unwrap();
        bytes.extend(br#"{"moved":"#);
        fs::write(&journal, bytes).unwrap();

        let moved = if after { 2 } else { 1 };
        let last = t.organizer().preview().unwrap().last.unwrap();
        assert_eq!(last.files, moved);

        // Undo crashes too, and is asked again.
        crash(&t, "a.pdf", after, |o| {
            let _ = o.undo(last.id);
        });
        let organizer = t.organizer();
        if let Some(last) = organizer.preview().unwrap().last {
            let undone = organizer.undo(last.id).unwrap();
            assert_eq!(undone.problems, []);
        }
        let mut now = t.all();
        now.retain(|(name, _)| name != "Documents/");
        assert_eq!(now, before);
    }
}

#[test]
fn undo_replaces_nothing_and_leaves_what_changed() {
    let t = Temp::new();
    for name in [
        "clash.pdf",
        "edited.pdf",
        "deleted.pdf",
        "renamed.pdf",
        "fine.pdf",
        "x.jpg",
    ] {
        t.write(name, name);
    }
    let organizer = t.organizer();
    let report = organizer.approve(organizer.preview().unwrap().id).unwrap();
    t.write("clash.pdf", "a new download");
    t.write("Documents/edited.pdf", "my edits");
    fs::remove_file(t.dir().join("Documents/deleted.pdf")).unwrap();
    fs::rename(
        t.dir().join("Documents/renamed.pdf"),
        t.dir().join("Documents/mine.pdf"),
    )
    .unwrap();
    t.write("Images/added.jpg", "added");

    let undone = organizer.undo(report.undo.unwrap()).unwrap();
    assert_eq!(undone.back, 2);
    assert_eq!(
        names(&undone.problems),
        [
            ("clash.pdf", false),
            ("deleted.pdf", false),
            ("edited.pdf", false),
            ("renamed.pdf", false),
        ]
    );
    assert_eq!(t.read("clash.pdf"), "a new download");
    assert_eq!(t.read("Documents/clash.pdf"), "clash.pdf");
    assert_eq!(t.read("Documents/edited.pdf"), "my edits");
    assert_eq!(t.read("Documents/mine.pdf"), "renamed.pdf");
    assert_eq!(t.read("Images/added.jpg"), "added");
    assert!(t.has("fine.pdf") && t.has("x.jpg"));

    // Only the clash can still be solved.
    fs::rename(t.dir().join("clash.pdf"), t.dir().join("clash 2.pdf")).unwrap();
    let undone = organizer.undo(undone.again.unwrap().id).unwrap();
    assert_eq!(
        (undone.back, undone.problems.len(), undone.again),
        (1, 0, None)
    );
}

#[test]
fn undo_keeps_folders_that_tandem_did_not_make() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    t.write("b.jpg", "b");
    fs::create_dir(t.dir().join("Documents")).unwrap();
    let organizer = t.organizer();
    let report = organizer.approve(organizer.preview().unwrap().id).unwrap();
    organizer.undo(report.undo.unwrap()).unwrap();
    assert!(t.has("Documents"), "it was there, empty, before");
    assert!(!t.has("Images"));
}

#[test]
fn a_changed_journal_can_not_lead_out_of_the_folder() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    let organizer = t.organizer();
    let report = organizer.approve(organizer.preview().unwrap().id).unwrap();
    let path = t.journals().join(format!("{}.jsonl", report.undo.unwrap()));
    let text = fs::read_to_string(&path).unwrap();
    let evil = text.replace(
        r#""folder":null,"name":"a.pdf""#,
        r#""folder":"../elsewhere","name":"a.pdf""#,
    );
    assert_ne!(evil, text);
    fs::write(&path, evil).unwrap();
    let undone = organizer.undo(report.undo.unwrap()).unwrap();
    assert_eq!(
        (undone.back, names(&undone.problems)),
        (0, vec![("a.pdf", true)])
    );
    assert_eq!(fs::read_dir(t.elsewhere()).unwrap().count(), 0);
    assert!(t.has("Documents/a.pdf"));
}

#[test]
fn moves_nothing_without_a_journal() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    fs::write(t.journals(), "a file where the journal folder should be").unwrap();
    let organizer = t.organizer();
    let error = organizer
        .approve(organizer.preview().unwrap().id)
        .unwrap_err();
    assert!(error.contains("nothing was moved"), "{error}");
    assert!(t.has("a.pdf") && !t.has("Documents"));
}

#[test]
fn writes_the_journal_before_each_move() {
    let t = Temp::new();
    t.write("a.pdf", "a");
    t.write("b.pdf", "b");
    let journals = t.journals();
    let seen = Arc::new(Mutex::new(vec![]));
    let organizer = t.organizer_with({
        let seen = seen.clone();
        move |from, _| {
            let journal = fs::read_dir(&journals)?.next().unwrap()?.path();
            let name = from.file_name().unwrap().to_string_lossy().into_owned();
            seen.lock()
                .unwrap()
                .push(fs::read_to_string(journal)?.contains(&name));
            Ok(())
        }
    });
    organizer.approve(organizer.preview().unwrap().id).unwrap();
    assert_eq!(*seen.lock().unwrap(), [true, true]);
}

#[test]
fn a_missing_folder_or_a_whole_drive_is_refused() {
    let t = Temp::new();
    let organizer = |downloads: PathBuf| {
        let files = TestFiles {
            before: Box::new(|_, _| Ok(())),
        };
        Organizer::new(Box::new(files), Some(downloads), t.journals())
    };
    assert!(organizer(t.0.join("nowhere")).preview().is_err());
    // Refused before the drive is read.
    let drive = t.0.ancestors().last().unwrap().to_path_buf();
    assert!(
        organizer(drive)
            .preview()
            .unwrap_err()
            .contains("whole drive")
    );
}
