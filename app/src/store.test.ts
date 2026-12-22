import { beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenApp, PlanAnswer, Preview } from "./bridge";
import { SAMPLES } from "./samples";

const makePlan = vi.fn<(id: number) => Promise<PlanAnswer>>();
vi.mock("./bridge", () => ({ makePlan: (id: number) => makePlan(id) }));

const saved = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => saved.get(k) ?? null, setItem: (k: string, v: string) => saved.set(k, v) });

const app: OpenApp = { window: 7, title: "March invoices", process: "EXCEL.EXE", blocked: false };
const preview: Preview = { id: 3, host: "api.example.com", local: false, items: 12, instructions: "i", message: "m" };
const plan: PlanAnswer = {
  steps: [{ action: "click", title: "Click Save", why: "", target: "Save", text: null, seen: true, risk: "edit" }],
};
const sample = SAMPLES[0]!.goal;

let store: typeof import("./store");
/** Each call to makePlan waits here for its answer. */
let answers: { resolve: (a: PlanAnswer) => void; reject: (e: unknown) => void }[];
const settle = () => new Promise((r) => setTimeout(r));
const draft = () => store.getState().draft!;

beforeEach(async () => {
  vi.useRealTimers();
  saved.clear();
  answers = [];
  makePlan.mockReset().mockImplementation(() => new Promise((resolve, reject) => answers.push({ resolve, reject })));
  vi.resetModules();
  store = await import("./store");
  store.setSettings({ planner: { address: "https://api.example.com/v1", model: "big" } });
});

/** Types a task on Home, picks a window and sends it. */
function send(goal = "Sort my bills") {
  store.setTyped(goal);
  store.startTask(goal);
  store.setDraftApp(app);
  void store.sendDraft(preview, app);
}

describe("a sent request", () => {
  it("is kept exactly as sent, and nothing changes it while waiting", () => {
    send();
    store.setDraftGoal("Other");
    store.setDraftApp(null);
    void store.sendDraft({ ...preview, id: 4 }, null);
    store.setSettings({ planner: { address: "http://localhost/v1", model: "small" } });
    expect(draft()).toEqual({ goal: "Sort my bills", app, waiting: true, sent: { preview, app, model: "big" } });
    expect(makePlan.mock.calls).toEqual([[3]]);
  });
  it("becomes a plan that names the model and app it was sent with", async () => {
    send();
    store.setSettings({ planner: { address: "http://localhost/v1", model: "small" }, blocked: ["excel.exe"] });
    expect(draft().sent!.app).toEqual(app);
    answers[0]!.resolve(plan);
    await settle();
    expect(store.getState()).toMatchObject({ draft: null, run: { plannedBy: "big", app: "EXCEL.EXE", goal: "Sort my bills" } });
  });
  it("keeps the window choice when it fails", async () => {
    send();
    answers[0]!.reject("No answer");
    await settle();
    expect(draft()).toMatchObject({ waiting: false, app, error: "No answer" });
  });
});

describe("the window choice", () => {
  it("survives asking for the same task again", () => {
    store.startTask("Sort my bills");
    store.setDraftApp(app);
    store.startTask("Sort my bills ");
    expect(draft().app).toEqual(app);
    store.startTask("Another task");
    expect(draft().app).toBeNull();
  });
  it("is dropped when the person blocks that app", () => {
    store.startTask("Sort my bills");
    store.setDraftApp(app);
    store.setSettings({ blocked: ["excel.exe"] });
    expect(draft().app).toBeNull();
  });
});

describe("text on Home", () => {
  it("stays in memory and out of storage", () => {
    store.setTyped("Private words");
    store.setSettings({ mode: "dry" });
    expect(store.getState().typed).toBe("Private words");
    expect([...saved.values()].join()).not.toContain("Private words");
  });
  it("comes back after Cancel, with later edits", () => {
    store.setTyped("Sort my bills ");
    store.startTask("Sort my bills ");
    store.setDraftGoal("Sort my bills by date");
    store.cancelDraft();
    expect(store.getState()).toMatchObject({ draft: null, typed: "Sort my bills by date" });
  });
  it("takes the text of a cancelled quick bar task only when Home is empty", () => {
    store.startTask("From the bar");
    store.cancelDraft();
    expect(store.getState().typed).toBe("From the bar");
    store.setTyped("Mine");
    store.startTask("From the bar");
    store.setDraftGoal("From the bar, edited");
    store.cancelDraft();
    expect(store.getState().typed).toBe("Mine");
  });
  it("is cleared when its task starts, not when the task is refused", () => {
    vi.useFakeTimers();
    store.setSettings({ planner: { address: "", model: "" } });
    store.setTyped("Sort my bills");
    expect(store.startTask("Sort my bills")).toBe(false);
    expect(store.getState().typed).toBe("Sort my bills");
    store.setTyped(sample);
    expect(store.startTask(sample)).toBe(true);
    expect(store.getState().typed).toBe("");
  });
  it("is cleared when its plan arrives, unless it is a new task by then", async () => {
    send();
    expect(store.getState().typed).toBe("Sort my bills");
    answers[0]!.resolve(plan);
    await settle();
    expect(store.getState().typed).toBe("");
    send();
    store.setTyped("Next task");
    answers[1]!.resolve(plan);
    await settle();
    expect(store.getState().typed).toBe("Next task");
  });
});

describe("another task while a plan is made", () => {
  it.each(["Book a table", sample])("is refused with a reason: %s", async (goal) => {
    send();
    const before = draft();
    expect(store.startTask(goal)).toBe(false);
    expect(store.getState()).toMatchObject({ run: null, error: expect.stringContaining("still making a plan") });
    expect(draft()).toBe(before);
    answers[0]!.resolve(plan);
    await settle();
    expect(store.getState().error).toBeNull();
  });
  it("can replace it when the person says so, and the late answer is ignored", async () => {
    send();
    expect(store.startTask("Book a table", "drive", true)).toBe(true);
    expect(draft()).toEqual({ goal: "Book a table", app: null, waiting: false });
    answers[0]!.resolve(plan);
    await settle();
    expect(draft().goal).toBe("Book a table");
    expect(store.getState().history).toEqual([]);
  });
  it("leaves the waiting plan alone when the replacement can't start", () => {
    send();
    store.setSettings({ planner: { address: "", model: "" } });
    expect(store.startTask("Book a table", "drive", true)).toBe(false);
    expect(draft().waiting).toBe(true);
  });
});

describe("Stop waiting", () => {
  it.each([["a plan", plan], ["a question", { question: "Which?" }], ["an error", null]] as const)(
    "keeps the draft and ignores %s that comes late", async (_, late) => {
      send();
      store.stopWaiting();
      const stopped = draft();
      expect(stopped).toMatchObject({ goal: "Sort my bills", app, waiting: false, stopped: true, sent: { preview, app } });
      if (late) answers[0]!.resolve(late);
      else answers[0]!.reject("Too late");
      await settle();
      expect(draft()).toBe(stopped);
      expect(store.getState()).toMatchObject({ run: null, history: [] });
    });
  it("takes only the answer to the newer request after sending again", async () => {
    send();
    store.stopWaiting();
    void store.sendDraft({ ...preview, id: 4 }, null);
    expect(draft().stopped).toBeUndefined();
    answers[0]!.resolve({ question: "Old?" });
    await settle();
    expect(draft()).toMatchObject({ waiting: true, sent: { preview: { id: 4 } } });
    answers[1]!.resolve({ question: "New?" });
    await settle();
    expect(draft()).toMatchObject({ waiting: false, question: "New?" });
  });
});

describe("a question from the model", () => {
  it("joins the task with its answer, and sends nothing", async () => {
    send();
    answers[0]!.resolve({ question: "Which year?\nMy answer: all" });
    await settle();
    store.addAnswer();
    expect(draft().question).toBeDefined();
    store.setAnswer(" 2025 ");
    store.addAnswer();
    expect(draft()).toMatchObject({
      goal: "Sort my bills\n\nThe model asked: Which year? My answer: all\nMy answer: 2025", app, waiting: false,
    });
    expect(draft().question).toBeUndefined();
    expect(makePlan).toHaveBeenCalledTimes(1);
  });
});
