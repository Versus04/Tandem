import { X } from "lucide-react";
import { useState } from "react";
import type { Page } from "../App";
import { Empty } from "../parts";
import { average, matchSkill, type Skill } from "../skills";
import * as store from "../store";
import { useStore } from "../store";
import { Compare } from "./Task";

export function Skills({ go }: { go: (page: Page) => void }) {
  const { skills, error } = useStore();
  const [picked, setPicked] = useState<string | null>(null);
  const skill = skills.find((s) => s.id === picked) ?? skills[0];
  return (
    <>
      <header><h1>Skills</h1></header>
      <div className="page wide">
        {!skill ? (
          <>
            <Empty title="Teach Tandem your first routine">
              Run a task once, then choose “Save as skill” when it finishes. From then on the same request replays in seconds, without a model.
            </Empty>
            <button className="btn primary" onClick={() => go("home")}>New task</button>
          </>
        ) : (
          <div className="skills">
            <ul className="list pick" aria-label="Your skills">
              {skills.map((s) => (
                <li key={s.id}>
                  <button aria-current={s.id === skill.id || undefined} onClick={() => setPicked(s.id)}>
                    <strong>{s.name}</strong>
                    <span className="meta">{s.app}, {s.replays.length === 1 ? "1 run" : `${s.replays.length} runs`}</span>
                  </button>
                </li>
              ))}
            </ul>
            <Detail key={skill.id} skill={skill} error={error} run={() => {
              if (store.startTask(skill.triggers[0]!)) go("task");
            }} />
          </div>
        )}
      </div>
    </>
  );
}

function Detail({ skill, run, error }: { skill: Skill; run: () => void; error: string | null }) {
  const { skills } = useStore();
  const [name, setName] = useState(skill.name);
  const [phrase, setPhrase] = useState("");
  const [taken, setTaken] = useState<string | null>(null);
  const [sure, setSure] = useState(false);
  const change = (c: Partial<Skill>) => store.changeSkill(skill.id, c);
  function addPhrase() {
    const text = phrase.trim();
    const owner = matchSkill(text, skills);
    if (owner && owner.id !== skill.id) return setTaken(`“${owner.name}” already runs on that phrase. Try a different one.`);
    setTaken(null);
    if (text && !skill.triggers.includes(text)) change({ triggers: [...skill.triggers, text] });
    setPhrase("");
  }
  function rename() {
    const text = name.trim();
    if (text) change({ name: text });
    setName(text || skill.name);
  }
  return (
    <article className="detail">
      <div className="row spread">
        <input className="title-input" aria-label="Skill name" value={name} onChange={(e) => setName(e.target.value)}
          onBlur={rename} onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }} />
        <button className="btn primary" onClick={run}>Run skill</button>
      </div>
      {error && <p className="error-text" role="status">{error}</p>}
      <Compare first={skill.firstMs} replay={skill.replays.length ? average(skill.replays) : null} />

      <h2>Runs when you say</h2>
      <ul className="phrases">
        {skill.triggers.map((t) => (
          <li key={t}>{t}
            {skill.triggers.length > 1 && (
              <button aria-label={`Remove “${t}”`} onClick={() => change({ triggers: skill.triggers.filter((x) => x !== t) })}><X size={14} aria-hidden="true" /></button>
            )}
          </li>
        ))}
        <li className="add">
          <form onSubmit={(e) => { e.preventDefault(); addPhrase(); }}>
            <input aria-label="Another phrase" placeholder="Add a phrase" value={phrase}
              aria-invalid={taken ? true : undefined} aria-describedby={taken ? "phrase-taken" : undefined}
              onChange={(e) => { setPhrase(e.target.value); setTaken(null); }} onBlur={addPhrase} />
          </form>
        </li>
      </ul>
      {taken && <p id="phrase-taken" className="error-text" role="alert">{taken}</p>}

      <div className="split even">
        <section>
          <h2>Steps</h2>
          <ol className="plain">
            {skill.steps.map((s, i) => <li key={i}><span>{s.title}{s.risk === "irreversible" && <span className="tag warn">Asks first</span>}</span></li>)}
          </ol>
        </section>
        <section>
          <h2>Allowed to</h2>
          <ul className="plain">{skill.permissions.map((p) => <li key={p}>{p}</li>)}</ul>
        </section>
      </div>

      <div className="row end">
        {sure ? (
          <>
            <span className="meta">Delete this skill? This can't be undone.</span>
            <button className="btn" onClick={() => setSure(false)}>Keep skill</button>
            <button className="btn danger" onClick={() => store.deleteSkill(skill.id)}>Delete skill</button>
          </>
        ) : <button className="btn" onClick={() => setSure(true)}>Delete skill</button>}
      </div>
    </article>
  );
}
