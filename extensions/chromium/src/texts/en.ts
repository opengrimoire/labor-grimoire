import type { Reason } from "../groups";
import type { Failure } from "../messages";
import type { Problem } from "../popup-view.svelte";

const failures: Readonly<Record<Failure, string>> = {
  unconnected: "This browser is not connected to the app. Open Labor Grimoire, and connect it in Settings.",
  closed: "Labor Grimoire is not open, or it cannot use its data.",
  busy: "Labor Grimoire is busy. Try again in a moment.",
  old_app: "Labor Grimoire is older than this extension. Update the app.",
  old_extension: "This extension is older than the app. Open Labor Grimoire, then load the extension again.",
  unreadable: "The app and the extension do not understand each other. Update the app.",
  too_large: "This page has too much text.",
  not_kept: "Labor Grimoire cannot save anything now. Open it to see why.",
  refused: "Labor Grimoire does not accept this content.",
  not_ready: "The files of this application are not ready yet.",
  no_job: "This application is not in Labor Grimoire any more.",
  changed: "The answer or the files changed in Labor Grimoire. Fill in the form again.",
  full: "Too many jobs are waiting. Open Labor Grimoire to add them.",
};

const reasons: Readonly<Record<Reason, string>> = {
  has_value: "The field has something else.",
  answered: "Answered on the page.",
  reusable: "Answered on the page. It can help in other forms.",
  kept: "Answered on the page, and kept for other forms.",
  not_kept: "The page did not take the answer.",
  by_hand: "Answer it on the page.",
  gone: "The page does not show it any more.",
  no_file: "The app has no file for it yet.",
  unknown: "The app does not recognize this question. Answer it on the page.",
};

const problems: Readonly<Record<Problem, string>> = {
  ...failures,
  no_form: "This page shows no form that the extension can fill in.",
  not_allowed:
    "Without that permission, the extension cannot fill in this form. The answers are in Labor Grimoire.",
  too_big: "This form is too large for the extension. Copy the answers from Labor Grimoire.",
  unread: "The page changed, or it does not let the extension work. Reload the page and try again.",
};

export const en = {
  old: "The app has a new version of this extension.",
  renew: "Use the new version",
  closedSite: (site: string): string => `${site} does not allow programs to read its pages.`,
  unread: "The extension found no job posting on this page.",
  paste: "Select the job posting, copy it, and paste it in Labor Grimoire under Jobs.",
  title: "Job",
  company: "Company",
  posted: (day: string): string => `Posted on ${day}`,
  save: "Save this job",
  willWait: "Labor Grimoire is closed. The job will be added when you open the app.",
  saved: "Saved in Labor Grimoire.",
  known: "This job was already in Labor Grimoire.",
  waits: "The job will be added when you open Labor Grimoire.",
  failures,
  toForm: "Fill in the form on this page",
  here: "This job is in Labor Grimoire.",
  asAnother: "Save as another job",
  application: "Application for this form",
  mostChoices: (count: number): string => `Only the ${String(count)} newest applications are here.`,
  another: "Choose another",
  sendsAtOnce:
    "Some pages send the email or a file to the company as soon as the field is filled in. Undo cannot reverse that.",
  fill: "Fill in this form",
  elsewhere: (site: string): string =>
    `The form on this page is from ${site}. The browser asks whether the extension can work there.`,
  allow: "Allow and fill in",
  working: "Working on the page.",
  groups: {
    filled: (count: number): string => `Filled in: ${String(count)}`,
    confirm: (count: number): string => `To confirm: ${String(count)}`,
    open: (count: number): string => `Left for you: ${String(count)}`,
    yours: (count: number): string => `Only you can answer: ${String(count)}`,
  },
  use: "Use",
  useFor: (label: string): string => `Use the answer for: ${label}`,
  keep: "Keep the answer",
  keepFor: (label: string): string => `Keep the answer for other forms: ${label}`,
  unnamed: (position: number): string => `Field ${String(position)}, without a name`,
  reasons,
  undo: "Undo",
  again: "Fill in again",
  undone: "The form is back to how it was.",
  left: "The form is back to how it was, except for these fields. Look at them on the page:",
  problems,
};

export type Texts = typeof en;
