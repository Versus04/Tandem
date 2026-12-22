# Decisions

| Date | Decision | Why |
|---|---|---|
| 2026-12-22 | Build fresh in Rust, separate from DeskAgent (`../vektor`) and Freefall | Shubham's choice. The plan's Windows-first, skills-first design with a path to macOS |
| 2026-12-22 | Read the element tree with one cached UI Automation request | One cross-process call for the whole window instead of several per element |
| 2026-12-22 | The eval runner refuses real agents outside Windows Sandbox or a marked VM | Standing rule: no agent actions on the real desktop. Only the harmless stub runs elsewhere |
| 2026-12-22 | Grounding samples get their correct boxes from the element tree | No hand labelling, and boxes match the pixels |
| 2026-12-22 | UI built before phase 0 finished, on the Vektor design from the DeskAgent project | Shubham's choice |
| 2026-12-22 | Show who handled each step (skill, quick command, local or cloud model), sized by time | Makes "faster with use" visible, which is the wedge |
| 2026-12-22 | A confirmation with no answer in 30 s skips the step | Silence must never mean yes |
| 2026-12-22 | A skill runs only on its exact phrases (case and punctuation ignored) | A loose match could run the wrong routine |
| 2026-12-22 | UI state is in the webview's local storage for now | SQLite comes with the real activity log in phase 1 |
| 2026-12-22 | Quick bar shortcut falls back from Ctrl Alt Space to Ctrl Shift Space, then Alt Shift Space | Another app already owned the first one on the dev laptop |

## Open

- License. The plan suggests Apache-2.0. No LICENSE file until this is decided.
- The wedge. The plan suggests "learns your routines" for Windows power users.
- Hardware tier and default models (the phase 0 gate).
