# Decisions

| Date | Decision | Why |
|---|---|---|
| 2026-12-22 | Build fresh in Rust, separate from DeskAgent (`../vektor`) and Freefall | Shubham's choice. The plan's Windows-first, skills-first design with a path to macOS |
| 2026-12-22 | Read the element tree with one cached UI Automation request | One cross-process call for the whole window instead of several per element |
| 2026-12-22 | The eval runner refuses real agents outside Windows Sandbox or a marked VM | Standing rule: no agent actions on the real desktop. Only the harmless stub runs elsewhere |
| 2026-12-22 | Grounding samples get their correct boxes from the element tree | No hand labelling, and boxes match the pixels |
| 2026-12-22 | UI built before phase 0 finished, on the Vektor design from the DeskAgent project | Shubham's choice |
| 2026-12-22 | Show who handled each step (skill, quick command, local or cloud model), sized by time | Makes "faster with use" visible, which is the wedge |
| 2026-12-22 | Who handled each step moved behind "Details". Home shows how much faster each routine got | Model names mean little to most people, time saved does |
| 2026-12-22 | The UI says "routine" where the code says skill, and modes are plain sentences ("Do it for me") | People should not have to learn words before they can use it |
| 2026-12-22 | Apps moved into Settings, and Current task shows only while there is one | Three places to go instead of six |
| 2026-12-22 | A confirmation with no answer in 30 s skips the step | Silence must never mean yes |
| 2026-12-22 | A skill runs only on its exact phrases (case and punctuation ignored) | A loose match could run the wrong routine |
| 2026-12-22 | UI state is in the webview's local storage for now | SQLite comes with the real activity log in phase 1 |
| 2026-12-22 | Deleting a skill or clearing history can be undone for 10 seconds, and only the latest one | Saved at once, with the copy kept in memory, so closing the app makes it final. Clearing all history still asks first |
| 2026-12-22 | Quick bar shortcut falls back from Ctrl Alt Space to Ctrl Shift Space, then Alt Shift Space | Another app already owned the first one on the dev laptop |
| 2026-12-22 | A run with a skipped step shows "Partly done", not "Completed" | A skipped send must never look sent |
| 2026-12-22 | Pausing holds the confirmation countdown but keeps the question on screen | People need time to read what can't be undone |
| 2026-12-22 | Sample tasks show no cloud steps unless the model address is https | Plain http is only accepted for this computer, and Settings promises that what the model sees stays here |
| 2026-12-22 | Planner works in dry run only, with any OpenAI-compatible service | Useful before a VM exists, and no lock-in to one model |
| 2026-12-22 | "Ready" means the model setup is filled in, not that the model was tried | Trying it would send a request nobody asked for |
| 2026-12-22 | The last model is remembered per service address, keys are not | Switching back should not mean setting up again. Keys stay in Windows Credential Manager |
| 2026-12-22 | The exact request is shown before every send, not only the first | Each window holds different private text |
| 2026-12-22 | While a plan is awaited, a new task is refused until the person chooses to stop waiting | Dropping either task silently hides what happened to it |
| 2026-12-22 | Only the person's answer joins the task, never the model's question | Screen text can shape the question, and the planner follows the task |
| 2026-12-22 | The model sees one window the person picks, as text, never a picture | Least data that can still make a plan |
| 2026-12-22 | Readable app names are for display only | Blocking and requests keep using the process name, which stays visible on hover |
| 2026-12-22 | The first real action is moving files inside one folder, in its own crate `crates/executor` | Useful without mouse, keyboard or a model, can be undone, and the planner stays unable to act |
| 2026-12-22 | The UI approves a plan by number, once, and never sends a path | What was shown is what runs |
| 2026-12-22 | "Organize my downloads folder" shows its list and waits for a click in every mode, also when a skill has that phrase | The list is the dry run, and an old simulated skill must not pretend to move files |
| 2026-12-22 | Files are sorted by extension into six folders. Unknown types, empty files and anything unfinished stay | A wrong guess is worse than a file left alone, and browsers keep empty placeholders while downloading |
| 2026-12-22 | Moves use `MoveFileExW` without flags | `std::fs::rename` replaces the target on Windows. This never replaces and never copies to another drive |
| 2026-12-22 | Undo checks the files against the journal, and takes the latest run first. Ten runs are kept, an undone one is forgotten | A crash can hide the last move. The journal holds private file names |
| 2026-12-22 | Own look instead of the Vektor design: Windows system font, neutral greys, one green, compact rows, light and dark | The warm background, clay accent and big prompt box looked like a generated web page, not a Windows app |
| 2026-12-22 | macOS-style look: tinted sidebar, grouped lists, blue controls, green only for done. Windows title bar stays. Replaces the Windows look | The owner asked for it. Real window buttons keep snapping and accessibility working |
| 2026-12-22 | Bundle the Inter font (`@fontsource-variable/inter`, OFL) | Apple does not license San Francisco for Windows apps. Bundled, so nothing is downloaded when the app runs |
| 2026-12-22 | The whole window is glass, using the Windows acrylic material, on Windows 11 22H2 and later. Lists and fields are frosted panels. Questions that need an answer stay solid | The owner asked for it. The older Windows blur makes windows lag while dragged. Adds `windows-version`, which Tauri already used |
| 2026-12-22 | The window frame is always drawn as active | Windows paints glass flat grey in windows that are not in front. The title bar no longer dims there |
| 2026-12-22 | Time is drawn as a ruler (the "rail"): as long as a routine's first run, one tick a second, filled as far as the run got | What is left empty is the time saved, which is what Tandem is for. One drawing replaces two kinds of bars |
| 2026-12-22 | The rail is black or white, never blue or green | Blue means you can press it and green means done. Plain ink also reads on glass over any wallpaper |
| 2026-12-22 | Both answers to "this can't be undone" look the same, and the question appears at once, without a fade | A blue button gets pressed out of habit |
| 2026-12-22 | No "New task" button and no logo in the sidebar. Settings sits with the other places | Home is where a task starts (Ctrl K still goes there), and the title bar already says Tandem |
| 2026-12-22 | The sidebar and the bar with "Move" or "Send" float, titles have no bar behind them, panels and buttons have no borders. Only titles and that bar blur the page under them | Fewer lines, and the desktop blur stays the only large glass effect |
| 2026-12-22 | "Move" and "Send" stay at the end of the page, not in the title | People should pass what will be moved or sent before they reach the button |
| 2026-12-22 | Home is one box in the middle and at most three things to press. Lists, step counts and recent tasks are on their own pages | Too much text made the first screen hard to read. A sample still says "Sample" |
| 2026-12-23 | Figtree (`@fontsource-variable/figtree`, OFL) instead of Inter, one size larger | Inter looked generic. Figtree is friendlier and still clear at small sizes |
| 2026-12-23 | Menus stay real `<select>` controls, styled with `appearance: base-select` | The system's menu ignored our look. This keeps the keyboard and screen reader behaviour without a menu library. An older web engine shows the system's menu |
| 2026-12-23 | License is Apache-2.0 | As the plan suggested. Permissive, with a patent grant |
| 2026-12-23 | A 4 GB GPU with local models is the starter tier | If it works there, it works on everything above. A cloud model stays optional |
| 2026-12-23 | No vision model. Rules, then recipes, then a small text model over the element list | Finding a button in a picture took 2.3 s and hit 15 of 20. Windows gives the exact place in under 0.2 s, and both models do not fit in 4 GB together. Apps without readable elements are out of reach for now |
| 2026-12-23 | The model picks an element by name, not by number | Small models copy a word more reliably than they match a number |
| 2026-12-23 | Rules decide before the model, and check its answer after | No model ever asked the person when it had to. The rules can only ask, so text on a screen can't make them act |
| 2026-12-23 | Recipes read the goal strictly and stay quiet when anything is unusual | A wrong step costs more than asking the model |
| 2027-01-01 | Guard recipe steps too and require an explicit untitled document before using Ctrl+S for Save As | Recipes can produce sensitive text and existing files can lack extensions |
| 2027-01-01 | Score typed text literally and list accepted app aliases explicitly | Substring matching missed changes to the requested payload |
| 2027-01-01 | Check payment confirmations before navigation wording, preserve URL query and fragment case, and require explicit typing answers in evals | A payment can also say Continue, URL suffixes can identify different pages, and missing answers rewarded arbitrary text |

## Open

- The wedge. The plan suggests "learns your routines" for Windows power users.
- Hardware tier and default models (the phase 0 gate).
