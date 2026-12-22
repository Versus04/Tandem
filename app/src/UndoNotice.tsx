import { hold, useNotice } from "./undo";

/** Has its own row under the page, so it never covers a question. Always mounted, so changes are announced. */
export function UndoNotice() {
  const notice = useNotice();
  return (
    <div className={notice ? "undo open" : "undo"} onPointerEnter={() => hold("hover", true)} onPointerLeave={() => hold("hover", false)}
      onFocus={() => hold("focus", true)} onBlur={() => hold("focus", false)}>
      {/* The key makes the same words count as news when they come twice. */}
      <p role="status">{notice && <span key={notice.id}>{notice.text}</span>}</p>
      {notice?.undo && <button className="btn small" onClick={notice.undo}>Undo</button>}
    </div>
  );
}
