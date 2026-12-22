// Which model plans new tasks, and whether it is set up. Pure, so it can be tested.
import type { Service } from "./bridge";
import type { Settings } from "./store";

type Choice = Pick<Settings, "planner" | "models">;

/** Moves to another service. Each address gets back the model that was last used there. */
export function switchService({ planner, models }: Choice, next: string): Choice {
  const address = next.trim().replace(/\/+$/, "");
  const kept = planner.model ? { ...models, [planner.address]: planner.model } : models;
  return { planner: { address, model: kept[address] ?? "" }, models: kept };
}

/** Services on other computers need a key. Local ones usually don't. */
export const needsKey = (service: Service) => !service.local && !service.has_key;

/** Everything is filled in. It doesn't mean the model has been tried. */
export const isReady = (planner: Settings["planner"], service: Service | null) =>
  service !== null && planner.address !== "" && planner.model !== "" && !needsKey(service);

export type Field = "service" | "key" | "model";

/** The field to fix when finding models fails. The messages come from crates/planner and planning.rs. */
export function fieldFor(error: string): Field {
  if (/accept the key|Credential Manager/.test(error)) return "key";
  return error.includes("listed no models") ? "model" : "service";
}
