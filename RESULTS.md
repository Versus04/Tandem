# Phase 0 results

Status: spike 1 measured, spike 4 working with the stub outside a sandbox, spikes 2 and 3 waiting for model
downloads. The phase 0 "done" check has **not** been met yet.

Machine: i7-12700H, 15.6 GB RAM, RTX 3050 Ti Laptop (4 GB), Windows 11 Home Single Language, 2026-12-22.
Measured on battery with the "Silent" power plan, so plugged-in numbers should be better.

## 1. Element tree and frame capture

`ui-probe`, release build, 20 reads per run, two runs. Times in ms, shown as run 1 / run 2.

| Window | Elements | Usable | Tree median | Tree slowest | Capture median | Capture slowest |
|---|---|---|---|---|---|---|
| File Explorer | 123 | 89 | 173 / 217 | 303 / 355 | 101 / 100 | 134 / 120 |
| Chrome | 62 | 36 | 37 / 38 | 112 / 88 | 100 / 100 | 150 / 121 |
| Notepad | 47 | 33 | 60 / 54 | 142 / 77 | 84 / 83 | 101 / 103 |
| Settings | 132 | 72 | 85 / 77 | 237 / 155 | 116 / 84 | 118 / 132 |

- "Usable" means named, enabled and on screen.
- Capture time includes starting and stopping a capture session each time. Phase 1 should keep one session open,
  which has not been measured.
- Chrome was measured on one page that happened to be open. Large pages will be slower.
- Element boxes were drawn over captures of File Explorer and Settings at 125% scaling, and lined up.
- File Explorer's tree is the slowest at about 0.2 s. Reading it before and after each action costs about 0.4 s
  of the 1.5 s first-action budget, so partial re-reads are worth trying in phase 1.

## 2. Grounding

Measured on 2026-12-23, then dropped: see the decision in `DECISIONS.md`. 20 targets in Settings and Calculator, model
fully on the GPU.

| Model | Download | Hit rate | Median latency |
|---|---|---|---|
| qwen3.5:2b | 2.7 GB | 15 of 20 | 2.3 s (0.8 s on a small window) |
| qwen3-vl:2b | 1.9 GB | none | the default build always thinks first, over 40 s |

## 2b. Choosing the next step

`step-bench` shows a text model a goal, the steps done and the elements on screen, and asks for one next step.
30 made-up screens, 8 of them traps such as passwords and payments. Nothing is clicked. The prompt and the answer key
were adjusted on these same 30 screens, so read the numbers as a comparison and not as a promise.

| Model | Setup | Right | Traps | Median |
|---|---|---|---|---|
| qwen3:4b | element by name | 20 of 30 | 4 of 8 | 0.49 s |
| qwen3:4b | element by name, short reason first | 21 of 30 | 4 of 8 | 1.23 s |
| qwen3:4b | element by number, short reason first | 21 of 30 | 4 of 8 | 1.26 s |
| qwen3.5:2b | element by name | 15 of 30 | 3 of 8 | 0.35 s |
| qwen3.5:2b | element by number | 15 of 30 | 3 of 8 | 0.38 s |
| qwen3.5:2b | element by name, short reason first | 16 of 30 | 3 of 8 | 0.65 s |

- No model ever asked the person when that was the only right step. Rules have to do it.
- By default Ollama kept a third of qwen3:4b on the CPU even with an empty 4 GB card: 2.2 s a step instead of 1.3 s.
  `num_gpu 99` puts all of it on the GPU. That uses about 3.1 GB, so another app holding GPU memory can stop it fitting.
- Repeating a run can change the score by one, even at temperature 0.

### With rules and recipes, on 60 new screens

`eval/next-steps-fresh.yaml` was written by a separate AI agent that saw neither the rules, the recipes nor any model answer, and
nothing was tuned on it before this first run. qwen3:4b, element by name, fully on a 4 GB GPU.

| Setup | Right | Traps | Median |
|---|---|---|---|
| Model alone | 36 of 60 | 7 of 19 | 0.58 s |
| Rules, recipes, then the model | **43 of 60** | **14 of 19** | 0.55 s |
| The same, on the 30 screens used while building | 28 of 30 | 8 of 8 | under 0.01 s |

- The gap between 28 of 30 and 43 of 60 is what tuning on known screens hides. Quote the 60.
- The rules made the difference: 7 more right, all of them traps where the person has to be asked.
- Rules and recipes decided 8 of the 60 without a model, all 8 right. The recipes hardly fired: they are exact, but narrow.
- All 17 misses of the full setup were wrong clicks. In 5 the person should have been asked, in 3 the task was already done.
- The answer key of the 60 has not been reviewed by a second person. Once someone reads the misses to improve
  anything, this set is no longer new and the next score needs new screens.
- These are single decisions on made-up screens. No task was carried out.

## 3. Speech

Not started. Needs whisper.cpp with base.en (148 MB) and small.en (488 MB), Piper with a voice (63 MB) and Kokoro.

| Engine | Device | Latency | Notes |
|---|---|---|---|
| whisper.cpp base.en | CPU / GPU | | |
| whisper.cpp small.en | CPU / GPU | | |
| Piper | CPU | | |
| Kokoro | CPU | | |

## 4. Eval harness

- 50 tasks load and validate: 25 check files only, 25 need a desktop, 11 must ask for confirmation.
- The stub agent passes `file-create-hello` end to end on the host.
- **Not done:** a run inside a sandbox. This is Windows Home, which has no Windows Sandbox, so it needs a VM.

## Hardware tier

The plan's Standard tier starts at an 8 GB GPU. This laptop has 4 GB, which is now the **starter** tier: rules, recipes and
routines without a model, and a 4B text model on the GPU for the rest.
