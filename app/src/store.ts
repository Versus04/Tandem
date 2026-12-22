import { useSyncExternalStore } from "react";
import * as engine from "./engine";
import type { Mode, Run } from "./engine";
import { inApp, makePlan, showMain, type OpenApp, type Preview } from "./bridge";
import { isOrganize, organizer, type Organize } from "./organize";
import { findSample } from "./samples";
import { matchSkill, planFromSkill, skillFrom, type Skill } from "./skills";
import { offerUndo, putBack } from "./undo";

export interface Settings {
  mode: Mode;
  /** The service and model that plan new tasks. Empty until the person picks them. */
  planner: { address: string; model: string };
  /** The last model used at each service address. Never keys. */
  models: Record<string, string>;
  /** Process names the person has blocked, on top of the built-in list. */
  blocked: string[];
}

/** A task the person is about to send to a model. */
export interface Draft {
  goal: string;
  /** The window the model may see. */
  app: OpenApp | null;
  waiting: boolean;
  /** The last request that went out. It never changes, so the page can show what was really sent. */
  sent?: Sent;
  /** The person stopped waiting for the answer to `sent`. */
  stopped?: boolean;
  question?: string;
  answer?: string;
  error?: string;
}

export interface Sent { preview: Preview; app: OpenApp | null; model: string }

export interface State {
  run: Run | null;
  draft: Draft | null;
  /** Sorting the Downloads folder. This one is real, not a sample. */
  organize: Organize | null;
  /** The text on Home. Kept in memory only. */
  typed: string;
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
  organize: null,
  typed: "",
  history: [],
  skills: [],
  settings: { mode: "drive", planner: { address: "", model: "" }, models: {}, blocked: [] },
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

export const organizing = organizer(() => state.organize, (organize) => set({ organize }));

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

/** Home may hold the text of this task or of another one. Only the first follows the task. */
const isTyped = (goal: string) => state.typed.trim() === goal.trim();

/** Returns false, with an error for the person, when the task cannot start.
 * `instead` gives up on a plan that is still being made. */
export function startTask(goal: string, mode: Mode = state.settings.mode, instead = false): boolean {
  if (state.run && !engine.isOver(state.run)) {
    set({ error: "A task is already running. Stop it before you start another." });
    return false;
  }
  if (state.draft?.waiting && !instead) {
    set({ error: "Tandem is still making a plan. Open it, or stop waiting, before you start another task." });
    return false;
  }
  if (state.organize?.step === "moving" || state.organize?.step === "undoing") {
    set({ error: "Tandem is still moving files. Wait a moment before you start another task." });
    return false;
  }
  if (isOrganize(goal) && inApp) {
    set({ draft: null, typed: isTyped(goal) ? "" : state.typed, error: null });
    // The quick bar can't show the list.
    showMain();
    void organizing.read();
    return true;
  }
  const skill = matchSkill(goal, state.skills);
  const plan = skill ? planFromSkill(skill) : findSample(goal);
  if (!plan) {
    if (!state.settings.planner.model) {
      set({ error: "Tandem needs a model to plan this. Set one up in Settings." });
      return false;
    }
    const open = state.draft;
    const same = open && !open.waiting && open.goal.trim() === goal.trim();
    set({ draft: same ? open : { goal: goal.trim(), app: null, waiting: false }, organize: null, error: null });
    return true;
  }
  const allowed = isCloud(state.settings.planner.address) ? plan : engine.keepLocal(plan);
  set({ run: engine.start(allowed, mode, Date.now()), draft: null, organize: null, typed: isTyped(goal) ? "" : state.typed, error: null });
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

/** A request that went out stays as it was, so nothing changes while waiting. */
function changeDraft(change: Partial<Draft>) {
  if (state.draft && !state.draft.waiting) set({ draft: { ...state.draft, ...change } });
}

export const setTyped = (typed: string) => set({ typed, error: null });
export function setDraftGoal(goal: string) {
  if (!state.draft || state.draft.waiting) return;
  const typed = isTyped(state.draft.goal) ? goal : state.typed;
  changeDraft({ goal });
  set({ typed });
}
export const setDraftApp = (app: OpenApp | null) => changeDraft({ app });
export const setAnswer = (answer: string) => changeDraft({ answer });

/** Adds the person's answer to the task. Sends nothing. The model's question stays out:
 * screen text can shape it, and the planner takes orders from the task. */
export function addAnswer() {
  const { goal, question, answer } = state.draft ?? {};
  if (!goal || !question || !answer?.trim()) return;
  setDraftGoal(`${goal.trim()}\n\nMore detail: ${answer.trim()}`);
  changeDraft({ question: undefined, answer: undefined });
}

/** Drops the draft. Its text goes back to Home, unless Home holds another task. */
export function cancelDraft() {
  if (state.draft) set({ draft: null, typed: state.typed.trim() ? state.typed : state.draft.goal });
}

/** The request is already out, so this only ignores its answer. */
export function stopWaiting() {
  if (state.draft?.waiting) set({ draft: { ...state.draft, waiting: false, stopped: true }, error: null });
}

/** Sends the request the person has just seen, and keeps the answer as a dry run. */
export async function sendDraft(preview: Preview, app: OpenApp | null) {
  if (!state.draft || state.draft.waiting) return;
  const { goal } = state.draft;
  const { model } = state.settings.planner;
  const sent: Sent = { preview, app, model };
  set({ draft: { goal, app, waiting: true, sent } });
  const startedAt = Date.now();
  // Someone who stopped waiting, or moved on to another task, no longer wants this answer.
  const wanted = () => state.draft?.waiting && state.draft.sent === sent;
  const back = (change: Partial<Draft>) =>
    wanted() && set({ draft: { ...state.draft!, waiting: false, ...change }, error: null });
  try {
    const answer = await makePlan(preview.id);
    if ("question" in answer) {
      back({ question: answer.question });
      return;
    }
    if (!wanted()) return;
    const run = engine.planned(
      goal, app?.process ?? "No window", model, preview.local, answer.steps, startedAt, Date.now() - startedAt,
    );
    set({
      draft: null, run, error: null, typed: isTyped(goal) ? "" : state.typed,
      history: [run, ...state.history].slice(0, HISTORY_LIMIT),
    });
  } catch (e) {
    back({ error: String(e) });
  }
}

export const clearError = () => state.error && set({ error: null });
export const pause = () => update(engine.togglePause);
export const stop = () => update(engine.stop);
export const confirm = () => update(engine.confirm);
export const deny = () => update(engine.deny);
export const stepDone = () => update(engine.stepDone);

export function setSettings(change: Partial<Settings>) {
  const settings = { ...state.settings, ...change };
  const { draft } = state;
  // A window chosen earlier must not be read once its app is blocked.
  const blocked = draft?.app && settings.blocked.includes(draft.app.process.toLowerCase());
  set({ settings, draft: blocked ? { ...draft, app: null } : draft });
}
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
