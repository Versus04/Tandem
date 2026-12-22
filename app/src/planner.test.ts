import { afterEach, describe, expect, it, vi } from "vitest";
import { fieldFor, isReady, needsKey, switchService } from "./planner";

const OLLAMA = "http://localhost:11434/v1";
const CLOUD = "https://api.example.com/v1";
const service = (local: boolean, has_key: boolean) => ({ host: "x", local, has_key });

describe("switching service", () => {
  it("gives each address its last model back", () => {
    const first = { planner: { address: OLLAMA, model: "qwen" }, models: {} };
    const second = switchService(first, CLOUD);
    expect(second.planner).toEqual({ address: CLOUD, model: "" });
    const back = switchService({ ...second, planner: { address: CLOUD, model: "big" } }, OLLAMA);
    expect(back.planner).toEqual({ address: OLLAMA, model: "qwen" });
    expect(switchService(back, ` ${CLOUD}/ `).planner).toEqual({ address: CLOUD, model: "big" });
  });
  it("remembers nothing for an address without a model", () => {
    expect(switchService({ planner: { address: "typo", model: "" }, models: {} }, OLLAMA).models).toEqual({});
  });
});

describe("ready", () => {
  const planner = { address: CLOUD, model: "m" };
  it("needs a service, a model, and a key unless it is local", () => {
    expect(isReady(planner, service(false, true))).toBe(true);
    expect(isReady(planner, service(true, false))).toBe(true);
    expect(isReady(planner, service(false, false))).toBe(false);
    expect(isReady({ ...planner, model: "" }, service(true, false))).toBe(false);
    expect(isReady(planner, null)).toBe(false);
  });
  it("asks for a key only for other computers", () => {
    expect([service(false, false), service(false, true), service(true, false)].map(needsKey)).toEqual([true, false, false]);
  });
});

it("puts each error by the field to fix", () => {
  expect(fieldFor("api.example.com didn't accept the key.")).toBe("key");
  expect(fieldFor("Windows Credential Manager didn't answer: locked")).toBe("key");
  expect(fieldFor("localhost answered, but listed no models.")).toBe("model");
  expect(fieldFor("No model server is running at this address. Start it, then try again.")).toBe("service");
});

describe("saved settings", () => {
  afterEach(() => vi.unstubAllGlobals());
  it("load without remembered models", async () => {
    const planner = { address: OLLAMA, model: "qwen" };
    const old = JSON.stringify({ settings: { mode: "teach", planner, blocked: [] } });
    vi.stubGlobal("localStorage", { getItem: () => old, setItem: () => {} });
    const { getState } = await import("./store");
    expect(getState().settings).toMatchObject({ mode: "teach", planner, models: {} });
  });
});
