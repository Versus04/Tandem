import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
import { activeStep, CONFIRM_MS, isAsking, skippedSteps, stoppedAt, type Handler, type Mode, type Run, type RunState, type Step } from "./engine";
import * as store from "./store";

export function Mark({ size = 28 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" strokeWidth="2" aria-hidden="true">
      <circle cx="9" cy="12" r="5" stroke="var(--ink)" />
      <path d="M13 15A5 5 0 1 0 13 9" stroke="var(--accent)" />
    </svg>
  );
}

export const HANDLERS: Record<Handler, string> = {
  skill: "Your routine",
  quick: "No model needed",
  local: "Model on this computer",
  cloud: "Cloud model",
};

export const MODES: Record<Mode, { name: string; hint: string }> = {
  drive: { name: "Do it for me", hint: "Tandem uses your mouse and keyboard." },
  background: { name: "Do it in the background", hint: "You keep your mouse and keyboard." },
  guide: { name: "Show me how", hint: "Tandem tells you each step and you do it." },
  dry: { name: "Just list the steps", hint: "Nothing is changed." },
};

export function ModeSelect({ value, onChange }: { value: Mode; onChange: (mode: Mode) => void }) {
  return (
    <select className="mode" aria-label="How Tandem should do it" value={value}
      onChange={(e) => onChange(e.target.value as Mode)}>
      {(Object.keys(MODES) as Mode[]).map((m) => <option key={m} value={m} data-hint={MODES[m].hint}>{MODES[m].name}</option>)}
    </select>
  );
}

const STATES: Record<RunState, [string, string]> = {
  planning: ["Planning", "info"],
  running: ["Running", "live"],
  confirm: ["Needs your OK", "warning"],
  guide: ["Your turn", "warning"],
  paused: ["Paused", "quiet"],
  done: ["Done", "success"],
  stopped: ["Stopped", "quiet"],
};

/** Only a run that did everything is "Done". A skipped send must never look sent. */
function status(run: Run): [string, string] {
  if (run.plannedBy) return ["Plan ready", "info"];
  if (run.state === "done" && run.mode === "dry") return ["Steps only", "quiet"];
  if (run.state === "done" && skippedSteps(run).length) return ["Partly done", "warning"];
  return STATES[run.state];
}

/** `live` announces changes. Use it for the current run only, not for lists. */
export function StatusBadge({ run, live }: { run: Run; live?: boolean }) {
  const [label, tone] = status(run);
  return (
    <span className={`badge ${tone}`} role={live ? "status" : undefined}>
      {tone === "live" && <span className="pulse" />}
      {label}
    </span>
  );
}

interface Part { ms: number; done: number; look?: string }

/** Time as a ruler: `full` milliseconds long, one tick a second, inked where time was used. */
function Rail({ full, parts, look = "", from }: { full: number; parts: Part[]; look?: string; from?: number }) {
  // Longer runs get a tick for every 5 seconds, minute or 5 minutes, so the ticks never run together.
  const tick = [1000, 5000, 60_000].find((t) => full / t <= 40) ?? 300_000;
  return (
    <div className={`rail ${look}`} style={{ "--ticks": full / tick, "--from": from } as CSSProperties} aria-hidden="true">
      {parts.map((p, i) => (
        <i key={i} className={p.look} style={{ width: `${(p.ms / full) * 100}%` }}><b style={{ transform: `scaleX(${Math.min(p.done, 1)})` }} /></i>
      ))}
    </div>
  );
}

/** Nobody timed the steps when they were only listed, or done by hand. */
export const isTimed = (run: Run) => run.mode === "drive" || run.mode === "background";

/** A run on the ruler. With `first`, the time of a routine's first run, the rest of the ruler is time saved. */
export function RunRail({ run, first = 0, look }: { run: Run; first?: number; look?: string }) {
  const timed = isTimed(run);
  const steps = run.steps.map((s) => ({ ms: s.ms, done: run.mode === "dry" ? 0 : s.state === "done" ? 1 : s.spent / s.ms, look: s.state }));
  const parts = timed && run.planningMs ? [{ ms: run.planningMs, done: run.spent / run.planningMs, look: "thinking" }, ...steps] : steps;
  const total = parts.reduce((sum, p) => sum + p.ms, 0);
  return <Rail full={timed ? Math.max(total, first) : total} parts={parts} look={`${timed ? "" : "plain"} ${look ?? ""}`} />;
}

/** What a routine is for: how long it takes now, on a ruler as long as its first run. */
export function FasterRail({ first, now, look }: { first: number; now: number | null; look?: string }) {
  if (now === null) return <Rail full={first} parts={[]} look={look} />;
  const full = Math.max(first, now);
  return <Rail full={full} parts={[{ ms: now, done: 1 }]} look={look} from={full / now} />;
}

/** One segment per step, as wide as the time it took. Colour says who handled it. */
export function StepTrack({ run }: { run: Run }) {
  return (
    <div className="track" aria-hidden="true">
      {run.steps.map((s, i) => <div key={i} className={`seg ${s.handler} ${s.state}`} style={{ flexGrow: s.ms }} />)}
    </div>
  );
}

export function Legend({ run }: { run: Run }) {
  const used = [...new Set(run.steps.map((s) => s.handler))];
  return (
    <ul className="legend" aria-label="Who handles the steps">
      {used.map((h) => {
        const count = run.steps.filter((s) => s.handler === h).length;
        return (
          <li key={h}>
            <i className={`dot ${h}`} />
            {HANDLERS[h]} <b>{count}</b>
          </li>
        );
      })}
    </ul>
  );
}

export const seconds = (ms: number) => (ms < 9950 ? `${(ms / 1000).toFixed(1)} s` : `${Math.round(ms / 1000)} s`);

export function ago(time: number, now = Date.now()): string {
  const minutes = Math.floor((now - time) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${minutes} min ago`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)} h ago`;
  return new Date(time).toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

export function headline(run: Run): string {
  if (run.plannedBy) return "Plan ready, nothing was changed";
  if (run.state === "planning") return "Working out the steps";
  if (run.state === "done") {
    const skipped = skippedSteps(run).length;
    if (run.mode === "dry") return "These are the steps. Nothing was changed";
    return skipped ? `Finished, ${skipped} ${skipped === 1 ? "step" : "steps"} skipped` : "All steps finished";
  }
  if (run.state === "stopped") {
    const step = stoppedAt(run);
    return step ? `Stopped at “${step.title}”` : "Stopped before the first step";
  }
  return activeStep(run)?.title ?? "";
}

export function ConfirmCard({ run, onYes, onNo }: { run: Run; onYes: () => void; onNo: () => void }) {
  const step = activeStep(run);
  if (!isAsking(run) || !step) return null;
  return <Question key={step.title} run={run} step={step} onYes={onYes} onNo={onNo} />;
}

function Question({ run, step, onYes, onNo }: { run: Run; step: Step; onYes: () => void; onNo: () => void }) {
  // The answer is timed, so take keyboard and screen reader users to it. Focus goes to
  // the card and not a button: a key pressed at that moment must not answer.
  const card = useRef<HTMLElement>(null);
  useEffect(() => card.current?.focus(), []);
  return (
    <section ref={card} tabIndex={-1} className="confirm" role="alertdialog" aria-labelledby="confirm-title" aria-describedby="confirm-text">
      <div>
        <h2 id="confirm-title">{step.title}?</h2>
        <p id="confirm-text">{step.consequence} This can't be undone.</p>
      </div>
      <div className="row">
        <span className="meta num">{run.state === "paused" ? "On hold. Resume to answer." : `Skips in ${Math.ceil(run.confirmLeft / 1000)} s. Pause to hold.`}</span>
        <button className="btn" disabled={run.state === "paused"} onClick={onNo}>Skip this step</button>
        {/* Not the blue button: nothing here should be pressed out of habit. */}
        <button className="btn" disabled={run.state === "paused"} onClick={onYes}>{step.title}</button>
      </div>
      <i className="left" style={{ transform: `scaleX(${run.confirmLeft / CONFIRM_MS})` }} aria-hidden="true" />
    </section>
  );
}

export function Empty({ icon, title, action, children }: { icon?: ReactNode; title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <div className="empty">
      {icon}
      <h2>{title}</h2>
      <p>{children}</p>
      {action}
    </div>
  );
}

/** Two presses of Escape within half a second stop the task. */
export function onDoubleEscape(stop: () => void = store.stop) {
  let last = 0;
  return (e: KeyboardEvent) => {
    if (e.key !== "Escape" || e.repeat) return;
    const now = performance.now();
    if (now - last < 500) stop();
    last = now;
  };
}
