import { useSyncExternalStore } from "react";
import * as engine from "./engine";
import type { Mode, Run } from "./engine";
import { findSample } from "./samples";
import { matchSkill, planFromSkill, skillFrom, type Skill } from "./skills";

export interface Settings {
  mode: Mode;
  model: "local" | "cloud";
  /** Process names the person has blocked, on top of the built-in list. */
  blocked: string[];
}

export interface State {
  run: Run | null;
  history: Run[];
  skills: Skill[];
  settings: Settings;
  error: string | null;
}

const KEY = "tandem";
const HISTORY_LIMIT = 200;
const empty: State = {
  run: null,
  history: [],
  skills: [],
  settings: { mode: "drive", model: "local", blocked: [] },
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

/** Returns false, with an error for the person, when the task cannot start. */
export function startTask(goal: string, mode: Mode = state.settings.mode): boolean {
  if (state.run && !engine.isOver(state.run)) {
    set({ error: "A task is already running. Stop it before you start another." });
    return false;
  }
  const skill = matchSkill(goal, state.skills);
  const plan = skill ? planFromSkill(skill) : findSample(goal);
  if (!plan) {
    set({ error: "This preview can only play its sample tasks. Pick one of the suggestions." });
    return false;
  }
  set({ run: engine.start(plan, mode, Date.now()), error: null });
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
export const deleteSkill = (id: string) => set({ skills: state.skills.filter((s) => s.id !== id) });
export const clearHistory = () => set({ history: [] });
