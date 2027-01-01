//! Opening an app, going to a website, and writing into an empty editor.

use super::goal::{after, after_any, before_end, quoted};
use super::{holds, input, is_empty, only, plain, press, type_into, typed_at};
use crate::{Next, ScreenItem, Situation};

/// What people call an app, and the programs that are it.
const APPS: &[(&[&str], &[&str])] = &[
    (&["calculator", "calc"], &["calculatorapp", "calc"]),
    (&["notepad"], &["notepad"]),
    (&["wordpad"], &["wordpad"]),
    (&["paint", "ms paint", "microsoft paint"], &["mspaint"]),
    (&["word", "ms word", "microsoft word"], &["winword"]),
    (&["excel", "ms excel", "microsoft excel"], &["excel"]),
    (&["powerpoint", "microsoft powerpoint"], &["powerpnt"]),
    (&["outlook", "microsoft outlook"], &["olk", "outlook"]),
    (&["onenote", "microsoft onenote"], &["onenote"]),
    (&["teams", "microsoft teams"], &["ms-teams", "teams"]),
    (&["chrome", "google chrome"], &["chrome"]),
    (&["edge", "microsoft edge"], &["msedge"]),
    (&["firefox", "mozilla firefox"], &["firefox"]),
    (&["brave"], &["brave"]),
    (&["file explorer", "windows explorer"], &["explorer"]),
    (&["settings", "windows settings"], &["systemsettings"]),
    (&["snipping tool"], &["snippingtool"]),
    (&["task manager"], &["taskmgr"]),
    (&["command prompt"], &["cmd"]),
    (&["terminal", "windows terminal"], &["windowsterminal"]),
    (&["visual studio code", "vs code", "vscode"], &["code"]),
    (&["photos"], &["photos", "microsoft.photos"]),
    (&["camera"], &["windowscamera"]),
    (&["clock"], &["time"]),
    (&["spotify"], &["spotify"]),
    (&["slack"], &["slack"]),
    (&["discord"], &["discord"]),
    (&["zoom"], &["zoom"]),
];

fn program(app: &str) -> String {
    let app = app.to_lowercase();
    app.strip_suffix(".exe").unwrap_or(&app).into()
}

fn programs(name: &str) -> Option<&'static [&'static str]> {
    APPS.iter().find(|(names, _)| names.contains(&name.to_lowercase().as_str())).map(|(_, programs)| *programs)
}

/// Is the app the person calls `name` the one in front?
fn is_app(app: &str, name: &str) -> bool {
    match programs(name) {
        Some(programs) => programs.contains(&program(app).as_str()),
        None => program(app) == name.to_lowercase().replace(' ', ""),
    }
}

pub fn is_browser(app: &str) -> bool {
    ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc"].contains(&program(app).as_str())
}

pub fn is_calculator(app: &str) -> bool {
    is_app(app, "calculator")
}

pub fn is_terminal(app: &str) -> bool {
    ["cmd", "powershell", "pwsh", "windowsterminal", "conhost", "openconsole"].contains(&program(app).as_str())
}

/// Does Ctrl+S save a document here? In a browser it saves the page, in mail a draft.
pub fn edits_documents(app: &str) -> bool {
    let others = ["explorer", "olk", "outlook", "thunderbird", "calculatorapp", "calc", "systemsettings", "ms-teams", "slack"];
    !is_browser(app) && !is_terminal(app) && !others.contains(&program(app).as_str())
}

/// The goal without "in Notepad", when Notepad is the app in front.
pub fn without_app<'a>(goal: &'a str, app: &str) -> &'a str {
    let lower = goal.to_ascii_lowercase();
    for link in [" in ", " into ", " with ", " using ", " on "] {
        let Some(at) = lower.rfind(link) else { continue };
        let place = &goal[at + link.len()..];
        let name = after(place, "the ").unwrap_or(place);
        let name = before_end(name, " app").unwrap_or(name);
        let browser = is_browser(app) && ["browser", "my browser", "a browser", "web browser"].contains(&name.to_lowercase().as_str());
        if browser || is_app(app, name) {
            return goal[..at].trim_end();
        }
    }
    goal
}

pub fn open(goal: &str, now: &Situation) -> Option<Next> {
    let name = after_any(goal, &["open up ", "open ", "launch ", "start up ", "start "])?;
    let name = after(name, "the ").unwrap_or(name);
    let called_app = before_end(name, " app");
    let name = called_app.unwrap_or(name);
    // An unknown name must be called an app and look like a name, not "the right app".
    let looks_named = name.split(' ').all(|w| w.starts_with(|c: char| c.is_uppercase() || c.is_numeric()));
    if programs(name).is_none() && !(called_app.is_some() && looks_named && name.split(' ').count() <= 3) {
        return None;
    }
    let named = |role: &str, wanted: &str| now.items.iter().any(|i| i.role == role && plain(&i.name) == wanted);
    let in_front = if is_app("explorer.exe", name) && is_app(&now.app, name) {
        // The desktop and the taskbar are explorer.exe too.
        let folder = now.items.iter().any(|i| i.role == "Edit" && ["search", "address"].iter().any(|s| plain(&i.name).starts_with(s)));
        if !folder && !named("Button", "start") {
            return None;
        }
        folder
    } else {
        is_app(&now.app, name)
    };
    if in_front {
        return (!now.items.is_empty()).then_some(Next::Done);
    }
    // "Settings" or "Photos" may mean the button or folder on screen.
    let everyday = ["settings", "photos", "camera", "clock", "terminal"].contains(&name.to_lowercase().as_str());
    let unclear = called_app.is_none() && everyday && now.items.iter().any(|i| plain(&i.name) == name.to_lowercase());
    (now.done.is_empty() && !unclear).then(|| Next::OpenApp(name.into()))
}

pub fn website(goal: &str, now: &Situation) -> Option<Next> {
    let address = address(goal)?;
    if !is_browser(&now.app) {
        return None;
    }
    let bar = input(now, |name| {
        matches!(name, "address and search bar" | "address bar" | "address field" | "search or enter web address")
            || (name.starts_with("search") && name.ends_with("enter address"))
    })?;
    let shown = bare(bar.value.as_deref().unwrap_or_default());
    let there = shown == bare(address);
    let Some(at) = typed_at(now, address) else {
        // Not typed by us, so the page is open if there is one.
        let page = now.items.iter().any(|i| matches!(i.role.as_str(), "Document" | "Link" | "Text"));
        return match there {
            false => Some(type_into(bar, address)),
            true => (page && now.done.is_empty() && loaded(now)).then_some(Next::Done),
        };
    };
    match &now.done[at + 1..] {
        [] if there => Some(press("enter")),
        // The browser may have completed the address to another page.
        [] => (!shown.starts_with(&bare(address))).then(|| type_into(bar, address)),
        [enter] if enter == "Pressed enter" => {
            // A site often sends its front page on to a page inside.
            let inside = !bare(address).contains(['/', '?', '#']) && shown.starts_with(&format!("{}/", bare(address)));
            ((there || inside) && loaded(now)).then_some(Next::Done)
        }
        _ => None,
    }
}

fn loaded(now: &Situation) -> bool {
    let trouble = ["can't be reached", "can't reach", "can't connect", "unable to connect", "no internet", "isn't private",
        "not private", "not found", "problem loading", "having trouble", "stop loading"];
    !now.items.iter().any(|i| trouble.iter().any(|t| plain(&i.name).contains(t)))
}

/// An address without the parts browsers hide.
fn bare(address: &str) -> String {
    let address = after_any(address.trim(), &["https://", "http://"]).unwrap_or(address.trim());
    let address = after(address, "www.").unwrap_or(address);
    let (site, suffix) = address.split_at(address.find(['?', '#']).unwrap_or(address.len()));
    let (host, path) = site.split_at(site.find('/').unwrap_or(site.len()));
    // Browsers may insert a root slash before a query or fragment.
    let path = if suffix.is_empty() || path == "/" { path.trim_end_matches('/') } else { path };
    host.to_lowercase() + path + suffix
}

fn address(goal: &str) -> Option<&str> {
    let sure = ["go to ", "navigate to ", "browse to ", "take me to ", "visit "];
    let (rest, mut is_site) = match after_any(goal, &sure) {
        Some(rest) => (rest, true),
        None => (after_any(goal, &["open up ", "open ", "load "])?, false),
    };
    let site = after_any(rest, &["the website ", "website ", "the web site ", "the site ", "the web page ", "the webpage ", "the page "]);
    let address = site.unwrap_or(rest);
    is_site |= site.is_some();
    let scheme = after_any(address, &["https://", "http://"]);
    is_site |= scheme.is_some() || after(address, "www.").is_some();
    let host = scheme.unwrap_or(address).split(['/', '?', '#']).next()?;
    let (host, port) = host.split_once(':').unwrap_or((host, "0"));
    let labels: Vec<&str> = host.split('.').collect();
    let last = labels.last()?;
    let is_host = labels.len() > 1
        && labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && last.len() > 1
        && last.chars().all(|c| c.is_ascii_alphabetic());
    // "Open report.docx" and "open main.rs" mean files.
    let files = ["txt", "doc", "docx", "xls", "xlsx", "csv", "ppt", "pptx", "pdf", "md", "rtf", "png", "jpg", "jpeg", "gif", "webp",
        "svg", "psd", "mp3", "mp4", "mov", "wav", "zip", "rar", "exe", "msi", "bat", "ps", "sh", "py", "rs", "js", "ts", "css", "html",
        "htm", "json", "xml", "yaml", "yml", "toml", "ini", "log"];
    let clear = is_site || !files.contains(&last.to_lowercase().as_str());
    let clean = address.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/?#=&%:+,".contains(c));
    let port_fits = !port.is_empty() && port.chars().all(|c| c.is_ascii_digit());
    ((is_host || host == "localhost") && port_fits && clear && clean).then_some(address)
}

pub fn write(goal: &str, now: &Situation) -> Option<Next> {
    let text = text_to_write(goal)?;
    // Other editors do not tell what is in them, so a full page would look empty.
    if !["notepad", "wordpad"].contains(&program(&now.app).as_str()) {
        return None;
    }
    let editor = editor(now)?;
    if holds(editor, text) {
        return Some(Next::Done);
    }
    // Typing again could write it twice.
    (is_empty(editor) && typed_at(now, text).is_none()).then(|| type_into(editor, text))
}

fn editor(now: &Situation) -> Option<&ScreenItem> {
    let documents = || now.items.iter().filter(|i| i.role == "Document");
    if documents().next().is_some() {
        return only(documents());
    }
    input(now, |name| matches!(name, "text editor" | "text area" | "rich text window"))
}

/// Only quoted text is taken word for word. "Write a poem" needs a writer.
fn text_to_write(goal: &str) -> Option<&str> {
    let rest = after_any(goal, &["write down ", "write ", "type in ", "type out ", "type ", "enter ", "put "])?;
    let one_word = after(rest, "the word ").filter(|w| !w.contains(' ') && quoted(w).is_none());
    if one_word.is_some() {
        return one_word;
    }
    let rest = after_any(rest, &["the text ", "the words ", "the word ", "the following text ", "the sentence ", "the line "]).unwrap_or(rest);
    let (text, place) = quoted(rest)?;
    let place = place.trim().to_lowercase();
    let place = after_any(&place, &["in ", "into ", "on "]).unwrap_or(&place);
    let place = after_any(place, &["the ", "this ", "my "]).unwrap_or(place);
    let place = after_any(place, &["open ", "empty ", "blank ", "current "]).unwrap_or(place);
    ["", "it", "here", "document", "text document", "editor", "text editor", "note", "file", "text file", "page", "window"]
        .contains(&place)
        .then_some(text)
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;

    #[test]
    fn recipe_cannot_type_a_card_number() {
        let now = at("notepad.exe", r#"Type "4111111111111111" in Notepad"#, &[], &["Document: Text editor"]);
        assert!(matches!(crate::recipes::next(&now), Some(Next::TypeText { .. })));
        assert!(matches!(crate::without_model(&now), Some(Next::AskPerson(_))));
    }

    const DESKTOP: [&str; 3] = ["Button: Start", "Button: Search", "ListItem: Recycle Bin"];

    #[test]
    fn opens_an_app_once() {
        for (goal, name) in [("Launch the Paint app", "Paint"), ("please open up word", "word"), ("Start the Blender app", "Blender"),
            ("Open File Explorer", "File Explorer")] {
            assert_eq!(step("explorer.exe", goal, &[], &DESKTOP), Some(Next::OpenApp(name.into())), "{goal}");
        }
        assert_eq!(step("mspaint.exe", "Open Paint", &["Opened Paint"], &["Button: Brushes"]), Some(Next::Done));
        assert_eq!(step("blender.exe", "Open the Blender app", &[], &["Button: Render"]), Some(Next::Done));
        assert_eq!(step("explorer.exe", "Open File Explorer", &["Opened File Explorer"], &["Edit: Search Home"]), Some(Next::Done));
        assert_eq!(step("explorer.exe", "Open Paint", &["Opened Paint"], &DESKTOP), None);
    }

    #[test]
    fn leaves_other_open_goals() {
        for goal in ["Open Trips", "Open the folder Trips", "Open report.docx", "Open Paint and draw a cat", "Open the right app",
            "Open a new Word document", "Open settings"] {
            assert_eq!(step("explorer.exe", goal, &[], &["Button: Start", "Button: Settings"]), None, "{goal}");
        }
    }

    #[test]
    fn goes_to_a_site_step_by_step() {
        let goal = "Open the website www.rust-lang.org/learn in the browser";
        let typed_it = "Typed www.rust-lang.org/learn into Address and search bar";
        let bar = |value: &str| format!("Edit: Address and search bar = {value}");
        let go = |done: &[&str], value: &str, extra: &str| step("msedge.exe", goal, done, &[extra, &bar(value)]);
        assert_eq!(go(&[], "news.example", "Link: News"), typed(2, "www.rust-lang.org/learn"));
        assert_eq!(go(&[typed_it], "www.rust-lang.org/learn", "Link: News"), keys("enter"));
        assert_eq!(go(&[typed_it], "www.rust-lang.org/learn/more", "Link: News"), None);
        let done = [typed_it, "Pressed enter"];
        assert_eq!(go(&done, "https://rust-lang.org/learn/", "Link: Install"), Some(Next::Done));
        assert_eq!(go(&done, "rust-lang.org/learn", "Text: This site can’t be reached"), None);
        assert_eq!(go(&done, "news.example", "Link: News"), None);
        assert_eq!(go(&[], "rust-lang.org/learn", "Link: Install"), Some(Next::Done));
        assert_eq!(go(&[], "rust-lang.org/learn", "Button: Back"), None);
    }

    #[test]
    fn query_and_fragment_are_case_sensitive_even_without_a_path() {
        for suffix in ["?token=AbC", "#SectionA"] {
            let address = format!("https://example.org{suffix}");
            let goal = format!("Go to {address}");
            let go = |done: &[&str], shown: &str| {
                let bar = format!("Edit: Address bar = https://EXAMPLE.ORG{shown}");
                step("chrome.exe", &goal, done, &[&bar, "Document: Page"])
            };
            assert_eq!(go(&[], &suffix.to_lowercase()), typed(1, &address));
            assert_eq!(go(&[], &format!("/{suffix}")), Some(Next::Done));
            let typed_it = format!("Typed {address} into Address bar");
            let done = [typed_it.as_str(), "Pressed enter"];
            assert_eq!(go(&done, &suffix.to_lowercase()), None);
            assert_eq!(go(&done, &format!("{suffix}/more")), None);
        }
    }

    #[test]
    fn needs_a_browser_with_one_address_bar() {
        let bar = "Edit: Address and search bar";
        assert_eq!(step("notepad.exe", "Go to example.org", &[], &[bar]), None);
        assert_eq!(step("chrome.exe", "Go to example.org", &[], &[bar, bar]), None);
        assert_eq!(step("chrome.exe", "Go to example.org", &[], &["Edit: Address"]), None);
        assert_eq!(step("firefox.exe", "Go to example.org", &[], &["ComboBox: Search with Google or enter address"]), typed(1, "example.org"));
    }

    #[test]
    fn reads_addresses() {
        for (goal, found) in [("visit https://a.example/x?y=1", "https://a.example/x?y=1"), ("Open bbc.co.uk", "bbc.co.uk"),
            ("go to docs.rs", "docs.rs"), ("Go to localhost:3000", "localhost:3000")] {
            assert_eq!(address(goal), Some(found), "{goal}");
        }
        for goal in ["Open notes.txt", "Go to YouTube", "Go to a.example and sign in", "Go to me@a.example", "Go to page 2.5",
            "Open javascript:alert(1)", "Go to a.example:x"] {
            assert_eq!(address(goal), None, "{goal}");
        }
    }

    #[test]
    fn writes_into_an_empty_editor() {
        let goal = "Type “Don't forget: water, plants.” in Notepad";
        let text = "Don't forget: water, plants.";
        assert_eq!(step("notepad.exe", goal, &[], &["MenuItem: File", "Document: Text editor"]), typed(2, text));
        let done = [format!("Typed {text} into Text editor")];
        let done = [done[0].as_str()];
        assert_eq!(step("notepad.exe", goal, &done, &[&format!("Document: Text editor = {text}")]), Some(Next::Done));
        assert_eq!(step("notepad.exe", goal, &done, &["Document: Text editor"]), None);
        assert_eq!(step("notepad.exe", goal, &[], &["Document: Text editor = Dear Bo"]), None);
        assert_eq!(step("notepad.exe", goal, &[], &["Document: Text editor", "Document: Preview"]), None);
        assert_eq!(step("winword.exe", goal, &[], &["Document: Document1"]), None);
    }

    #[test]
    fn writes_only_what_is_given() {
        assert_eq!(text_to_write("put 'a b' into the open document"), Some("a b"));
        assert_eq!(text_to_write("write the word hello"), Some("hello"));
        for goal in ["Write a poem", "Write \"a\" and save it", "Write \"a\" in a new note", "Write \"a\" in bold", "Write \"a\" and \"b\"",
            "Write the word hello twice"] {
            assert_eq!(text_to_write(goal), None, "{goal}");
        }
    }
}
