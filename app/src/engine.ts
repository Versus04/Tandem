// A run as a pure state machine: the UI calls advance() with the time that passed.
// Sample tasks (samples.ts) play here. Plans from a model are only shown, see planned().

/** What decided on a step. Showing this is how people see skills taking over from models. */
export type Handler = "skill" | "quick" | "local" | "cloud";
export type Mode = "guide" | "dry" | "drive" | "background";
/** Irreversible steps always wait for a yes, whatever the mode or handler. */
export type Risk = "read" | "navigate" | "edit" | "irreversible";

/** A checked step from the planner (crates/planner/src/check.rs). */
export interface PlannedStep {
  action: "open_app" | "click" | "type_text" | "press_keys" | "scroll" | "wait" | "ask_person";
  title: string;
  why: string;
  target: string | null;
  text: string | null;
  /** The target was on screen. Otherwise it is the model's guess. */
  seen: boolean;
  risk: Risk;
}

export interface StepPlan {
  detail?: PlannedStep;
  title: string;
  log: string;
  handler: Handler;
  ms: number;
  risk: Risk;
  /** What a confirmation says will happen. Required for irreversible steps. */
  consequence?: string;
}

export interface Plan {
  goal: string;
  app: string;
  planningMs: number;
  steps: StepPlan[];
  skillId?: string;
}

export type StepState = "next" | "active" | "done" | "skipped";
export interface Step extends StepPlan {
  state: StepState;
  spent: number;
}

export type RunState =
  | "planning"
  | "running"
  | "confirm" // an irreversible step waits for a yes
  | "guide" // guide mode waits for the person to do the step
  | "paused"
  | "done"
  | "stopped";

export interface Run {
  id: string;
  goal: string;
  app: string;
  mode: Mode;
  skillId?: string;
  state: RunState;
  /** State to go back to after a pause. */
  resume?: RunState;
  planningMs: number;
  /** Working time only. Waiting for the person does not count. */
  spent: number;
  confirmLeft: number;
  steps: Step[];
  startedAt: number;
  /** A real plan from this model. Nothing ran. */
  plannedBy?: string;
}

/** With no answer in this time, the step is skipped. Silence never means yes. */
export const CONFIRM_MS = 30_000;
const DRY_STEP_MS = 250;

export function start(plan: Plan, mode: Mode, now: number): Run {
  return {
    id: `${now}`,
    goal: plan.goal,
    app: plan.app,
    mode,
    skillId: plan.skillId,
    state: "planning",
    planningMs: plan.planningMs,
    spent: 0,
    confirmLeft: 0,
    steps: plan.steps.map((s) => ({ ...s, state: "next", spent: 0 })),
    startedAt: now,
  };
}

/** A finished dry run that holds a model's plan. Nothing in it can be carried out yet. */
export function planned(
  goal: string, app: string, model: string, local: boolean, steps: PlannedStep[], startedAt: number, spent: number,
): Run {
  return {
    id: `${startedAt}`, goal, app, mode: "dry", state: "done", planningMs: spent, spent, confirmLeft: 0, startedAt,
    plannedBy: model,
    steps: steps.map((detail) => ({
      title: detail.title, log: detail.why, handler: local ? "local" : "cloud", ms: 1, risk: detail.risk,
      state: "next", spent: 0, detail,
    })),
  };
}

export const isOver = (run: Run) => run.state === "done" || run.state === "stopped";
export const isWaiting = (run: Run) => run.state === "confirm" || run.state === "guide";
/** An irreversible step waits for an answer. A pause holds the countdown but the question stays,
 * and it can be answered after resuming. */
export const isAsking = (run: Run) => run.state === "confirm" || (run.state === "paused" && run.resume === "confirm");
export const skippedSteps = (run: Run) => run.steps.filter((s) => s.state === "skipped");
/** The step a stopped run was on. Undefined when it stopped while planning. */
export const stoppedAt = (run: Run) => (run.state === "stopped" ? skippedSteps(run).pop() : undefined);
export const activeStep = (run: Run) => run.steps.find((s) => s.state === "active");

function setActive(run: Run, change: Partial<Step>): Run {
  return { ...run, steps: run.steps.map((s) => (s.state === "active" ? { ...s, ...change } : s)) };
}

/** Moves to the next step, or finishes. */
function next(run: Run): Run {
  const index = run.steps.findIndex((s) => s.state === "next");
  if (index < 0) return { ...run, state: "done", confirmLeft: 0 };
  const step = run.steps[index]!;
  const steps = run.steps.map((s, i) => (i === index ? { ...s, state: "active" as const } : s));
  if (run.mode === "guide") return { ...run, steps, state: "guide", confirmLeft: 0 };
  if (step.risk === "irreversible" && run.mode !== "dry")
    return { ...run, steps, state: "confirm", confirmLeft: CONFIRM_MS };
  return { ...run, steps, state: "running", confirmLeft: 0 };
}

export function advance(run: Run, ms: number): Run {
  if (run.state === "confirm") {
    const confirmLeft = run.confirmLeft - ms;
    return confirmLeft > 0 ? { ...run, confirmLeft } : deny(run);
  }
  if (run.state === "planning") {
    const spent = run.spent + ms;
    return spent < run.planningMs ? { ...run, spent } : next({ ...run, spent: run.planningMs });
  }
  if (run.state !== "running") return run;

  const step = activeStep(run);
  if (!step) return next(run);
  const length = run.mode === "dry" ? DRY_STEP_MS : step.ms;
  const used = Math.min(ms, length - step.spent);
  const moved = setActive({ ...run, spent: run.spent + used }, { spent: step.spent + used });
  return step.spent + used < length ? moved : next(setActive(moved, { state: "done" }));
}

/** Yes to an irreversible step. */
export function confirm(run: Run): Run {
  return run.state === "confirm" ? { ...run, state: "running", confirmLeft: 0 } : run;
}

/** No, or no answer in time. The step is skipped and the rest goes on. */
export function deny(run: Run): Run {
  return run.state === "confirm" ? next(setActive(run, { state: "skipped" })) : run;
}

/** Guide mode: the person did the step. */
export function stepDone(run: Run): Run {
  return run.state === "guide" ? next(setActive(run, { state: "done" })) : run;
}

export function togglePause(run: Run): Run {
  if (run.state === "paused") return { ...run, state: run.resume ?? "running", resume: undefined };
  // A pause must also hold the confirmation countdown.
  return isOver(run) || run.state === "guide" ? run : { ...run, state: "paused", resume: run.state };
}

export function stop(run: Run): Run {
  if (isOver(run)) return run;
  return { ...setActive(run, { state: "skipped" }), state: "stopped", confirmLeft: 0 };
}

/** With the model set to this computer, no step may go to the cloud. */
export function keepLocal(plan: Plan): Plan {
  return { ...plan, steps: plan.steps.map((s) => (s.handler === "cloud" ? { ...s, handler: "local" } : s)) };
}

/** Share of steps that needed no model. */
export function withoutModel(runs: Run[]): number | null {
  const steps = runs.flatMap((r) => r.steps).filter((s) => s.state === "done");
  if (!steps.length) return null;
  return steps.filter((s) => s.handler === "skill" || s.handler === "quick").length / steps.length;
}
