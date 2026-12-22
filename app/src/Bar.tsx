import { ArrowUp, Maximize2, Pause, Play, Square } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { hideBar, receive, resizeBar, send, showMain, type ToBar } from "./bridge";
import { isAsking, isOver, isWaiting, type Mode } from "./engine";
import { ConfirmCard, headline, Mark, MODES, onDoubleEscape, StepTrack } from "./parts";

/** The small window that floats over other apps. It holds no state of its own. */
export function Bar() {
  const [main, setMain] = useState<ToBar>({ run: null, mode: "drive", error: null });
  const [goal, setGoal] = useState("");
  const [mode, setMode] = useState<Mode | null>(null);
  const [hidden, setHidden] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const { run } = main;
  const busy = run !== null && !isOver(run);
  const show = run && (busy || run.id !== hidden) ? run : null;

  useEffect(() => {
    const stop = receive("to-bar", setMain);
    send("to-main", { type: "hello" });
    return stop;
  }, []);
  useEffect(() => {
    const observer = new ResizeObserver(() => box.current && resizeBar(box.current.offsetHeight));
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const twice = onDoubleEscape(() => send("to-main", { type: "stop" }));
    const keys = (e: KeyboardEvent) => {
      if (busy) twice(e);
      else if (e.key === "Escape") hideBar();
    };
    addEventListener("keydown", keys);
    return () => removeEventListener("keydown", keys);
  }, [busy]);

  const current = mode ?? main.mode;
  return (
    <div className="bar" ref={box}>
      {show ? (
        <>
          <div className="bar-row" data-tauri-drag-region>
            <Mark size={24} />
            <div className="grow" data-tauri-drag-region>
              <strong>{headline(show)}</strong>
              <span className="meta">{show.goal}</span>
            </div>
            {busy && show.state !== "guide" && (
              <button className="btn icon" aria-label={show.state === "paused" ? "Resume" : "Pause"} onClick={() => send("to-main", { type: "pause" })}>
                {show.state === "paused" ? <Play size={16} /> : <Pause size={16} />}
              </button>
            )}
            {show.state === "guide" && <button className="btn primary" onClick={() => send("to-main", { type: "stepDone" })}>I've done it</button>}
            {busy
              ? <button className="btn icon danger" aria-label="Stop" onClick={() => send("to-main", { type: "stop" })}><Square size={14} /></button>
              : <button className="btn" onClick={() => { setHidden(show.id); setGoal(""); }}>New task</button>}
            <button className="btn icon" aria-label="Open Tandem" onClick={showMain}><Maximize2 size={14} /></button>
          </div>
          {!isWaiting(show) && !isAsking(show) && !show.plannedBy && <StepTrack run={show} />}
          <ConfirmCard run={show} onYes={() => send("to-main", { type: "confirm" })} onNo={() => send("to-main", { type: "deny" })} />
        </>
      ) : (
        <form className="bar-row" data-tauri-drag-region onSubmit={(e) => {
          e.preventDefault();
          if (goal.trim()) send("to-main", { type: "start", goal, mode: current });
        }}>
          <Mark size={24} />
          <input className="grow" autoFocus aria-label="Task" placeholder="Ask Tandem to do something" value={goal} onChange={(e) => setGoal(e.target.value)} />
          <select aria-label="Mode" value={current} title={MODES[current].hint} onChange={(e) => setMode(e.target.value as Mode)}>
            {(Object.keys(MODES) as Mode[]).map((m) => <option key={m} value={m}>{MODES[m].name}</option>)}
          </select>
          <button className="btn primary icon" aria-label="Start task" disabled={!goal.trim()}><ArrowUp size={16} /></button>
        </form>
      )}
      {!show && main.error && <p className="error-text bar-error" role="status">{main.error}</p>}
    </div>
  );
}
