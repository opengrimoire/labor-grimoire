import type { Reason } from "../groups";
import type { Failure } from "../messages";
import type { Problem } from "../popup-view.svelte";

const failures: Readonly<Record<Failure, string>> = {
  unconnected: "This browser does not reach the app. Open Labor Grimoire, and connect it in Settings.",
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
  changed: "The answer or the files changed in Labor Grimoire. Fill the form again.",
  full: "Too many jobs wait for the app. Open Labor Grimoire to bring them in.",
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
  unknown: "Not recognized. Answer it on the page.",
};

const problems: Readonly<Record<Problem, string>> = {
  ...failures,
  no_form: "This page shows no form that the extension can fill.",
  not_allowed:
    "Without that permission, the extension cannot fill this form. The answers are in Labor Grimoire.",
  too_big: "This form is too large for the extension. Copy the answers from Labor Grimoire.",
  unread: "The page changed, or it does not let the extension work. Load the page and try again.",
};

export const en = {
  old: "The app has a new version of this extension.",
  renew: "Use the new version",
  closedSite: (site: string): string => `${site} does not allow programs to read its pages.`,
  unread: "This page has no text of a job that the extension can read.",
  paste: "Select the text of the job, copy it, and paste it in Labor Grimoire under Jobs.",
  title: "Job",
  company: "Company",
  posted: (day: string): string => `Published on ${day}`,
  save: "Save this job",
  willWait: "Labor Grimoire is closed. The job waits, and comes in when you open the app.",
  saved: "Saved in Labor Grimoire.",
  known: "This job was already in Labor Grimoire.",
  waits: "The job waits. It comes in when you open Labor Grimoire.",
  failures,
  toForm: "Fill the form of this page",
  here: "This job is in Labor Grimoire.",
  asAnother: "Save as another job",
  application: "Application of this form",
  mostChoices: (count: number): string => `Only the ${String(count)} newest applications are here.`,
  another: "Choose another",
  sendsAtOnce:
    "Some pages send the email or a file to the company as soon as the field has it. Undo cannot take that back.",
  fill: "Fill this form",
  elsewhere: (site: string): string =>
    `The form of this page is from ${site}. The browser asks whether the extension can work there.`,
  allow: "Allow and fill",
  working: "Working on the page.",
  groups: {
    filled: (count: number): string => `Filled: ${String(count)}`,
    confirm: (count: number): string => `To confirm: ${String(count)}`,
    open: (count: number): string => `Open: ${String(count)}`,
    yours: (count: number): string => `Yours: ${String(count)}`,
  },
  use: "Use",
  useFor: (label: string): string => `Use the answer for: ${label}`,
  keep: "Keep",
  keepFor: (label: string): string => `Keep for other forms the answer for: ${label}`,
  unnamed: (position: number): string => `Field ${String(position)}, without a name`,
  reasons,
  undo: "Undo",
  again: "Fill again",
  undone: "The form has what it had before.",
  left: "The form has what it had before, except these fields. Look at them on the page:",
  problems,
};

export type Texts = typeof en;
