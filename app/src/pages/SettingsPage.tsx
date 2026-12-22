import { useEffect, useState, type ReactNode } from "react";
import { inApp, barShortcut, showBar } from "../bridge";
import { ModePicker, MODES } from "../parts";
import { setSettings, useStore } from "../store";

function Setting({ name, hint, children }: { name: string; hint: ReactNode; children: ReactNode }) {
  return <div className="setting"><div><h3>{name}</h3><p>{hint}</p></div><div>{children}</div></div>;
}

export function SettingsPage() {
  const { settings } = useStore();
  const [shortcut, setShortcut] = useState<string | null>(null);
  useEffect(() => void barShortcut().then(setShortcut, console.error), []);
  return (
    <>
      <header><h1>Settings</h1></header>
      <div className="page">
        <h2>Working</h2>
        <div className="settings">
          <Setting name="Usual mode" hint={MODES[settings.mode].hint}>
            <ModePicker value={settings.mode} onChange={(mode) => setSettings({ mode })} />
          </Setting>
          <Setting name="Quick bar" hint={shortcut
            ? <>Press <kbd>{shortcut}</kbd> anywhere to ask for something.</>
            : "Other apps use the shortcuts Tandem tried. Open the bar here or from the tray."}>
            <button className="btn" onClick={showBar} disabled={!inApp}>Show quick bar</button>
          </Setting>
          <Setting name="Model for new tasks" hint={settings.model === "local"
            ? "Your screen stays on this computer."
            : "You'll see exactly what is sent before the first request. Skills still run on this computer."}>
            <select aria-label="Model for new tasks" value={settings.model}
              onChange={(e) => setSettings({ model: e.target.value as "local" | "cloud" })}>
              <option value="local">On this computer</option>
              <option value="cloud">Cloud, with my own key</option>
            </select>
          </Setting>
        </div>
        <h2>Safety</h2>
        <div className="settings">
          <Setting name="Ask before anything that can't be undone" hint="Send, delete, pay, submit, install and system settings. With no answer in 30 seconds, the step is skipped.">
            <span className="badge quiet">Always on</span>
          </Setting>
          <Setting name="Never type secrets" hint="You enter passwords, card numbers and one-time codes yourself.">
            <span className="badge quiet">Always on</span>
          </Setting>
          <Setting name="Apps you blocked" hint={settings.blocked.length ? "Tandem won't read or use these." : "None yet. Block an app on the Apps page."}>
            <ul className="phrases">
              {settings.blocked.map((b) => (
                <li key={b}>{b}<button aria-label={`Allow ${b}`} onClick={() => setSettings({ blocked: settings.blocked.filter((x) => x !== b) })}>×</button></li>
              ))}
            </ul>
          </Setting>
        </div>
      </div>
    </>
  );
}
