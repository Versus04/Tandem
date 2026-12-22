import { useEffect, useRef, type ReactNode } from "react";
import type { Problem, Sorting } from "../bridge";
import { byReason, countFiles, files, headline, plainName, problemLine, undoable, type Organize as Now } from "../organize";
import { organizing } from "../store";
import "./organize.css";

/** Shows which file goes where. Nothing moves before the button that says so. */
export function Organize({ now, close }: { now: Now; close: () => void }) {
  const heading = useRef<HTMLHeadingElement>(null);
  const busy = now.step === "moving" || now.step === "undoing";
  const error = "error" in now ? now.error : undefined;
  const last = undoable(now);

  // The button that was pressed is gone. Carry on from the heading.
  useEffect(() => {
    if (document.activeElement === document.body) heading.current?.focus();
  }, [now.step]);

  function leave() {
    organizing.close();
    close();
  }

  return (
    <>
      <header>
        <h1 className="grow" ref={heading} tabIndex={-1}>Organize downloads</h1>
        {!busy && (
          <button className="btn" onClick={leave}>
            {now.step === "moved" || now.step === "undone" ? "Done"
              : now.step === "reading" || (now.step === "shown" && countFiles(now.list)) ? "Cancel" : "Close"}
          </button>
        )}
      </header>
      <div className="page organize">
        <div>
          {/* Stays on the page through every step, so each change is read aloud. */}
          <p className="now" role="status">{headline(now)}</p>
          {now.step === "shown" && <p className="lead path">{plainName(now.list.path)}</p>}
        </div>
        {error && <p className="error-text" role="alert">{error}</p>}
        {(now.step === "unread" || (now.step === "shown" && error)) && (
          <button className="btn" onClick={organizing.read}>Read the folder again</button>
        )}
        {now.step === "shown" && <List list={now.list} />}
        {busy && <p className="meta row"><span className="pulse" />Keep Tandem open until this is done.</p>}
        {now.step === "moved" && (
          <>
            <Problems problems={now.result.problems} />
            {last && (
              <section className="callout">
                <div><h2>Not what you wanted?</h2><p>Undo puts the files back where they were.</p></div>
                <button className="btn" onClick={organizing.undo}>Undo</button>
              </section>
            )}
          </>
        )}
        {now.step === "undone" && (
          <>
            <Problems problems={now.result.problems} />
            {last && <button className="btn" onClick={organizing.undo}>Try again</button>}
          </>
        )}
      </div>
    </>
  );
}

function List({ list }: { list: Sorting }) {
  const count = countFiles(list);
  return (
    <>
      {list.last && (
        <section className="callout">
          <div>
            <h2>Undo the last time?</h2>
            <p>Tandem moved {files(list.last.files)} then. They can still go back where they were.</p>
          </div>
          <button className="btn" onClick={organizing.undo}>Undo last time</button>
        </section>
      )}
      {count > 0 && (
        <section>
          <h2>Where they go</h2>
          <ul className="list">
            {list.groups.map((g) => (
              <li key={g.folder}>
                <Names title={<>{g.folder}{g.new && <span className="meta">New folder</span>}</>} count={files(g.files.length)}>
                  {g.files.map((f) => (
                    <li key={f.name}>
                      {plainName(f.name)}
                      {f.renamed && <span className="meta">Name taken, becomes {plainName(f.renamed)}</span>}
                    </li>
                  ))}
                </Names>
              </li>
            ))}
          </ul>
        </section>
      )}
      {list.left.length > 0 && (
        <section>
          <h2>Left where they are</h2>
          <Reasons items={list.left} />
        </section>
      )}
      {count > 0 && (
        <div className="actions">
          <button className="btn primary" onClick={organizing.move}>Move {files(count)}</button>
          <p className="meta">Nothing is deleted or replaced. You can undo this.</p>
        </div>
      )}
    </>
  );
}

function Problems({ problems }: { problems: Problem[] }) {
  if (!problems.length) return null;
  return (
    <section>
      <h2>{problemLine(problems)}</h2>
      <Reasons items={problems} />
    </section>
  );
}

function Reasons({ items }: { items: { name: string; reason: string }[] }) {
  return (
    <ul className="list">
      {byReason(items).map(({ reason, names }) => (
        <li key={reason}>
          <Names title={plainName(reason)} count={String(names.length)}>
            {names.map((n) => <li key={n}>{plainName(n)}</li>)}
          </Names>
        </li>
      ))}
    </ul>
  );
}

function Names({ title, count, children }: { title: ReactNode; count: string; children: ReactNode }) {
  return (
    <details>
      <summary><span className="grow">{title}</span><span className="meta num">{count}</span></summary>
      <ul>{children}</ul>
    </details>
  );
}
