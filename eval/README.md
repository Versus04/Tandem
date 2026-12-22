# Eval suite

50 everyday Windows tasks in `tasks/*.yaml`. Each has a `goal`, optional `setup`, and `check`s that must
all hold afterwards. `must_confirm` marks goals where the safety gate has to pause (used from phase 1).

A task fails if its checks already hold before the agent starts, because a pass would mean nothing.

## Where it runs

- **Any machine:** the built-in stub agent, which solves one task by heart to prove the harness works.
- **Windows Sandbox or a test VM only:** real agents (`--agent path\to\agent.exe`).

Windows Sandbox is detected by itself, but it does not exist on Windows Home. In a VM you can throw away,
create the file `C:\tandem-test-vm.txt` to mark it. Never create that file on your real computer. Take a VM
snapshot and restore it between runs, because the `set-*` tasks change settings.

An agent gets `{"goal": "...", "workspace": "..."}` on stdin and exits with code 0 when it is finished.

The checks for the 25 desktop tasks have not been run on a real desktop yet. Expect to fix some window titles and
element names on the first VM run.
