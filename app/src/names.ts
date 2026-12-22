/** Readable names for common Windows apps, by process name in lower case without ".exe". */
const NAMES = new Map([
  ["outlook", "Outlook"], ["olk", "Outlook (new)"], ["excel", "Excel"], ["winword", "Word"], ["powerpnt", "PowerPoint"],
  ["onenote", "OneNote"], ["msedge", "Microsoft Edge"], ["chrome", "Google Chrome"], ["firefox", "Firefox"], ["brave", "Brave"],
  ["explorer", "File Explorer"], ["notepad", "Notepad"], ["notepad++", "Notepad++"], ["mspaint", "Paint"],
  ["calculatorapp", "Calculator"], ["systemsettings", "Settings"], ["applicationframehost", "Windows app"],
  ["code", "Visual Studio Code"], ["devenv", "Visual Studio"], ["windowsterminal", "Windows Terminal"],
  ["cmd", "Command Prompt"], ["powershell", "Windows PowerShell"], ["pwsh", "PowerShell"],
  ["teams", "Microsoft Teams"], ["ms-teams", "Microsoft Teams"], ["slack", "Slack"], ["discord", "Discord"],
  ["whatsapp", "WhatsApp"], ["zoom", "Zoom"], ["spotify", "Spotify"], ["acrobat", "Adobe Acrobat"],
]);

/** For showing only. Blocking, saving and sending use the process name itself. */
export function appName(process: string): string {
  const stem = process.trim().replace(/\.exe$/i, "");
  if (!stem) return "Unknown app";
  const known = NAMES.get(stem.toLowerCase());
  if (known) return known;
  // Mixed case is the maker's own spelling, and short capitals are often initials.
  if (stem === stem.toLowerCase()) return stem.charAt(0).toUpperCase() + stem.slice(1);
  if (stem === stem.toUpperCase() && stem.length > 4) return stem.charAt(0) + stem.slice(1).toLowerCase();
  return stem;
}

/** The window title, with the app name added unless the title already ends with it. */
export function windowName(title: string, process: string): string {
  const name = appName(process);
  // Edge puts a zero-width space inside its own name.
  const plain = title.replace(/\u200b/g, "").trim().toLowerCase();
  const rest = plain.slice(0, -name.length);
  const named = plain.endsWith(name.toLowerCase()) && !/[\p{L}\p{N}]$/u.test(rest);
  return named ? title : `${title} (${name})`;
}
