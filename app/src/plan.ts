import type { PlannedStep, Run } from "./engine";

export const planSteps = (run: Run): PlannedStep[] => run.steps.flatMap((s) => s.detail ?? []);
export const isGuess = (s: PlannedStep) => !s.seen && (s.action === "click" || s.action === "type_text");

export const ASKS = "Asks you first";
export const YOURS = "You do this";
export const GUESS = "Not on screen when planned";

/** What a step does in words, and the text that goes after a colon, if any. */
export function describeStep({ action, target, text }: PlannedStep): { does: string; text: string | null } {
  const on = (word: string) => (target ? ` ${word} “${target}”` : "");
  switch (action) {
    case "open_app": {
      const app = text ?? target;
      const via = text && target?.toLowerCase() !== text.toLowerCase() ? on("using") : "";
      return { does: app ? `Open “${app}”${via}` : "Open an app", text: null };
    }
    case "click": return { does: target ? `Click “${target}”` : "Click", text };
    case "type_text": return { does: `Type${on("into")}`, text };
    case "press_keys": return { does: `Press keys${on("in")}`, text };
    case "scroll": {
      const way = text?.trim().toLowerCase() ?? "";
      return ["up", "down", "left", "right"].includes(way)
        ? { does: `Scroll ${way}${on("in")}`, text: null }
        : { does: `Scroll${on("in")}`, text };
    }
    case "wait": return { does: `Wait${on("for")}`, text };
    case "ask_person": return { does: YOURS, text };
  }
}

/** The plan as plain text, for pasting somewhere else. */
export function planText(run: Run): string {
  const steps = planSteps(run).map((s, i) => {
    const marks = [s.risk === "irreversible" && ASKS, s.action === "ask_person" && YOURS, isGuess(s) && GUESS].filter(Boolean);
    const { does, text } = describeStep(s);
    const lines = [s.title + marks.map((m) => ` [${m}]`).join("")];
    if (s.why) lines.push(`Why: ${s.why}`);
    if (s.action !== "ask_person") lines.push(!text ? does : /[\r\n]/.test(text) ? `${does}:\n${text}` : `${does}: ${text}`);
    // Indent every line, so typed text with line breaks can't pass for another step.
    return `${i + 1}. ${lines.join("\n").split(/\r\n|\r|\n/).join("\n   ")}`;
  });
  return [`Goal: ${run.goal}`, ...steps].join("\n\n");
}
