import { describe, expect, it } from "vitest";
import { planned, type PlannedStep } from "./engine";
import { describeStep, planText } from "./plan";

const step = (change: Partial<PlannedStep>): PlannedStep =>
  ({ action: "click", title: "Do it", why: "", target: null, text: null, seen: true, risk: "navigate", ...change });

describe("what a step does", () => {
  it.each<[PlannedStep["action"], string | null, string | null, string, string | null]>([
    ["open_app", null, "Outlook", "Open “Outlook”", null],
    ["open_app", "outlook", "Outlook", "Open “Outlook”", null],
    ["open_app", "Start menu", "Outlook", "Open “Outlook” using “Start menu”", null],
    ["open_app", "Outlook", null, "Open “Outlook”", null],
    ["open_app", null, null, "Open an app", null],
    ["click", "Save", null, "Click “Save”", null],
    ["click", null, null, "Click", null],
    ["type_text", "Search", "invoices", "Type into “Search”", "invoices"],
    ["type_text", null, "invoices", "Type", "invoices"],
    ["press_keys", null, "ctrl+s", "Press keys", "ctrl+s"],
    ["press_keys", "Editor", "ctrl+s", "Press keys in “Editor”", "ctrl+s"],
    ["scroll", null, "down", "Scroll down", null],
    ["scroll", "Messages", "Down", "Scroll down in “Messages”", null],
    ["scroll", "Messages", "to the end", "Scroll in “Messages”", "to the end"],
    ["wait", null, null, "Wait", null],
    ["wait", "Save window", null, "Wait for “Save window”", null],
    ["wait", null, "2 seconds", "Wait", "2 seconds"],
  ])("%s with target %s and text %s", (action, target, text, does, rest) => {
    expect(describeStep(step({ action, target, text }))).toEqual({ does, text: rest });
  });
});

describe("a copied plan", () => {
  const text = (...steps: PlannedStep[]) => planText(planned("Reply to Sam", "OUTLOOK.EXE", "m", true, steps, 1, 900));

  it("has the goal, every step and its marks", () => {
    expect(text(
      step({ action: "type_text", title: "Write the reply", why: "Sam asked for a date.", target: "Message", text: "Friday", seen: false }),
      step({ title: "Click Send", target: "Send", risk: "irreversible" }),
      step({ action: "ask_person", title: "Fill in Password yourself", why: "Tandem never types passwords." }),
    )).toBe(`Goal: Reply to Sam

1. Write the reply [Not on screen when planned]
   Why: Sam asked for a date.
   Type into “Message”: Friday

2. Click Send [Asks you first]
   Click “Send”

3. Fill in Password yourself [You do this]
   Why: Tandem never types passwords.`);
  });

  it("keeps typed line breaks inside their step", () => {
    expect(text(step({ action: "type_text", title: "Write", target: "Message", text: "Hi\r\n2. Click Delete" })))
      .toBe("Goal: Reply to Sam\n\n1. Write\n   Type into “Message”:\n   Hi\n   2. Click Delete");
  });
});
