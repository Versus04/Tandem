import { useEffect, useRef, type ReactNode } from "react";
import { activeStep, isAsking, skippedSteps, stoppedAt, type Handler, type Mode, type Run, type RunState, type Step } from "./engine";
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
  skill: "Skill",
  quick: "Quick command",
  local: "Local model",
  cloud: "Cloud model",
};

export const MODES: Record<Mode, { name: string; hint: string }> = {
  guide: { name: "Guide", hint: "Tells you each step. You do the clicking." },
  dry: { name: "Dry run", hint: "Shows the steps and changes nothing." },
  drive: { name: "Drive", hint: "Uses your mouse and keyboard." },
  background: { name: "Background", hint: "Works in the app while you keep your mouse." },
};

export function ModePicker({ value, onChange }: { value: Mode; onChange: (mode: Mode) => void }) {
  return (
    <fieldset className="modes">
      <legend className="sr-only">How Tandem works on this task</legend>
      {(Object.keys(MODES) as Mode[]).map((mode) => (
        <label key={mode} title={MODES[mode].hint}>
          <input type="radio" name="mode" checked={value === mode} onChange={() => onChange(mode)} />
          <span>{MODES[mode].name}</span>
        </label>
      ))}
    </fieldset>
  );
}

const STATES: Record<RunState, [string, string]> = {
  planning: ["Planning", "info"],
  running: ["Running", "live"],
  confirm: ["Needs your OK", "warning"],
  guide: ["Your turn", "warning"],
  paused: ["Paused", "quiet"],
  done: ["Completed", "success"],
  stopped: ["Stopped", "error"],
};

/** Only a run that did everything is "Completed". A skipped send must never look sent. */
function status(run: Run): [string, string] {
  if (run.plannedBy) return ["Plan ready", "info"];
  if (run.state === "done" && run.mode === "dry") return ["Dry run", "quiet"];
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

/** One segment per step, as wide as the time it took. Colour says who handled it. */
export function StepTrack({ run }: { run: Run }) {
  const total = run.steps.reduce((sum, s) => sum + s.ms, 0);
  return (
    <div className="track" aria-hidden="true">
      {run.steps.map((s, i) => (
        <div key={i} className={`seg ${s.handler} ${s.state}`} style={{ flexGrow: Math.max(s.ms / total, 0.04) }}>
          <span style={{ transform: `scaleX(${s.state === "done" ? 1 : Math.min(s.spent / s.ms, 1)})` }} />
        </div>
      ))}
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
    if (run.mode === "dry") return "Dry run finished, nothing was changed";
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
        <button className="btn primary" disabled={run.state === "paused"} onClick={onYes}>{step.title}</button>
      </div>
    </section>
  );
}

export function Empty({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="empty">
      <h2>{title}</h2>
      <p>{children}</p>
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
