import { useSyncExternalStore } from "react";
import * as engine from "./engine";
import type { Mode, Run } from "./engine";
import { makePlan, type Preview } from "./bridge";
import { findSample } from "./samples";
import { matchSkill, planFromSkill, skillFrom, type Skill } from "./skills";
import { offerUndo, putBack } from "./undo";

export interface Settings {
  mode: Mode;
  /** The service and model that plan new tasks. Empty until the person picks them. */
  planner: { address: string; model: string };
  /** Process names the person has blocked, on top of the built-in list. */
  blocked: string[];
}

/** A task the person is about to send to a model. */
export interface Draft {
  goal: string;
  waiting: boolean;
  question?: string;
  error?: string;
}

export interface State {
  run: Run | null;
  draft: Draft | null;
  history: Run[];
  skills: Skill[];
  settings: Settings;
  error: string | null;
}

const KEY = "tandem";
const HISTORY_LIMIT = 200;
const empty: State = {
  run: null,
  draft: null,
  history: [],
  skills: [],
  settings: { mode: "drive", planner: { address: "", model: "" }, blocked: [] },
  error: null,
};

function load(): State {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return { ...empty, ...saved, settings: { ...empty.settings, ...saved.settings } };
  } catch {
    return empty;
  }
}

let state = load();
const listeners = new Set<() => void>();

function set(change: Partial<State>) {
  state = { ...state, ...change };
  if (change.history || change.skills || change.settings) {
    const { history, skills, settings } = state;
    localStorage.setItem(KEY, JSON.stringify({ history, skills, settings }));
  }
  listeners.forEach((l) => l());
}

export const getState = () => state;
export const subscribe = (l: () => void) => (listeners.add(l), () => void listeners.delete(l));
export const useStore = () => useSyncExternalStore(subscribe, getState);

let timer: ReturnType<typeof setInterval> | undefined;

function update(change: (run: Run) => Run) {
  if (!state.run || engine.isOver(state.run)) return;
  const run = change(state.run);
  if (run === state.run) return;
  if (!engine.isOver(run)) return set({ run });

  clearInterval(timer);
  const finished = run.state === "done" && run.steps.every((s) => s.state === "done");
  const counts = finished && (run.mode === "drive" || run.mode === "background");
  set({
    run,
    history: [run, ...state.history].slice(0, HISTORY_LIMIT),
    skills: counts
      ? state.skills.map((s) => (s.id === run.skillId ? { ...s, replays: [...s.replays, run.spent] } : s))
      : state.skills,
  });
}

/** The planner accepts plain http only on this computer (crates/planner/src/client.rs). */
const isCloud = (address: string) => address.startsWith("https://");

/** Returns false, with an error for the person, when the task cannot start. */
export function startTask(goal: string, mode: Mode = state.settings.mode): boolean {
  if (state.run && !engine.isOver(state.run)) {
    set({ error: "A task is already running. Stop it before you start another." });
    return false;
  }
  const skill = matchSkill(goal, state.skills);
  const plan = skill ? planFromSkill(skill) : findSample(goal);
  if (!plan) {
    if (!state.settings.planner.model) {
      set({ error: "Tandem needs a model to plan this. Set one up in Settings." });
      return false;
    }
    if (!state.draft?.waiting) set({ draft: { goal: goal.trim(), waiting: false }, error: null });
    return true;
  }
  const allowed = isCloud(state.settings.planner.address) ? plan : engine.keepLocal(plan);
  set({ run: engine.start(allowed, mode, Date.now()), draft: null, error: null });
  clearInterval(timer);
  let last = performance.now();
  timer = setInterval(() => {
    const now = performance.now();
    const passed = now - last;
    last = now;
    update((run) => engine.advance(run, passed));
  }, 100);
  return true;
}

/** A skill may have been renamed since, so ask with one of its own phrases. */
export function runAgain(run: Run, mode: Mode = run.mode): boolean {
  const skill = state.skills.find((s) => s.id === run.skillId);
  return startTask(skill?.triggers[0] ?? run.goal, mode);
}

export const setDraftGoal = (goal: string) => state.draft && set({ draft: { ...state.draft, goal } });
export const dropDraft = () => set({ draft: null });

/** Sends the request the person has just seen, and keeps the answer as a dry run. */
export async function sendDraft(preview: Preview, app: string) {
  if (!state.draft || state.draft.waiting) return;
  const { model } = state.settings.planner;
  const draft: Draft = { goal: state.draft.goal, waiting: true };
  set({ draft });
  const startedAt = Date.now();
  // A draft that was dropped or replaced while waiting no longer wants this answer.
  const finish = (change: Partial<State>) => state.draft === draft && set(change);
  try {
    const answer = await makePlan(preview.id);
    if ("question" in answer) {
      finish({ draft: { ...draft, waiting: false, question: answer.question } });
      return;
    }
    const run = engine.planned(draft.goal, app, model, preview.local, answer.steps, startedAt, Date.now() - startedAt);
    finish({ draft: null, run, history: [run, ...state.history].slice(0, HISTORY_LIMIT) });
  } catch (e) {
    finish({ draft: { ...draft, waiting: false, error: String(e) } });
  }
}

export const clearError = () => state.error && set({ error: null });
export const pause = () => update(engine.togglePause);
export const stop = () => update(engine.stop);
export const confirm = () => update(engine.confirm);
export const deny = () => update(engine.deny);
export const stepDone = () => update(engine.stepDone);

export const setSettings = (change: Partial<Settings>) => set({ settings: { ...state.settings, ...change } });
export const saveSkill = (run: Run) => set({ skills: [skillFrom(run), ...state.skills] });
export const changeSkill = (id: string, change: Partial<Skill>) =>
  set({ skills: state.skills.map((s) => (s.id === id ? { ...s, ...change } : s)) });

export function deleteSkill(id: string) {
  const before = state.skills;
  const skill = before.find((s) => s.id === id);
  if (!skill) return;
  set({ skills: before.filter((s) => s !== skill) });
  offerUndo(`Deleted “${skill.name}”.`, `“${skill.name}” is back.`, () =>
    set({ skills: putBack(state.skills, before, [skill]) }));
}

export function clearHistory() {
  const before = state.history;
  if (!before.length) return;
  set({ history: [] });
  offerUndo("Task history cleared.", "Task history is back.", () =>
    set({ history: putBack(state.history, before, before).slice(0, HISTORY_LIMIT) }));
}
