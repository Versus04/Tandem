import type { Plan, Run, StepPlan } from "./engine";

export interface Skill {
  id: string;
  name: string;
  triggers: string[];
  app: string;
  permissions: string[];
  steps: StepPlan[];
  /** Working time of the run it was saved from. */
  firstMs: number;
  /** Working time of each complete replay. */
  replays: number[];
}

const words = (text: string) =>
  text.toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, " ").split(/\s+/).filter(Boolean).join(" ");

/** A skill runs only on one of its own phrases. A near match goes to a model instead. */
export function matchSkill(goal: string, skills: Skill[]): Skill | undefined {
  const said = words(goal);
  if (!said) return undefined;
  return skills.find((s) => s.triggers.some((t) => words(t) === said));
}

const PERMISSION: Record<StepPlan["risk"], (app: string) => string> = {
  read: (app) => `Read ${app}`,
  navigate: (app) => `Open and move around in ${app}`,
  edit: (app) => `Make changes in ${app}`,
  irreversible: () => "Ask before anything that can't be undone",
};

/** Only a complete Drive or Background run proves the steps work. */
export function canSave(run: Run, skills: Skill[]): boolean {
  return (
    run.state === "done" &&
    !run.skillId &&
    (run.mode === "drive" || run.mode === "background") &&
    run.steps.every((s) => s.state === "done") &&
    !matchSkill(run.goal, skills)
  );
}

export function skillFrom(run: Run): Skill {
  return {
    id: `skill-${run.id}`,
    name: run.goal,
    triggers: [run.goal],
    app: run.app,
    permissions: [...new Set(run.steps.map((s) => PERMISSION[s.risk](run.app)))],
    steps: run.steps.map(({ state: _state, spent: _spent, ...step }) => step),
    firstMs: run.spent,
    replays: [],
  };
}

export function planFromSkill(skill: Skill): Plan {
  return {
    goal: skill.name,
    app: skill.app,
    skillId: skill.id,
    planningMs: 0,
    // Simulated: a replay skips the thinking, so only the action itself takes time.
    steps: skill.steps.map((s) => ({ ...s, handler: "skill", ms: Math.max(200, Math.round(s.ms / 7)) })),
  };
}

export const average = (values: number[]) => values.reduce((a, b) => a + b, 0) / values.length;
