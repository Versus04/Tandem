// Scripted tasks for the preview. Nothing here touches the computer.
import type { Plan, StepPlan } from "./engine";

const step = (
  title: string, log: string, handler: StepPlan["handler"], ms: number, risk: StepPlan["risk"], consequence?: string,
): StepPlan => ({ title, log, handler, ms, risk, consequence });

export const SAMPLES: Plan[] = [
  {
    goal: "Organize my downloads folder",
    app: "File Explorer",
    planningMs: 2600,
    steps: [
      step("Open Downloads", "Opened Downloads in File Explorer", "quick", 300, "navigate"),
      step("Read the file list", "Found 24 files: 9 PDFs, 11 images, 4 installers", "local", 1800, "read"),
      step("Create folders for PDFs and Images", "Created Documents and Images", "local", 2100, "edit"),
      step("Move 9 PDFs to Documents", "Selected 9 files and moved them", "local", 2600, "edit"),
      step("Move 11 images to Images", "Selected 11 files and moved them", "local", 2400, "edit"),
      step("Delete 4 old installers", "Deleted 4 .exe files", "local", 1500, "irreversible",
        "4 installer files (612 MB) will be permanently deleted from Downloads."),
    ],
  },
  {
    goal: "Rename my invoices",
    app: "File Explorer",
    planningMs: 3100,
    steps: [
      step("Open the Invoices folder", "Opened Invoices in File Explorer", "quick", 300, "navigate"),
      step("Find PDFs with “invoice” in the name", "3 of 17 files match", "local", 1600, "read"),
      step("Read the date and client in each PDF", "Acme 4 March, Birla 9 April, Zenith 2 May", "cloud", 3400, "read"),
      step("Rename 3 files to date and client", "Renamed to 2026-03-04-Acme.pdf and 2 more", "local", 2700, "edit"),
      step("Check that no old names are left", "0 files still match “invoice”", "quick", 200, "read"),
    ],
  },
  {
    goal: "Send the weekly report to my team",
    app: "Outlook",
    planningMs: 2900,
    steps: [
      step("Open Outlook", "Outlook is in front", "quick", 400, "navigate"),
      step("Start a new email", "Opened an empty message", "quick", 300, "navigate"),
      step("Fill in the team and the subject", "To: Team, Subject: Weekly report", "local", 2200, "edit"),
      step("Write a short summary", "Wrote 4 lines from report.docx", "cloud", 3800, "edit"),
      step("Attach report.docx", "Attached report.docx (84 KB)", "local", 1900, "edit"),
      step("Send the email", "Sent to 6 people", "local", 800, "irreversible",
        "“Weekly report” will be sent to 6 people with report.docx attached."),
    ],
  },
];

export function findSample(goal: string): Plan | undefined {
  const said = goal.trim().toLowerCase().replace(/[.!]+$/, "");
  return SAMPLES.find((s) => s.goal.toLowerCase() === said);
}
