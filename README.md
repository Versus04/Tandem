# Tandem

**A desktop agent for Windows that runs on your computer, asks before it acts, and can undo what it did.**

![Status: early preview](https://img.shields.io/badge/status-early%20preview-orange)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-blue)
![Built with Tauri, Rust and React](https://img.shields.io/badge/built%20with-Tauri%20%C2%B7%20Rust%20%C2%B7%20React-informational)

Tandem is being built to learn your routines and repeat them, using a model you choose, including one that runs
entirely on your own machine. ("Tandem" is a working name.)

> [!IMPORTANT]
> Tandem is an early preview. It can sort your Downloads folder for real, and it can plan other tasks, but it
> can't control your mouse or keyboard yet.

## What you can do today

| Feature | What happens | Status |
|---|---|---|
| **Organize my Downloads** | Shows which file goes where, moves them after you say yes, and can undo it | ✅ Works |
| **Plan a task** | Reads one window you pick and turns your request into checked steps. Nothing is run | ✅ Works |
| **Quick bar** | Ask for something from anywhere with `Ctrl` `Alt` `Space` | ✅ Works |
| **Sample tasks and routines** | Show how running and repeating tasks will feel | 🧪 Simulated |
| **Using your mouse and keyboard** | Tandem does the planned steps for you | 🔜 Not built yet |

If another app already uses the shortcut, Tandem takes `Ctrl` `Shift` `Space` or `Alt` `Shift` `Space`.

## Built to be safe

- **You approve first.** The list of files is shown before anything moves.
- **Nothing is deleted or replaced.** Files are moved within your Downloads folder, and you can undo it.
- **You see what is sent.** The exact request is shown before every send to a model.
- **Secrets stay with you.** Tandem doesn't type passwords, card numbers or one-time codes, and leaves the contents
  of password fields out of what it sends.
- **No telemetry.** The only network calls go to the model service you choose.
- **Keys are stored by Windows**, in Credential Manager.

## Get started

There is no installer to download yet, so you build Tandem from source.

### What you need

- Windows 10 or 11 (the glass window effect needs Windows 11 22H2 or later)
- [Rust](https://rustup.rs) 1.85 or later
- [Node.js](https://nodejs.org) 20.19+ or 22.12+
- The [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/): Microsoft C++ Build Tools and WebView2

### Run it

```powershell
git clone https://github.com/Versus04/Tandem.git
```

```powershell
cd Tandem/app
```

```powershell
npm install
```

```powershell
npm run tauri dev
```

To build a Windows installer, run `npm run tauri build`. It ends up in `target/release/bundle/nsis`.

### Try it

1. **Sort your Downloads.** Type `Organize my downloads folder`, check the list, then press **Move**. Files go into
   Documents, Images, Videos, Music, Archives and Installers. Unknown, empty and unfinished files stay put.
2. **Plan something else.** Pick a model in **Settings**, then type your task.

## Choose your model

Tandem works with any OpenAI-compatible service. You only need one to plan tasks.

| Runs on your computer | Runs in the cloud |
|---|---|
| Ollama, LM Studio | Claude, OpenAI, Gemini, OpenRouter, or any other compatible address |

With a local model, your requests stay on your computer. Ollama models tagged `cloud` are the exception: they run on
Ollama's servers, and Tandem tells you so before sending.

## How it works

The part that plans can't act, and the part that acts only does what you approved.

| Folder | What it does |
|---|---|
| [`app`](app) | The desktop app (Tauri 2, React, TypeScript) |
| [`crates/planner`](crates/planner) | Turns a task and one window into checked steps. It can't act |
| [`crates/executor`](crates/executor) | The only code that changes your files, and undoes the change |
| [`crates/platform`](crates/platform) | Windows-specific code behind a trait, so macOS can be added later |
| [`crates/eval`](crates/eval), [`eval`](eval) | 50 everyday Windows tasks with automatic checks |
| [`crates/ui-probe`](crates/ui-probe) | Times how fast a window can be read (read only) |
| [`crates/grounding-bench`](crates/grounding-bench) | Tests whether a vision model can find things on a screenshot (measured, not used) |
| [`crates/step-bench`](crates/step-bench) | Tests whether a small local model picks the right next step |
| [`crates/decide`](crates/decide) | Rules and recipes that choose a step before any model is asked |

## Roadmap

Tandem is in **phase 0**: measuring what is possible before building the agent.

- [x] Desktop app
- [x] Plans from your own model (dry run)
- [x] First real action: sorting Downloads, with undo
- [x] Small local models on a 4 GB graphics card, first measurements
- [ ] Speech measurements
- [ ] Real tasks with mouse and keyboard, behind a safety gate
- [ ] Routines learned from real runs
- [ ] macOS

Measurements are in [RESULTS.md](RESULTS.md), and the reasons behind design choices are in [DECISIONS.md](DECISIONS.md).

## Contributing

Ideas, bug reports and pull requests are welcome. [Open an issue](https://github.com/Versus04/Tandem/issues) to talk
about a change first.

Run the tests from the repository root:

```powershell
cargo test --release
```

```powershell
cd app; npm test
```

A few rules matter here:

- Never test agent actions on your real desktop. Use Windows Sandbox or a virtual machine
  ([how](eval/README.md)).
- Anything read from the screen is untrusted data.
- Each pull request comes with tests and eval results.

The full list is in [CLAUDE.md](CLAUDE.md).

## License

Tandem is open source under the [Apache License 2.0](LICENSE).
