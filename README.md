# Tandem

An open source, local-first desktop agent for Windows that learns your routines. Working name, early:
the app sorts your Downloads folder after you approve the list, plans other tasks with a model you choose, and plays a few
simulated samples. It does not use your mouse or keyboard yet.

- `app`: the desktop app (Tauri 2, React). The Apps page and the planner read real windows, sample tasks are simulated,
  except "Organize my downloads folder"
- `crates/planner`: turns a task and one window into checked steps, using the model you choose. It can't act
- `crates/executor`: the only code that changes anything. Moves files inside one folder after a yes, and undoes it
- `crates/platform`: element tree, window capture and file moves behind traits
- `crates/ui-probe`: times both on a real window (read only)
- `crates/grounding-bench`: tests whether a vision model can find an element on a screenshot
- `crates/eval` and `eval/tasks`: 50 everyday Windows tasks with automatic checks

See `RESULTS.md` for measurements, `DECISIONS.md` for choices and `CLAUDE.md` for the rules and commands.
