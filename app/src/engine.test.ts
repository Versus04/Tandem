import { describe, expect, it } from "vitest";
import * as e from "./engine";
import { SAMPLES } from "./samples";
import { canSave, matchSkill, planFromSkill, skillFrom } from "./skills";

const plan: e.Plan = {
  goal: "Tidy up",
  app: "File Explorer",
  planningMs: 100,
  steps: [
    { title: "look", log: "", handler: "quick", ms: 100, risk: "read" },
    { title: "delete", log: "", handler: "local", ms: 100, risk: "irreversible", consequence: "x" },
    { title: "check", log: "", handler: "local", ms: 100, risk: "read" },
  ],
};
/** Runs until it finishes or waits for the person. */
function settle(run: e.Run): e.Run {
  for (let i = 0; i < 200 && !e.isOver(run) && !e.isWaiting(run); i++) run = e.advance(run, 50);
  return run;
}
const states = (run: e.Run) => run.steps.map((s) => s.state);
const complete = (p: e.Plan, mode: e.Mode = "drive") => settle(e.confirm(settle(e.start(p, mode, 1))));

describe("irreversible steps", () => {
  it.each(["drive", "background"] as const)("wait for a yes in %s mode", (mode) => {
    const run = settle(e.start(plan, mode, 1));
    expect(run.state).toBe("confirm");
    expect(states(run)).toEqual(["done", "active", "next"]);
    expect(states(settle(e.confirm(run)))).toEqual(["done", "done", "done"]);
  });
  it("are skipped on no, and on no answer", () => {
    const run = settle(e.start(plan, "drive", 1));
    expect(states(settle(e.deny(run)))).toEqual(["done", "skipped", "done"]);
    expect(states(settle(e.advance(run, e.CONFIRM_MS)))).toEqual(["done", "skipped", "done"]);
  });
  it("still wait when a skill replays them", () => {
    const replay = settle(e.start(planFromSkill(skillFrom(complete(plan))), "drive", 2));
    expect(replay.state).toBe("confirm");
  });
  it("hold the countdown while paused", () => {
    const paused = e.togglePause(settle(e.start(plan, "drive", 1)));
    expect(e.advance(paused, 1e9)).toEqual(paused);
    expect(e.confirm(paused)).toEqual(paused);
    expect(e.togglePause(paused).state).toBe("confirm");
  });
});

describe("modes", () => {
  it("dry run finishes without asking", () => {
    expect(settle(e.start(plan, "dry", 1)).state).toBe("done");
  });
  it("guide waits for the person at every step", () => {
    let run = settle(e.start(plan, "guide", 1));
    for (let i = 0; i < 3; i++) {
      expect(run.state).toBe("guide");
      run = e.stepDone(run);
    }
    expect(run.state).toBe("done");
  });
});

it("stop ends the run at once and for good", () => {
  const run = e.stop(e.advance(e.start(plan, "drive", 1), 150));
  expect(run.state).toBe("stopped");
  expect(e.advance(run, 1e6)).toEqual(run);
  expect(e.confirm(run)).toEqual(run);
});

describe("skills", () => {
  const skill = skillFrom(complete(plan));
  it("replay faster and without a model", () => {
    const replay = complete(planFromSkill(skill));
    expect(replay.state).toBe("done");
    expect(e.withoutModel([replay])).toBe(1);
    for (const sample of SAMPLES) {
      const first = complete(sample);
      expect(complete(planFromSkill(skillFrom(first))).spent).toBeLessThan(first.spent / 5);
    }
  });
  it("match their phrase only", () => {
    expect(matchSkill("  tidy UP! ", [skill])).toBe(skill);
    expect(matchSkill("tidy up and delete everything", [skill])).toBeUndefined();
    expect(matchSkill("", [skill])).toBeUndefined();
  });
  it("are offered only after a complete real run", () => {
    expect(canSave(complete(plan), [])).toBe(true);
    expect(canSave(complete(plan), [skill])).toBe(false);
    expect(canSave(settle(e.start(plan, "dry", 1)), [])).toBe(false);
    expect(canSave(settle(e.deny(settle(e.start(plan, "drive", 1)))), [])).toBe(false);
  });
});

it("every irreversible sample step says what will happen", () => {
  for (const s of SAMPLES.flatMap((p) => p.steps)) {
    if (s.risk === "irreversible") expect(s.consequence).toBeTruthy();
  }
});

describe("a question on hold", () => {
  const held = () => e.togglePause(settle(e.start(plan, "drive", 1)));

  it("keeps asking while paused, and never times out", () => {
    const run = e.advance(held(), e.CONFIRM_MS * 2);
    expect(run.state).toBe("paused");
    expect(e.isAsking(run)).toBe(true);
    expect(states(run)).toEqual(["done", "active", "next"]);
  });
  it("can be answered only after resuming", () => {
    expect(e.deny(held())).toEqual(held());
    expect(states(settle(e.confirm(e.togglePause(held()))))).toEqual(["done", "done", "done"]);
  });
  it("does not treat a pause during normal work as a question", () => {
    const run = e.togglePause(e.start(plan, "drive", 1));
    expect(e.isAsking(run)).toBe(false);
    expect(e.confirm(run)).toBe(run);
  });
});

it("says which step a stopped run was on, not an earlier skipped one", () => {
  const checking = e.deny(settle(e.start(plan, "drive", 1)));
  expect(e.stoppedAt(e.stop(checking))?.title).toBe("check");
  expect(e.stoppedAt(e.stop(e.start(plan, "drive", 1)))).toBeUndefined();
});

it("sends no step to the cloud when the model is on this computer", () => {
  const mixed = SAMPLES.find((s) => s.steps.some((x) => x.handler === "cloud"))!;
  expect(e.keepLocal(mixed).steps.map((s) => s.handler)).not.toContain("cloud");
});

describe("a plan from a model", () => {
  const run = e.planned("Tidy up", "explorer.exe", "m", false, [
    { action: "click", title: "Click Delete", why: "", target: "Delete", text: null, seen: true, risk: "irreversible" },
  ], 1, 900);

  it("is a finished dry run in which no step happened", () => {
    expect([run.mode, e.isOver(run), run.steps[0]!.state]).toEqual(["dry", true, "next"]);
    expect(e.advance(run, 5000)).toBe(run);
    expect(e.withoutModel([run])).toBeNull();
  });
  it("can't become a skill", () => expect(canSave(run, [])).toBe(false));
});
