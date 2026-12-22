import { useEffect, useState } from "react";
import { inApp, listModels, saveKey, service, type Service } from "../bridge";
import { setSettings, useStore } from "../store";

const SERVICES: [string, string][] = [
  ["Ollama, on this computer", "http://localhost:11434/v1"],
  ["LM Studio, on this computer", "http://localhost:1234/v1"],
  ["Claude", "https://api.anthropic.com/v1"],
  ["OpenAI", "https://api.openai.com/v1"],
  ["Gemini", "https://generativelanguage.googleapis.com/v1beta/openai"],
  ["OpenRouter", "https://openrouter.ai/api/v1"],
];

export function ModelSettings() {
  const { settings } = useStore();
  const { address, model } = settings.planner;
  const known = SERVICES.some(([, a]) => a === address);
  const [other, setOther] = useState(address !== "" && !known);
  const [info, setInfo] = useState<Service | null>(null);
  const [typed, setTyped] = useState("");
  const [models, setModels] = useState<string[]>([]);
  const [note, setNote] = useState<{ text: string; bad?: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  const bad = (e: unknown) => setNote({ text: String(e), bad: true });

  useEffect(() => {
    let current = true;
    setInfo(null);
    setModels([]);
    setNote(null);
    setTyped("");
    if (!address || !inApp) return;
    service(address).then((s) => current && setInfo(s), (e) => current && bad(e));
    return () => { current = false; };
  }, [address]);

  const use = (next: string) => setSettings({ planner: { address: next, model: "" } });

  async function check() {
    setBusy(true);
    setNote(null);
    try {
      const found = await listModels(address);
      setModels(found);
      setNote({ text: `Found ${found.length} ${found.length === 1 ? "model" : "models"}. Pick one in the Model field.` });
    } catch (e) {
      bad(e);
    }
    setBusy(false);
  }
  async function store(key: string) {
    try {
      await saveKey(address, key);
      setTyped("");
      setInfo(await service(address));
      setNote({ text: key ? "Key saved." : "Key removed." });
    } catch (e) {
      bad(e);
    }
  }

  if (!inApp) return <p className="lead">Open the desktop app to connect a model.</p>;
  return (
    <div className="model">
      <div className="field">
        <label htmlFor="service">Service</label>
        <select id="service" value={other ? "other" : address}
          onChange={(e) => { setOther(e.target.value === "other"); use(e.target.value === "other" ? "" : e.target.value); }}>
          <option value="">Not set up</option>
          {SERVICES.map(([name, a]) => <option key={a} value={a}>{name}</option>)}
          <option value="other">Another OpenAI-compatible service</option>
        </select>
        <p className="meta">{info?.local ? (/cloud$/i.test(model) ? "This model runs in Ollama's cloud, so what it sees leaves this computer." : "What the model sees stays on this computer.")
          : info ? `Your task and the window you pick go to ${info.host}. You see the exact text every time before it is sent.`
          : "A model works out the steps for tasks you type yourself."}</p>
      </div>
      {other && (
        <form className="field" onSubmit={(e) => { e.preventDefault(); use(new FormData(e.currentTarget).get("address") as string); }}>
          <label htmlFor="address">Address</label>
          <div className="row">
            <input id="address" name="address" className="grow" defaultValue={address} placeholder="https://api.example.com/v1" />
            <button className="btn">Use address</button>
          </div>
        </form>
      )}
      {info && (
        <>
          <form className="field" onSubmit={(e) => { e.preventDefault(); void store(typed); }}>
            <label htmlFor="key">Key{info.local && " (usually not needed)"}</label>
            <div className="row">
              <input id="key" type="password" className="grow" autoComplete="off" value={typed} onChange={(e) => setTyped(e.target.value)}
                placeholder={info.has_key ? "A key is saved" : `Your key from ${info.host}`} />
              <button className="btn" disabled={!typed.trim()}>Save key</button>
              {info.has_key && <button type="button" className="btn" onClick={() => void store("")}>Remove key</button>}
            </div>
            <p className="meta">Kept in Windows Credential Manager and sent only to {info.host}.</p>
          </form>
          <div className="field">
            <label htmlFor="model">Model</label>
            <div className="row">
              <input id="model" list="models" className="grow" value={model} autoComplete="off" spellCheck={false}
                placeholder="Find models, or type a model name"
                onChange={(e) => setSettings({ planner: { address, model: e.target.value.trim() } })} />
              <datalist id="models">{models.map((m) => <option key={m} value={m} />)}</datalist>
              <button type="button" className="btn" onClick={() => void check()} disabled={busy}>{busy ? "Looking" : "Find models"}</button>
            </div>
          </div>
        </>
      )}
      {note && <p className={note.bad ? "error-text" : "meta"} role="status">{note.text}</p>}
    </div>
  );
}
