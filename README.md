# Tandem

An open source, local-first desktop agent for Windows that learns your routines. Working name, early:
the app is a UI preview that plays simulated tasks. It does not control your computer yet.

- `app`: the desktop app (Tauri 2, React). The Apps page reads real windows, tasks are simulated
- `crates/platform`: element tree and window capture behind one trait
- `crates/ui-probe`: times both on a real window (read only)
- `crates/grounding-bench`: tests whether a vision model can find an element on a screenshot
- `crates/eval` and `eval/tasks`: 50 everyday Windows tasks with automatic checks

See `RESULTS.md` for measurements, `DECISIONS.md` for choices and `CLAUDE.md` for the rules and commands.
