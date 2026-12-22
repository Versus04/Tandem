import { describe, expect, it } from "vitest";
import { appName, windowName } from "./names";

describe("app names", () => {
  it.each([
    ["OUTLOOK.EXE", "Outlook"], ["msedge.exe", "Microsoft Edge"], ["Code.exe", "Visual Studio Code"],
    ["explorer.exe", "File Explorer"], ["WindowsTerminal.exe", "Windows Terminal"], ["winword", "Word"],
  ])("knows %s", (process, name) => expect(appName(process)).toBe(name));

  it.each([
    ["figma.exe", "Figma"], ["MYEDITOR.EXE", "Myeditor"], ["VLC.exe", "VLC"], ["GitHubDesktop.exe", "GitHubDesktop"],
    ["my.exe.tool.exe", "My.exe.tool"], ["constructor.exe", "Constructor"], ["No window", "No window"],
  ])("tidies %s", (process, name) => expect(appName(process)).toBe(name));

  it("says when the app is unknown", () => {
    for (const process of ["", "  ", ".exe"]) expect(appName(process)).toBe("Unknown app");
  });
});

describe("window names", () => {
  it("adds the app only when the title does not end with it", () => {
    expect(windowName("Inbox - Outlook", "OUTLOOK.EXE")).toBe("Inbox - Outlook");
    expect(windowName("News - Microsoft\u200b Edge", "msedge.exe")).toBe("News - Microsoft\u200b Edge");
    expect(windowName("Notepad", "notepad.exe")).toBe("Notepad");
    expect(windowName("Budget", "EXCEL.EXE")).toBe("Budget (Excel)");
    expect(windowName("My password", "WINWORD.EXE")).toBe("My password (Word)");
  });
  it("does not trust a title that names another app", () => {
    expect(windowName("Inbox - Outlook", "other.exe")).toBe("Inbox - Outlook (Other)");
    expect(windowName("Inbox - Outlook", "")).toBe("Inbox - Outlook (Unknown app)");
  });
});
