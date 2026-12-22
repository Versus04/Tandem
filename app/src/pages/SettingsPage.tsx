import { X } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import type { Page } from "../App";
import { inApp, barShortcut, showBar } from "../bridge";
import { appName } from "../names";
import { ModeSelect, MODES } from "../parts";
import { setSettings, useStore } from "../store";
import { ModelSettings } from "./ModelSettings";

function Setting({ name, hint, children }: { name: string; hint: ReactNode; children: ReactNode }) {
  return <div className="setting"><div><h3>{name}</h3><p>{hint}</p></div><div>{children}</div></div>;
}

export function SettingsPage({ go }: { go: (page: Page) => void }) {
  const { settings } = useStore();
  const [shortcut, setShortcut] = useState<string | null | undefined>();
  useEffect(() => void barShortcut().then(setShortcut, console.error), []);
  return (
    <>
      <header><h1>Settings</h1></header>
      <div className="page">
        <h2>Model</h2>
        <ModelSettings go={go} />
        <h2>Asking</h2>
        <div className="settings">
          <Setting name="When you start a task" hint={MODES[settings.mode].hint}>
            <ModeSelect value={settings.mode} onChange={(mode) => setSettings({ mode })} />
          </Setting>
          <Setting name="Quick bar" hint={!inApp ? "The quick bar needs the Tandem app."
            : shortcut === undefined ? "Checking which shortcut is free."
            : shortcut
            ? <>Press <kbd>{shortcut}</kbd> to ask from any app.</>
            : "Other apps use the shortcuts Tandem tried. Open the bar here or from the tray."}>
            <button className="btn" onClick={showBar} disabled={!inApp}>Show quick bar</button>
          </Setting>
        </div>
        <h2>Privacy and safety</h2>
        <div className="settings">
          <Setting name="Apps" hint={settings.blocked.length ? "Tandem won't read or use the ones you blocked." : "See what Tandem can read, and block apps."}>
            <button className="btn" onClick={() => go("apps")}>Choose apps</button>
          </Setting>
          {settings.blocked.length > 0 && (
            <ul className="phrases blocked" aria-label="Apps you blocked">
              {settings.blocked.map((b) => (
                <li key={b}><span title={b}>{appName(b)}</span><button aria-label={`Allow ${appName(b)}`} onClick={() => setSettings({ blocked: settings.blocked.filter((x) => x !== b) })}><X size={14} aria-hidden="true" /></button></li>
              ))}
            </ul>
          )}
          <Setting name="Asks before anything that can't be undone" hint="Like sending, deleting or paying. With no answer in 30 seconds, it skips the step.">
            <span className="meta">Always on</span>
          </Setting>
          <Setting name="Never types secrets" hint="You enter passwords, card numbers and one-time codes yourself.">
            <span className="meta">Always on</span>
          </Setting>
        </div>
      </div>
    </>
  );
}
