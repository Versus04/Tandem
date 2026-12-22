import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { start, type Run } from "./engine";
import { skillFrom } from "./skills";
import type * as Store from "./store";
import type * as Undo from "./undo";

vi.mock("./bridge", () => ({ makePlan: vi.fn() }));

const item = (id: string) => ({ id });
const ids = (list: { id: string }[]) => list.map((x) => x.id).join(" ");
const run = (id: number): Run => start({ goal: `Task ${id}`, app: "Notepad", planningMs: 0, steps: [] }, "drive", id);
/** Newest first, as the store keeps them. */
const runs = (from: number, to: number) => Array.from({ length: from - to + 1 }, (_, i) => run(from - i));

let store: typeof Store;
let undo: typeof Undo;
let saved: Record<string, string>;

async function open(history: Run[], skills = [1, 2, 3].map((id) => skillFrom(run(id)))) {
  saved = { tandem: JSON.stringify({ history, skills }) };
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => saved[key] ?? null,
    setItem: (key: string, value: string) => { saved[key] = value; },
  });
  vi.resetModules();
  undo = await import("./undo");
  store = await import("./store");
}

beforeEach(async () => {
  vi.useFakeTimers();
  await open(runs(3, 1));
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("putting items back", () => {
  const [a, b, c, n] = ["a", "b", "c", "n"].map(item) as [Item, Item, Item, Item];
  type Item = { id: string };
  it.each([
    ["first", [n, b, c], [a], "n a b c"],
    ["middle", [n, a, c], [b], "n a b c"],
    ["last", [n, a, b], [c], "n a b c"],
    ["all, after new items", [n], [a, b, c], "n a b c"],
    ["next to one that went later", [n, a], [b], "n a b"],
    ["one that is already there", [a, b, c], [b], "a b c"],
  ])("%s", (_, now, deleted, expected) => {
    expect(ids(undo.putBack(now, [a, b, c], deleted))).toBe(expected);
  });
});

describe("deleting a skill", () => {
  it("can be undone, in the same place and saved", () => {
    const before = store.getState().skills;
    store.deleteSkill("skill-2");
    expect(ids(store.getState().skills)).toBe("skill-1 skill-3");
    store.saveSkill(run(9));
    undo.getNotice()!.undo!();
    expect(ids(store.getState().skills)).toBe("skill-9 skill-1 skill-2 skill-3");
    expect(store.getState().skills.slice(1)).toEqual(before);
    expect(ids(JSON.parse(saved.tandem!).skills)).toBe("skill-9 skill-1 skill-2 skill-3");
    expect(undo.getNotice()).toMatchObject({ text: "“Task 2” is back." });
    expect(undo.getNotice()!.undo).toBeUndefined();
  });

  it("replaces an earlier offer and gives the new one its full time", () => {
    store.deleteSkill("skill-1");
    vi.advanceTimersByTime(undo.UNDO_MS - 1);
    store.deleteSkill("skill-2");
    vi.advanceTimersByTime(undo.UNDO_MS - 1);
    undo.getNotice()!.undo!();
    expect(ids(store.getState().skills)).toBe("skill-2 skill-3");
  });

  it("offers nothing for an unknown skill", () => {
    store.deleteSkill("nope");
    expect(undo.getNotice()).toBeNull();
  });
});

describe("clearing history", () => {
  /** Runs a task without steps, so it ends at once and joins the history. */
  function finishTask() {
    store.saveSkill({ ...run(500), goal: "New task" });
    expect(store.startTask("New task", "drive")).toBe(true);
    vi.advanceTimersByTime(500);
    expect(store.getState().history).toHaveLength(1);
  }

  it("keeps tasks that finished meanwhile", () => {
    store.clearHistory();
    expect(JSON.parse(saved.tandem!).history).toEqual([]);
    finishTask();
    const added = store.getState().history[0]!.id;
    undo.getNotice()!.undo!();
    expect(ids(store.getState().history)).toBe(`${added} 3 2 1`);
  });

  it("keeps the history limit by dropping the oldest", async () => {
    await open(runs(200, 1));
    store.clearHistory();
    finishTask();
    undo.getNotice()!.undo!();
    const { history } = store.getState();
    expect(history).toHaveLength(200);
    expect([history[1]!.id, history[199]!.id]).toEqual(["200", "2"]);
  });

  it("offers nothing when there is no history", async () => {
    await open([]);
    store.clearHistory();
    expect(undo.getNotice()).toBeNull();
  });
});

describe("the offer", () => {
  it("ends after its time", () => {
    store.clearHistory();
    vi.advanceTimersByTime(undo.UNDO_MS - 1);
    expect(undo.getNotice()).not.toBeNull();
    vi.advanceTimersByTime(1);
    expect(undo.getNotice()).toBeNull();
  });

  it("waits while hovered or focused, then uses the time that was left", () => {
    store.clearHistory();
    vi.advanceTimersByTime(4000);
    undo.hold("hover", true);
    undo.hold("focus", true);
    vi.advanceTimersByTime(60_000);
    undo.hold("hover", false);
    vi.advanceTimersByTime(60_000);
    expect(undo.getNotice()).not.toBeNull();
    undo.hold("focus", false);
    vi.advanceTimersByTime(5999);
    expect(undo.getNotice()).not.toBeNull();
    vi.advanceTimersByTime(1);
    expect(undo.getNotice()).toBeNull();
  });

  it("does not stay open after Undo was pressed with the keyboard", () => {
    store.clearHistory();
    undo.hold("focus", true);
    undo.getNotice()!.undo!();
    vi.advanceTimersByTime(undo.UNDO_MS);
    expect(undo.getNotice()).toBeNull();
  });
});
