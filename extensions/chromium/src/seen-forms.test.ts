import { expect, test } from "vitest";
import type { PageForm } from "./messages";
import { seenForms } from "./seen-forms";

type Form = Extract<PageForm, { is: "form" }>;

const systemOf = (site: string): string => new URL(site).hostname.split(".").slice(-2).join(".");
const formAt = (site: string, changes: Partial<Form> = {}): { readonly form: Form } => ({
  form: {
    is: "form",
    id: 1,
    page: `${site}/apply`,
    questions: [],
    docx: [],
    frames: [],
    hidden_frames: [],
    is_inside: true,
    ...changes,
  },
});
const sitesOf = (...forms: readonly { readonly form: Form }[]): readonly string[] =>
  seenForms(forms, systemOf).map(({ form }) => new URL(form.page).hostname);

const TOP = "https://bakery.example";
const BOARDS = "https://boards.greenhouse.io";
const NEW_BOARDS = "https://job-boards.greenhouse.io";
const LEVER = "https://jobs.lever.co";

test("a form of another site counts when the page around it shows it", () => {
  const top = { is_inside: false };
  expect(sitesOf(formAt(TOP, top), formAt(BOARDS))).toEqual(["bakery.example"]);
  // The address of the frame led to another site of the same system.
  expect(sitesOf(formAt(NEW_BOARDS), formAt(TOP, { ...top, frames: [BOARDS] }))).toEqual([
    "bakery.example",
    "job-boards.greenhouse.io",
  ]);
  const both = { ...top, frames: [BOARDS], hidden_frames: [NEW_BOARDS] };
  expect(sitesOf(formAt(TOP, both), formAt(BOARDS), formAt(NEW_BOARDS))).toEqual(["bakery.example"]);
});

test("a form inside a frame counts only when each page around it shows the next one", () => {
  const inner = formAt(LEVER);
  const middle = formAt(BOARDS, { frames: [LEVER] });
  const top = formAt(TOP, { is_inside: false, frames: [BOARDS] });
  expect(sitesOf(inner, middle, top)).toHaveLength(3);
  expect(sitesOf(inner, middle, formAt(TOP, { is_inside: false }))).toEqual(["bakery.example"]);
  expect(sitesOf(inner, formAt(BOARDS), top)).toHaveLength(2);
});
