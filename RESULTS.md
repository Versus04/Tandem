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

Not measured. `grounding-bench` collects samples and scores any OpenAI-compatible server. It was tested only
against a fake server, which confirmed the hit, miss and unreadable counts.

| Model | Download | Hit rate | Median latency |
|---|---|---|---|
| qwen3-vl:2b | 1.9 GB | | |
| qwen3-vl:4b | 3.3 GB | | |
| qwen3-vl:8b | 6.2 GB | | |
| Cloud model (not chosen) | none | | |

The 8B model is larger than this GPU's 4 GB, so it will run partly on the CPU.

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

The plan's Standard tier starts at an 8 GB GPU. This laptop has 4 GB, so it fits the **Light** tier: fast paths and
skills locally, cloud model for new tasks. Spike 2 will show whether a 2B model is still useful here.
