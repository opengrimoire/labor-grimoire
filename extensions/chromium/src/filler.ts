import type { Schema } from "$lib/backend/schema";
import type { FormSites } from "./form-sites";
import {
  fieldStates,
  filledForm,
  filling,
  positions as positionsOf,
  lists,
  maybeAnswer,
  pageForm,
  part,
  type Ask,
  type Attachment,
  type Failure,
  type FillResult,
  type FilledField,
  type FilledForm,
  type Outcome,
  type PageForm,
  type Writing,
} from "./messages";
import type { Found, Pages, Place } from "./pages";
import { seenForms } from "./seen-forms";

type Form = PageForm & { readonly is: "form" };
type FileKind = keyof typeof FILE_TYPES;

const FILE_TYPES = {
  pdf: "application/pdf",
  docx: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
} as const;
/** The most parts of a file. Each one has less than the 1 MB of the line to the app. */
const MOST_PARTS = 64;

/** The app did not do what the extension asked. */
class Refused extends Error {
  constructor(readonly why: Failure) {
    super(`the app answered: ${why}`);
  }
}

/** The application that a form belongs to. */
export interface Job {
  readonly id: string;
  readonly title: string;
  readonly company: string;
}

/** Returns the options and the texts before the files, because a page can read a file and write over them. */
function inOrder(writings: readonly Writing[]): Writing[] {
  // The country of a phone changes when the page reads its prefix, so the texts are first.
  const rank = ({ written, file }: Writing): number => (file ? 2 : written.as === "text" ? 0 : 1);
  return [...writings].sort((one, other) => rank(one) - rank(other));
}

/**
 * Fills the form of a tab with one application. The page keeps the result and what its fields had, because the worker
 * sleeps and the popup closes. This only knows what is running now.
 */
export class Filler {
  readonly #ask: (ask: Ask) => Promise<Outcome>;
  readonly #pages: Pages;
  /** Finds the first of these sites that has forms and that the person did not allow yet. */
  readonly #sites: Pick<FormSites, "closed" | "systemOf">;
  readonly #running = new Map<number, Promise<Outcome>>();

  constructor(
    ask: (ask: Ask) => Promise<Outcome>,
    pages: Pages,
    sites: Pick<FormSites, "closed" | "systemOf">,
  ) {
    this.#ask = ask;
    this.#pages = pages;
    this.#sites = sites;
  }

  /** Reads the form of a tab and writes the answers that are ready. */
  fill(tab: number, job: Job): Promise<Outcome> {
    return this.#alone(tab, () => this.#fill(tab, job));
  }

  /** Writes a proposal that the person accepted, and tells the app. */
  use(tab: number, position: number): Promise<Outcome> {
    return this.#alone(tab, () => this.#use(tab, position));
  }

  /** Gives the app the answer that the person wrote in a field, for other forms. */
  keep(tab: number, position: number): Promise<Outcome> {
    return this.#alone(tab, () => this.#keepAnswer(tab, position));
  }

  /** Brings back what the fields had. */
  undo(tab: number): Promise<Outcome> {
    return this.#alone(tab, () => this.#undo(tab));
  }

  /** Returns what the last fill left in the tab, or nothing. A fill that still runs is the last one. */
  filled(tab: number): Promise<Outcome> {
    return this.#running.get(tab) ?? this.#answer(() => this.#look(tab));
  }

  /** Moves the page to a field. */
  goTo(tab: number, position: number): Promise<Outcome> {
    return this.#answer(async () => {
      const { place, form } = await this.#last(tab);
      return this.#pages.inOne(place, "goTo", form.form, position);
    });
  }

  /** Takes the marks away after everything that runs in the tab, unless the person looks at it again. */
  async leave(tab: number, isBack: () => boolean): Promise<void> {
    for (let last = this.#running.get(tab); last; last = this.#running.get(tab)) await last;
    if (isBack()) return;
    await this.#answer(async () => {
      const last = await this.#find(tab);
      if (last) await this.#pages.inOne(last.place, "unmark", last.form.form);
    });
  }

  async #answer(work: () => Promise<unknown>): Promise<Outcome> {
    try {
      return { is: "done", value: await work() };
    } catch (error) {
      if (error instanceof Refused) return { is: "failed", why: error.why };
      // The person went to another page, closed it, or the page changed in the middle.
      console.info(error);
      return { is: "done", value: { is: "unread" } satisfies FillResult };
    }
  }

  /** One change of a tab at a time. A second one waits for the first. */
  async #alone(tab: number, work: () => Promise<unknown>): Promise<Outcome> {
    const before = this.#running.get(tab);
    const now = (async () => {
      await before;
      return this.#answer(work);
    })();
    this.#running.set(tab, now);
    try {
      return await now;
    } finally {
      if (this.#running.get(tab) === now) this.#running.delete(tab);
    }
  }

  async #fill(tab: number, job: Job): Promise<FillResult> {
    const found = await this.#read(tab);
    if ("is" in found) return found;
    const { place } = found;
    const form = await this.#withLists(place, found.form);
    const { fields } = await this.#from(filling, {
      ask: "plan",
      job: job.id,
      page: form.page,
      questions: form.questions,
    });
    if (fields.length !== form.questions.length) throw new Refused("unreadable");

    const shown = fields.map((field, position): FilledField => {
      const proposal = "written" in field ? field : undefined;
      return {
        key: field.key,
        label: form.questions[position]?.label ?? "",
        is: field.is,
        group: field.is === "yours" ? field.group : "",
        written: proposal?.written ?? null,
        text: proposal?.text ?? "",
        reuse: field.is === "open" && field.is_reusable ? "possible" : "no",
        state: null,
      };
    });
    const filled: FilledForm = {
      is: "filled",
      form: form.id,
      page: form.page,
      job,
      docx: form.docx,
      fields: shown,
    };
    const ready = shown.flatMap((field, position) => (field.is === "ready" ? [position] : []));
    const written = await this.#write(place, filled, ready, false);
    return this.#keep(place, written);
  }

  async #use(tab: number, position: number): Promise<FillResult> {
    const { place, form } = await this.#last(tab);
    const field = form.fields[position];
    if (!field?.written) throw new Refused("changed");
    // The app first says whether the answer is still the one that the person saw.
    if (field.is === "look") {
      const { key, text } = field;
      await this.#from((value) => value, { ask: "accept", job: form.job.id, key, text });
    }
    const fields = form.fields.map((one, index) =>
      index === position ? { ...one, is: "ready" as const } : one,
    );
    return this.#keep(place, await this.#write(place, { ...form, fields }, [position], true));
  }

  async #keepAnswer(tab: number, position: number): Promise<FillResult> {
    const { place, form } = await this.#last(tab);
    const field = form.fields[position];
    // What the app does not want never leaves the page, not even to the worker.
    if (field?.is !== "open" || field.reuse !== "possible") throw new Refused("refused");
    const value = maybeAnswer(await this.#pages.inOne(place, "answer", form.form, position), "answer");
    if (!value) throw new Refused("refused");
    await this.#from((done) => done, { ask: "keep", job: form.job.id, key: field.key, value });
    const text = value.is === "text" ? value.text : value.is === "options" ? value.options.join(", ") : "";
    const fields = form.fields.map((one, index) =>
      index === position ? { ...one, text, reuse: "kept" as const } : one,
    );
    return this.#keep(place, { ...form, fields });
  }

  async #undo(tab: number): Promise<FillResult> {
    const { place, form } = await this.#last(tab);
    const left = positionsOf(await this.#pages.inOne(place, "undo", form.form), "left");
    await this.#pages.inOne(place, "remember", form.form, "");
    const { job, page, fields } = form;
    // The page is already as it was. An app that closed keeps only a page that nobody fills.
    const told = await this.#ask({
      ask: "forget",
      job: job.id,
      page,
      keys: fields.map(({ key }) => key),
    });
    if (told.is !== "done") console.info("the app keeps the page", told);
    return {
      is: "undone",
      job: job.id,
      left: left.map((position) => ({ position, label: form.fields[position]?.label ?? "" })),
    };
  }

  async #look(tab: number): Promise<FilledForm | null> {
    const last = await this.#find(tab);
    return last ? this.#withStates(last.place, last.form) : null;
  }

  /** Reads the forms of the tab, and takes the one with the most questions. */
  async #read(tab: number): Promise<FillResult | { readonly place: Place; readonly form: Form }> {
    const read = (await this.#pages.inAll(tab, "readForm")).flatMap(({ place, result }) => {
      try {
        return [{ place, form: pageForm(result, "form") }];
      } catch (error) {
        console.info(error);
        return [];
      }
    });
    if (read.length === 0) return { is: "unread" };
    const whole = read.flatMap(({ place, form }) => (form.is === "form" ? [{ place, form }] : []));
    const forms = seenForms(whole, (site) => this.#sites.systemOf(site));
    // The page can have a small form of its own, such as one for news, around the frame with the application.
    const site = await this.#sites.closed(forms.flatMap(({ form }) => form.frames));
    if (site !== undefined) return { is: "elsewhere", site };
    const most = Math.max(0, ...forms.map(({ form }) => form.questions.length));
    const best = forms.find(({ form }) => form.questions.length === most);
    if (best && most > 0) return best;
    if (whole.length < read.length) return { is: "too_big" };
    return { is: "no_form" };
  }

  /** Reads the options of the lists that belong to a question that the app knows. */
  async #withLists(place: Place, form: Form): Promise<Form> {
    const { open } = await this.#from(lists, { ask: "lists", questions: form.questions });
    if (open.length === 0) return form;
    const opened = pageForm(await this.#pages.inOne(place, "openLists", form.id, open), "form");
    if (opened.is !== "form") throw new Error("the form changed");
    return opened;
  }

  /** Writes proposals, and says how each field is after it. */
  async #write(
    place: Place,
    form: FilledForm,
    positions: readonly number[],
    isChosen: boolean,
  ): Promise<FilledForm> {
    const files = new Map<string, Attachment | undefined>();
    const writings: Writing[] = [];
    for (const position of positions) {
      const written = form.fields[position]?.written;
      if (!written) continue;
      if (written.as !== "cv" && written.as !== "letter") {
        writings.push({ position, written });
        continue;
      }
      const kind: FileKind = form.docx.includes(position) ? "docx" : "pdf";
      const name = `${written.as} ${kind}`;
      if (!files.has(name)) files.set(name, await this.#file(form.job.id, written.as, kind));
      const file = files.get(name);
      if (file) writings.push({ position, written, file });
    }
    const ordered = inOrder(writings);
    const states = fieldStates(
      await this.#pages.inOne(place, "write", form.form, ordered, isChosen),
      "states",
    );
    const fields = form.fields.map((field, position): FilledField => {
      if (!positions.includes(position)) return field;
      const index = ordered.findIndex((one) => one.position === position);
      return { ...field, state: states[index] ?? "no_file" };
    });
    return { ...form, fields };
  }

  /** Looks at the fields again, because the page or the person can change them at any time. */
  async #withStates(place: Place, form: FilledForm): Promise<FilledForm> {
    // The extension does not look at the fields that only the person answers.
    const looked = form.fields.flatMap(({ is, written, state }, position) =>
      (written && state !== "no_file") || is === "open" ? [position] : [],
    );
    const states = fieldStates(await this.#pages.inOne(place, "states", form.form, looked), "states");
    const fields = form.fields.map((field, position) => {
      const state = states[looked.indexOf(position)];
      if (state === undefined) return field;
      // An answer that the page did not take leaves the field empty.
      const wasRefused = field.state === "not_kept" || field.state === "by_hand";
      return { ...field, state: wasRefused && state === "empty" ? field.state : state };
    });

    return { ...form, fields };
  }

  async #keep(place: Place, form: FilledForm): Promise<FilledForm> {
    const now = await this.#withStates(place, form);
    await this.#pages.inOne(place, "remember", now.form, JSON.stringify(now));
    return now;
  }

  async #find(tab: number): Promise<{ readonly place: Place; readonly form: FilledForm } | undefined> {
    const all: Found[] = await this.#pages.inAll(tab, "remembered");
    const last = all.find(({ result }) => typeof result === "string" && result !== "");
    return last && { place: last.place, form: filledForm(JSON.parse(String(last.result)), "filled") };
  }

  async #last(tab: number): Promise<{ readonly place: Place; readonly form: FilledForm }> {
    const last = await this.#find(tab);
    if (!last) throw new Error("nothing was filled here");
    return last;
  }

  async #from<T>(schema: Schema<T>, ask: Ask): Promise<T> {
    const outcome = await this.#ask(ask);
    if (outcome.is === "waits") throw new Refused("closed");
    if (outcome.is === "failed") throw new Refused(outcome.why);
    try {
      return schema(outcome.value, ask.ask);
    } catch (error) {
      console.error(error);
      throw new Refused("unreadable");
    }
  }

  /** Brings a file of the application, or nothing when the app has not made it yet. */
  async #file(job: string, document: "cv" | "letter", kind: FileKind): Promise<Attachment | undefined> {
    const bring = async (number: number, revision: string | null): Promise<ReturnType<typeof part>> =>
      this.#from(part, { ask: "file", job, document, kind, revision, part: number });
    try {
      const first = await bring(0, null);
      if (first.parts > MOST_PARTS) throw new Refused("too_large");
      let bytes = atob(first.data);
      for (let number = 1; number < first.parts; number += 1) {
        bytes += atob((await bring(number, first.revision)).data);
      }
      return { name: first.name, type: FILE_TYPES[kind], data: btoa(bytes) };
    } catch (error) {
      if (error instanceof Refused && error.why === "not_ready") return undefined;
      throw error;
    }
  }
}
