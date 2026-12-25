import type { Answer, FormField, SheetView } from "$lib/backend";
import { editorOf } from "$lib/answers/editor";

/** What the row of a question is on the screen. */
export type Row =
  /** The person can write the answer here. `isSure` is false while the app only proposes it. */
  | { readonly is: "answer"; readonly text: string; readonly value: Answer | null; readonly isSure: boolean }
  /** A file of the application answers it. */
  | { readonly is: "file"; readonly document: "cv" | "letter"; readonly isReady: boolean }
  /** The person answers it only in the page of the form. */
  | { readonly is: "page"; readonly why: "yours" | "unknown" };

/** The kind whose answer is the letter, as a file or as a text. */
const LETTER = "letter_file";

/** What the app thinks that the question asks, or an empty text. */
export function kindOf({ asks }: FormField): string {
  return asks.is === "known" ? asks.kind : "";
}

export function countryOf({ scope }: FormField): string | null {
  return scope.is === "in" ? scope.country : null;
}

export function rowOf(field: FormField): Row {
  const { question, state } = field;
  if (state.is === "yours" || state.is === "unknown") return { is: "page", why: state.is };
  const kind = kindOf(field);
  const isReady = state.is === "ready";
  if (question.input === "file" || kind === LETTER)
    return { is: "file", document: kind === LETTER ? "letter" : "cv", isReady };
  if (state.is === "open") return { is: "answer", text: "", value: null, isSure: true };
  const { text, value } = state.proposal;
  // An answer of the profile has only its words, and the person can correct them here.
  return { is: "answer", text, value: value ?? { is: "text", text }, isSure: isReady };
}

/** What the clipboard gets for a question, or nothing while there is no sure answer that can be pasted. */
export function copyOf({ state }: FormField): string | undefined {
  if (state.is !== "ready") return undefined;
  const { written, text } = state.proposal;
  if (written.as === "text") return written.text;
  return written.as === "options" ? text : undefined;
}

/** The question of a former answer with other words, or nothing. */
export function formerQuestion({ state }: FormField): string | undefined {
  if (state.is === "open") return state.before?.question;
  if (state.is !== "look" || state.proposal.from.is !== "library") return undefined;
  return state.proposal.from.question ?? undefined;
}

/** A former text that the person can use again, when the question takes any text. */
export function formerText(field: FormField): string | undefined {
  const { question, state } = field;
  if (state.is !== "open" || state.before === null) return undefined;
  const editor = editorOf(question, kindOf(field));
  return editor === "line" || editor === "long" ? state.before.text : undefined;
}

/** Whether the answer of a question is only for this application. */
export function isOnlyHere({ state }: FormField): boolean {
  return state.is === "ready" && state.proposal.from.is === "here";
}

/** How many questions wait for the person. It is the rule of `Field::is_waiting` in `crates/lg-forms/src/plan.rs`. */
export function waitingIn({ fields }: SheetView): number {
  return fields.filter(
    ({ question, asks, state }) => question.is_required && asks.is === "known" && state.is === "open",
  ).length;
}

/** Whether the person has to say, or already said, in which country the job is. */
export function needsCountry({ is_country_chosen, fields }: SheetView): boolean {
  return is_country_chosen || fields.some(({ scope }) => scope.is === "unknown");
}

/** Questions of a form that stand under the same heading. */
export interface Group {
  readonly key: string;
  readonly section: string;
  readonly fields: readonly FormField[];
}

/** The questions in the order of the form, with the headings that it has. */
export function groupsOf(fields: readonly FormField[]): readonly Group[] {
  const groups: { key: string; section: string; fields: FormField[] }[] = [];
  for (const field of fields) {
    const last = groups.at(-1);
    if (last?.section === field.question.section) last.fields.push(field);
    else groups.push({ key: field.key, section: field.question.section, fields: [field] });
  }
  return groups;
}

const MAIL = "mailto:";

/** An address as a person writes it. */
export function shownAddress(address: string): string {
  return address.startsWith(MAIL) ? address.slice(MAIL.length) : address;
}
