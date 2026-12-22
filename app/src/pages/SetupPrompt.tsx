import type { Page } from "../App";
import { useStore } from "../store";

/** Shown on Home until a model is chosen. */
export function SetupPrompt({ go }: { go: (page: Page) => void }) {
  const { settings } = useStore();
  if (settings.planner.model) return null;
  return (
    <div className="callout quiet">
      <div>
        <h2>Set up a model for your own tasks</h2>
        <p>The suggestions above are simulated samples. To plan a task you type yourself, Tandem needs a model.</p>
      </div>
      <button className="btn" onClick={() => go("settings")}>Set up a model</button>
    </div>
  );
}
