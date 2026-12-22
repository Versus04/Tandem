import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Moved, Sorting, Undone } from "./bridge";
import { SAMPLES } from "./samples";

const bridge = vi.hoisted(() => ({
  inApp: true, makePlan: vi.fn(), showMain: vi.fn(), readDownloads: vi.fn(), moveDownloads: vi.fn(), undoDownloads: vi.fn(),
}));
vi.mock("./bridge", () => bridge);
vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });

const goal = "Organize my downloads folder";
const file = (name: string) => ({ name, renamed: null });
const list: Sorting = {
  id: 7, path: "C:\\Downloads", last: null,
  groups: [{ folder: "Documents", new: true, files: [file("a.pdf"), file("b.pdf")] }, { folder: "Images", new: false, files: [file("c.jpg")] }],
  left: [{ name: "x", reason: "Folder" }],
};
const settle = () => new Promise((r) => setTimeout(r));

let store: typeof import("./store");
let organize: typeof import("./organize");
beforeEach(async () => {
  vi.resetModules();
  bridge.inApp = true;
  bridge.showMain.mockReset();
  bridge.makePlan.mockReset().mockReturnValue(new Promise(() => {}));
  bridge.readDownloads.mockReset().mockResolvedValue(list);
  bridge.moveDownloads.mockReset().mockResolvedValue({ moved: 3, problems: [], undo: 99 } satisfies Moved);
  bridge.undoDownloads.mockReset().mockResolvedValue({ back: 3, problems: [], again: null } satisfies Undone);
  store = await import("./store");
  organize = await import("./organize");
  store.setSettings({ planner: { address: "https://api.example.com/v1", model: "big" } });
});
const now = () => store.getState().organize;

describe("starting", () => {
  it("still finds its sample, so the real thing keeps its button on Home", () => {
    expect(SAMPLES.some((s) => organize.isOrganize(s.goal))).toBe(true);
  });
  it("reads the real folder in the app and moves nothing", async () => {
    store.setTyped(goal);
    expect(store.startTask(` ${goal}. `)).toBe(true);
    expect(store.getState()).toMatchObject({ run: null, draft: null, organize: { step: "reading" } });
    expect(bridge.showMain).toHaveBeenCalled();
    await settle();
    expect(now()).toEqual({ step: "shown", list });
    expect(bridge.moveDownloads).not.toHaveBeenCalled();
  });
  it("stays a sample in a plain browser", () => {
    vi.useFakeTimers();
    bridge.inApp = false;
    expect(store.startTask(goal)).toBe(true);
    expect(store.getState()).toMatchObject({ organize: null, run: { goal } });
    expect(bridge.readDownloads).not.toHaveBeenCalled();
    vi.useRealTimers();
  });
  it("is refused while a task runs or a plan is awaited", () => {
    vi.useFakeTimers();
    store.startTask(SAMPLES[1]!.goal);
    expect(store.startTask(goal)).toBe(false);
    store.stop();
    vi.useRealTimers();
    store.startTask("Sort my bills");
    void store.sendDraft({ id: 1, host: "h", local: true, items: 0, instructions: "", message: "" }, null);
    expect(store.startTask(goal)).toBe(false);
    expect(store.getState()).toMatchObject({ organize: null, draft: { waiting: true } });
    expect(store.startTask(goal, "drive", true)).toBe(true);
    expect(store.getState()).toMatchObject({ organize: { step: "reading" }, draft: null });
  });
  it("gives way to another task, and a late list is ignored", async () => {
    store.startTask(goal);
    store.startTask("Sort my bills");
    await settle();
    expect(store.getState()).toMatchObject({ organize: null, draft: { goal: "Sort my bills" } });
  });
  it("shows why the folder can't be read", async () => {
    bridge.readDownloads.mockRejectedValue("No folder");
    store.startTask(goal);
    await settle();
    expect(now()).toEqual({ step: "unread", error: "No folder" });
  });
});

describe("moving and undo", () => {
  beforeEach(async () => { store.startTask(goal); await settle(); });

  it("sends only the number of the list, once", async () => {
    void store.organizing.move();
    void store.organizing.move();
    expect(now()).toEqual({ step: "moving", count: 3 });
    expect(bridge.moveDownloads.mock.calls).toEqual([[7]]);
    store.organizing.close();
    expect(store.startTask("Sort my bills")).toBe(false);
    expect(store.startTask(goal)).toBe(false);
    expect(now()).toMatchObject({ step: "moving" });
    await settle();
    expect(now()).toMatchObject({ step: "moved", result: { moved: 3 } });
  });
  it("undoes that run", async () => {
    await store.organizing.move();
    await store.organizing.undo();
    expect(bridge.undoDownloads.mock.calls).toEqual([[99]]);
    expect(organize.headline(now()!)).toBe("Put back 3 files");
    await store.organizing.undo();
    expect(bridge.undoDownloads).toHaveBeenCalledTimes(1);
    store.organizing.close();
    expect(now()).toBeNull();
  });
  it("can undo an earlier run from the list", async () => {
    bridge.readDownloads.mockResolvedValue({ ...list, groups: [], last: { id: 5, files: 2 } });
    await store.organizing.read();
    await store.organizing.move();
    expect(bridge.moveDownloads).not.toHaveBeenCalled();
    await store.organizing.undo();
    expect(bridge.undoDownloads).toHaveBeenCalledWith(5);
  });
  it("keeps the page and says why when a step is refused", async () => {
    bridge.moveDownloads.mockRejectedValue("Out of date");
    await store.organizing.move();
    expect(now()).toEqual({ step: "shown", list, error: "Out of date" });
    bridge.moveDownloads.mockResolvedValue({ moved: 1, problems: [], undo: 3 });
    await store.organizing.move();
    bridge.undoDownloads.mockRejectedValue("Nothing left");
    await store.organizing.undo();
    expect(now()).toMatchObject({ step: "moved", error: "Nothing left" });
  });
});

describe("words", () => {
  const problem = (name: string, failed: boolean) => ({ name, failed, reason: failed ? "Busy" : "Changed" });
  it.each([
    [3, 3, "Moved 3 files"], [1, 1, "Moved 1 file"], [2, 3, "Moved 2 of 3 files"], [0, 3, "No files were moved"],
  ])("never claims more than what moved: %i of %i", (moved, count, text) => {
    expect(organize.headline({ step: "moved", count, result: { moved, problems: [], undo: null } })).toBe(text);
  });
  it("counts what did not go back", () => {
    const problems = [problem("a", false), problem("b", true), problem("c", true)];
    expect(organize.headline({ step: "undone", result: { back: 1, problems, again: null } })).toBe("Put back 1 of 4 files");
    expect(organize.problemLine(problems)).toBe("1 file skipped, 2 files failed");
    expect(organize.problemLine(problems.slice(0, 1))).toBe("1 file skipped");
    expect(organize.byReason(problems)).toEqual([{ reason: "Busy", names: ["b", "c"] }, { reason: "Changed", names: ["a"] }]);
  });
  it("shows characters that would disguise a file name", () => {
    expect(organize.plainName("a\u202egpj.exe")).toBe("a\ufffdgpj.exe");
    expect(organize.plainName("名前 é.pdf")).toBe("名前 é.pdf");
  });
});
