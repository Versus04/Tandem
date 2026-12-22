import { useEffect, useState } from "react";
import type { Page } from "../App";
import { inApp, listModels, saveKey, service, type Service } from "../bridge";
import { fieldFor, isReady, needsKey, switchService, type Field } from "../planner";
import { getState, setSettings, useStore } from "../store";

const SERVICES: [string, string][] = [
  ["Ollama, on this computer", "http://localhost:11434/v1"],
  ["LM Studio, on this computer", "http://localhost:1234/v1"],
  ["Claude", "https://api.anthropic.com/v1"],
  ["OpenAI", "https://api.openai.com/v1"],
  ["Gemini", "https://generativelanguage.googleapis.com/v1beta/openai"],
  ["OpenRouter", "https://openrouter.ai/api/v1"],
];

/** A choice in the model list. Names are trimmed, so none can be a space. */
const BY_HAND = " ";

interface Message { text: string; bad?: boolean }

function Note({ field, message }: { field: Field; message?: Message }) {
  return message && <p id={`${field}-note`} className={message.bad ? "error-text" : "meta"} role="status">{message.text}</p>;
}

export function ModelSettings({ go }: { go: (page: Page) => void }) {
  const { settings } = useStore();
  const { address, model } = settings.planner;
  const known = SERVICES.some(([, a]) => a === address);
  const [other, setOther] = useState(address !== "" && !known);
  const [info, setInfo] = useState<Service | null>(null);
  const [typed, setTyped] = useState("");
  const [models, setModels] = useState<string[]>([]);
  const [byHand, setByHand] = useState(false);
  const [notes, setNotes] = useState<Partial<Record<Field, Message>>>({});
  const [busy, setBusy] = useState(false);
  const bad = (field: Field, e: unknown) => setNotes({ [field]: { text: String(e), bad: true } });

  useEffect(() => {
    let current = true;
    setInfo(null);
    setModels([]);
    setByHand(false);
    setNotes({});
    setTyped("");
    setBusy(false);
    if (!address || !inApp) return;
    service(address).then((s) => current && setInfo(s), (e) => current && bad("service", e));
    return () => { current = false; };
  }, [address]);

  const use = (next: string) => setSettings(switchService(settings, next));
  function setModel(name: string) {
    setNotes({});
    setSettings({ planner: { address, model: name.trim() } });
  }
  /** An answer can arrive after the person moved to another service. */
  const isCurrent = () => getState().settings.planner.address === address;

  async function check() {
    setBusy(true);
    setNotes({});
    try {
      const found = await listModels(address);
      if (!isCurrent()) return;
      setModels(found);
      setByHand(false);
    } catch (e) {
      if (!isCurrent()) return;
      bad(fieldFor(String(e)), e);
    }
    setBusy(false);
  }
  async function store(key: string) {
    try {
      await saveKey(address, key);
      const saved = await service(address);
      if (!isCurrent()) return;
      setTyped("");
      setInfo(saved);
      setNotes({ key: { text: key ? "Key saved." : "Key removed." } });
    } catch (e) {
      if (isCurrent()) bad("key", e);
    }
  }

  if (!inApp) return <div className="settings"><p className="blocked meta">Open the desktop app to connect a model.</p></div>;

  const locked = info !== null && needsKey(info);
  const failed = Object.values(notes).some((n) => n.bad);
  const modelNote: Message | undefined = notes.model
    ?? (locked ? { text: "Save a key above first. Then you can find models." }
      : models.length === 0 ? undefined
      : !model ? { text: `Found ${models.length} ${models.length === 1 ? "model" : "models"}. Pick one.` }
      : !models.includes(model) ? { text: `${info?.host} doesn't list this model. Check the name.` }
      : undefined);
  const nameInput = (id: string) => (
    <input id={id} className="grow" value={model} autoComplete="off" spellCheck={false} placeholder="Type a model name"
      aria-describedby="model-note" onChange={(e) => setModel(e.target.value)} />
  );

  return (
    <div className="settings model">
      <div className="field">
        <label htmlFor="service">Service</label>
        <select id="service" value={other ? "other" : address} aria-describedby={other ? "service-hint" : "service-hint service-note"}
          onChange={(e) => { setOther(e.target.value === "other"); use(e.target.value === "other" ? "" : e.target.value); }}>
          <option value="">Not set up</option>
          {SERVICES.map(([name, a]) => <option key={a} value={a}>{name}</option>)}
          <option value="other">Another OpenAI-compatible service</option>
        </select>
        <p id="service-hint" className="meta">{info?.local ? (/cloud$/i.test(model) ? "This model runs in Ollama's cloud, so what it sees leaves this computer." : "What the model sees stays on this computer.")
          : info ? `Your task and the window you pick go to ${info.host}. You see the exact text every time before it is sent.`
          : "A model works out the steps for tasks you type yourself."}</p>
        {!other && <Note field="service" message={notes.service} />}
      </div>
      {other && (
        <form className="field" onSubmit={(e) => { e.preventDefault(); use(new FormData(e.currentTarget).get("address") as string); }}>
          <label htmlFor="address">Address</label>
          <div className="row">
            <input id="address" name="address" className="grow" defaultValue={address} placeholder="https://api.example.com/v1"
              aria-describedby="service-note" aria-invalid={notes.service?.bad} />
            <button className="btn">Use address</button>
          </div>
          <Note field="service" message={notes.service} />
        </form>
      )}
      {info && (
        <>
          <form className="field" onSubmit={(e) => { e.preventDefault(); void store(typed); }}>
            <label htmlFor="key">Key{info.local && " (usually not needed)"}</label>
            <div className="row">
              <input id="key" type="password" className="grow" autoComplete="off" value={typed} onChange={(e) => setTyped(e.target.value)}
                aria-describedby="key-hint key-note" aria-invalid={notes.key?.bad}
                placeholder={info.has_key ? "A key is saved" : `Your key from ${info.host}`} />
              <button className="btn" disabled={!typed.trim()}>Save key</button>
              {info.has_key && <button type="button" className="btn" onClick={() => void store("")}>Remove key</button>}
            </div>
            <p id="key-hint" className="meta">Kept in Windows Credential Manager and sent only to {info.host}.</p>
            <Note field="key" message={notes.key} />
          </form>
          <div className="field">
            <label htmlFor="model">Model</label>
            <div className="row">
              {models.length === 0 ? nameInput("model") : (
                <select id="model" className="grow" value={byHand ? BY_HAND : model} aria-describedby="model-note"
                  onChange={(e) => { setByHand(e.target.value === BY_HAND); if (e.target.value !== BY_HAND) setModel(e.target.value); }}>
                  <option value="" disabled>Pick a model</option>
                  {!byHand && model && !models.includes(model) && <option value={model}>{model}</option>}
                  {models.map((m) => <option key={m} value={m}>{m}</option>)}
                  <option value={BY_HAND}>Type a name instead</option>
                </select>
              )}
              <button type="button" className="btn" aria-describedby="model-note" onClick={() => void check()} disabled={busy || locked}>
                {busy ? "Looking" : "Find models"}
              </button>
            </div>
            {models.length > 0 && byHand && <><label className="sr-only" htmlFor="model-name">Model name</label>{nameInput("model-name")}</>}
            <Note field="model" message={modelNote} />
          </div>
        </>
      )}
      {isReady(settings.planner, info) && !failed && (
        <div className="ready">
          {/* Typing a name would announce every letter. */}
          <div aria-live={byHand || models.length === 0 ? "off" : "polite"}><p><strong>Ready.</strong> {model} will plan your tasks.</p></div>
          <button type="button" className="btn primary" onClick={() => go("home")}>Back to Home</button>
        </div>
      )}
    </div>
  );
}
