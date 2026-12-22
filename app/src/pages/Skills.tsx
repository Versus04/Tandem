import { X, Zap } from "lucide-react";
import { useState } from "react";
import type { Page } from "../App";
import { Empty, FasterRail, seconds } from "../parts";
import { average, matchSkill, type Skill } from "../skills";
import * as store from "../store";
import { useStore } from "../store";

export function Skills({ go }: { go: (page: Page) => void }) {
  const { skills, error } = useStore();
  const [picked, setPicked] = useState<string | null>(null);
  const skill = skills.find((s) => s.id === picked) ?? skills[0];
  const title = <header><h1>Routines</h1></header>;
  if (!skill)
    return (
      <>
        {title}
        <div className="page">
          <Empty icon={<Zap aria-hidden="true" />} title="No routines yet"
            action={<button className="btn primary" onClick={() => go("home")}>Start a task</button>}>
            Do a task once, save it, then run it in one click.
          </Empty>
        </div>
      </>
    );
  return (
    <div className="panes">
      <div>
        {title}
        <ul className="pick" aria-label="Your routines">
          {skills.map((s) => (
            <li key={s.id}>
              <button aria-current={s.id === skill.id || undefined} onClick={() => setPicked(s.id)}>
                <strong>{s.name}</strong>
                <span className="meta">{s.app}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <Detail key={skill.id} skill={skill} error={error} run={() => {
        if (store.startTask(skill.triggers[0]!)) go("task");
      }} />
    </div>
  );
}

const runs = (s: Skill) => (s.replays.length === 1 ? "1 run" : `${s.replays.length} runs`);

function Detail({ skill, run, error }: { skill: Skill; run: () => void; error: string | null }) {
  const { skills } = useStore();
  const [name, setName] = useState(skill.name);
  const [phrase, setPhrase] = useState("");
  const [taken, setTaken] = useState<string | null>(null);
  const change = (c: Partial<Skill>) => store.changeSkill(skill.id, c);
  const now = skill.replays.length ? average(skill.replays) : null;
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
    <article>
      <header>
        <input className="title-input" aria-label="Routine name" value={name} onChange={(e) => setName(e.target.value)}
          onBlur={rename} onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }} />
        <button className="btn primary" onClick={run}>Run</button>
      </header>
      <div className="detail">
        {error && <p className="error-text" role="status">{error}</p>}
        <section>
          <p className="now">{now ? `Takes ${seconds(now)}` : `The first time took ${seconds(skill.firstMs)}`}</p>
          <FasterRail first={skill.firstMs} now={now} look="big shrink" />
          <p className="ends meta num">{now ? <><span>On average, {runs(skill)}</span><span>First time {seconds(skill.firstMs)}</span></>
            : <span>Run it once to see how much faster it gets.</span>}</p>
        </section>

        <section>
          <h2>Runs when you type</h2>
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
        </section>

        <details className="how">
          <summary>Steps and permissions</summary>
          <div className="split">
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
        </details>

        <div><button className="btn" onClick={() => store.deleteSkill(skill.id)}>Delete routine</button></div>
      </div>
    </article>
  );
}
