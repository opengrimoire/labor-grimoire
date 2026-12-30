import { beforeEach, expect, test, vi } from "vitest";
import { Filler } from "./filler";
import type { Ask, Filling, Outcome, Question, Writing } from "./messages";
import type { Pages } from "./pages";

const TAB = 7;
const JOB = { id: "018f3a1c-0000-7000-8000-000000000001", title: "Head baker", company: "Roble Bakery" };

const question = (label: string, input: Question["input"] = "text"): Question => ({
  section: "",
  label,
  description: "",
  options: [],
  input,
  is_required: true,
  is_cut: false,
});
const formOf = (questions: readonly Question[], changes: object = {}): unknown => ({
  is: "form",
  id: 1,
  page: "https://jobs.bakery.example/apply",
  questions,
  docx: [],
  frames: [],
  hidden_frames: [],
  is_inside: false,
  ...changes,
});
const done = (value: unknown): Outcome => ({ is: "done", value });

type Answers = Readonly<Record<string, (...input: never[]) => unknown>>;

interface Desk {
  readonly filler: Filler;
  readonly asks: Ask[];
  /** What the filler used in the pages, with the name of the document. */
  readonly uses: (readonly [string, string, ...unknown[]])[];
}

/** An app and pages that answer what the test says. The pages remember, as the real ones do. */
function deskWith(
  pages: Readonly<Record<string, Answers>>,
  app: (ask: Ask) => Outcome,
  closed?: string,
): Desk {
  const asks: Ask[] = [];
  const uses: Desk["uses"] = [];
  const memory = new Map<string, unknown>();
  const use = (document: string, tool: string, input: readonly unknown[]): unknown => {
    uses.push([document, tool, ...input]);
    if (tool === "remember") memory.set(document, input[1]);
    if (tool === "remembered") return memory.get(document) ?? "";
    const answer = pages[document]?.[tool] as ((...input: readonly unknown[]) => unknown) | undefined;
    if (answer) return answer(...input);
    if (tool === "write") return (input[1] as readonly Writing[]).map(() => "filled");
    if (tool === "states") return (input[1] as readonly number[]).map(() => "filled");
    return null;
  };
  const tools: Pages = {
    inAll: (tab, tool, ...input) =>
      Promise.resolve(
        Object.keys(pages).map((document) => ({
          place: { tab, document },
          result: use(document, tool, input),
        })),
      ),
    inOne: ({ document }, tool, ...input) => Promise.resolve(use(document, tool, input)),
  };
  const filler = new Filler(
    (ask) => {
      asks.push(ask);
      return Promise.resolve(app(ask));
    },
    tools,
    {
      closed: (sites) => Promise.resolve(sites.find((site) => site === closed)),
      systemOf: (site) => new URL(site).hostname.split(".").slice(-2).join("."),
    },
  );
  return { filler, asks, uses };
}

/** An app with these fields and with a file in two parts. */
function appWith(fields: Filling["fields"], file?: (part: number) => Outcome): (ask: Ask) => Outcome {
  return (ask) => {
    if (ask.ask === "lists") return done({ open: [] });
    if (ask.ask === "plan") return done({ fields });
    if (ask.ask === "file" && file) return file(ask.part);
    return done(null);
  };
}

beforeEach(() => {
  vi.spyOn(console, "info").mockImplementation(() => undefined);
  vi.spyOn(console, "error").mockImplementation(() => undefined);
});

test("the answers go in the frame with the form, first the texts and last the files", async () => {
  const questions = [
    question("CV", "file"),
    question("Country", "choice"),
    question("Name"),
    question("City"),
    question("Gender", "choice"),
  ];
  const desk = deskWith(
    { top: { readForm: () => formOf([question("Search")]) }, frame: { readForm: () => formOf(questions) } },
    appWith(
      [
        { key: "a", is: "ready", written: { as: "cv" }, text: "" },
        { key: "b", is: "ready", written: { as: "options", options: [2] }, text: "Mexico" },
        { key: "c", is: "ready", written: { as: "text", text: "Ana" }, text: "Ana" },
        { key: "d", is: "look", written: { as: "text", text: "Puebla" }, text: "Puebla" },
        { key: "e", is: "yours", group: "gender" },
      ],
      (part) =>
        done({ name: "Ana CV.pdf", revision: "r", parts: 2, data: btoa(part === 0 ? "one " : "two") }),
    ),
  );
  const outcome = await desk.filler.fill(TAB, JOB);
  expect(outcome).toMatchObject({
    is: "done",
    value: {
      is: "filled",
      job: JOB,
      fields: [
        { label: "CV", is: "ready", state: "filled" },
        { is: "ready", state: "filled" },
        { is: "ready", state: "filled" },
        { is: "look", text: "Puebla" },
        { is: "yours", group: "gender", state: null },
      ],
    },
  });
  const file = { name: "Ana CV.pdf", type: "application/pdf", data: btoa("one two") };
  expect(desk.uses.filter(([, tool]) => tool === "write")).toEqual([
    [
      "frame",
      "write",
      1,
      [
        { position: 2, written: { as: "text", text: "Ana" } },
        { position: 1, written: { as: "options", options: [2] } },
        { position: 0, written: { as: "cv" }, file },
      ],
      false,
    ],
  ]);
  // Nobody looks at a field that only the person answers.
  expect(desk.uses.find(([, tool]) => tool === "states")).toEqual(["frame", "states", 1, [0, 1, 2, 3]]);
  expect(desk.asks.flatMap((ask) => (ask.ask === "file" ? [[ask.part, ask.revision]] : []))).toEqual([
    [0, null],
    [1, "r"],
  ]);
});

test("a proposal goes in the field only after the app accepts the text that the person saw", async () => {
  let isTaken = false;
  let hasChanged = true;
  const plan = appWith([{ key: "a", is: "look", written: { as: "text", text: "Puebla" }, text: "Puebla" }]);
  const desk = deskWith(
    {
      top: {
        readForm: () => formOf([question("City")]),
        write: () => [isTaken ? "filled" : "not_kept"],
        states: () => [isTaken ? "filled" : "empty"],
      },
    },
    (ask) => (ask.ask === "accept" && hasChanged ? { is: "failed", why: "changed" } : plan(ask)),
  );
  await desk.filler.fill(TAB, JOB);
  const chosen = (): number =>
    desk.uses.filter(([, tool, , , isChosen]) => tool === "write" && isChosen).length;
  expect(await desk.filler.use(TAB, 0)).toEqual({ is: "failed", why: "changed" });
  expect(chosen()).toBe(0);
  hasChanged = false;
  expect(await desk.filler.use(TAB, 0)).toMatchObject({
    value: { fields: [{ is: "ready", state: "not_kept" }] },
  });
  expect(desk.asks.at(-1)).toEqual({ ask: "accept", job: JOB.id, key: "a", text: "Puebla" });
  isTaken = true;
  expect(await desk.filler.use(TAB, 0)).toMatchObject({
    value: { fields: [{ is: "ready", state: "filled" }] },
  });
  expect(chosen()).toBe(2);
  // The app already has the answer as one of the person.
  expect(desk.asks.filter(({ ask }) => ask === "accept")).toHaveLength(2);
});

test("a file that is not ready leaves only its field empty", async () => {
  const desk = deskWith(
    { top: { readForm: () => formOf([question("CV", "file"), question("Name")], { docx: [0] }) } },
    appWith(
      [
        { key: "a", is: "ready", written: { as: "cv" }, text: "" },
        { key: "b", is: "ready", written: { as: "text", text: "Ana" }, text: "Ana" },
      ],
      () => ({ is: "failed", why: "not_ready" }),
    ),
  );
  expect(await desk.filler.fill(TAB, JOB)).toMatchObject({
    value: { fields: [{ state: "no_file" }, { state: "filled" }] },
  });
  expect(desk.asks.find(({ ask }) => ask === "file")).toMatchObject({ kind: "docx" });
});

test("a page without a form, a hostile page and a failed app write nothing", async () => {
  const site = "https://boards.greenhouse.io";
  const open = appWith([{ key: "a", is: "open", is_reusable: true }]);
  const cases: readonly (readonly [unknown, (ask: Ask) => Outcome, Outcome])[] = [
    [formOf([], { frames: ["https://ads.example"] }), open, done({ is: "no_form" })],
    [
      formOf([question("Name")], { frames: ["https://ads.example", site] }),
      open,
      done({ is: "elsewhere", site }),
    ],
    [{ is: "too_big" }, open, done({ is: "too_big" })],
    [{ is: "form", id: "1" }, open, done({ is: "unread" })],
    [null, open, done({ is: "unread" })],
    [formOf([question("Name")]), () => ({ is: "failed", why: "closed" }), { is: "failed", why: "closed" }],
    [formOf([question("Name")]), () => ({ is: "waits" }), { is: "failed", why: "closed" }],
    [formOf([question("Name")]), appWith([]), { is: "failed", why: "unreadable" }],
  ];
  for (const [answer, app, expected] of cases) {
    const desk = deskWith({ top: { readForm: () => answer } }, app, site);
    expect(await desk.filler.fill(TAB, JOB)).toEqual(expected);
    expect(desk.uses.some(([, tool]) => tool === "write")).toBe(false);
  }
});

test("a popup that opens again sees the last fill, and an undo ends it", async () => {
  const desk = deskWith(
    { top: { readForm: () => formOf([question("Name"), question("Phone")]), undo: () => [1] } },
    appWith([
      { key: "a", is: "ready", written: { as: "text", text: "Ana" }, text: "Ana" },
      { key: "b", is: "ready", written: { as: "text", text: "55" }, text: "55" },
    ]),
  );
  expect(await desk.filler.filled(TAB)).toEqual(done(null));
  const running = desk.filler.fill(TAB, JOB);
  // While it runs, the popup waits for it.
  const seen = desk.filler.filled(TAB);
  expect(await seen).toEqual(await running);
  expect(await desk.filler.filled(TAB)).toEqual(await running);
  expect(await desk.filler.undo(TAB)).toEqual(
    done({ is: "undone", job: JOB.id, left: [{ position: 1, label: "Phone" }] }),
  );
  // The application does not have the questions of this page any more.
  expect(desk.asks.at(-1)).toEqual({
    ask: "forget",
    job: JOB.id,
    page: "https://jobs.bakery.example/apply",
    keys: ["a", "b"],
  });
  expect(await desk.filler.filled(TAB)).toEqual(done(null));
  expect(await desk.filler.undo(TAB)).toEqual(done({ is: "unread" }));
});

test("an undo does not need the app", async () => {
  let isClosed = false;
  const plan = appWith([{ key: "a", is: "ready", written: { as: "text", text: "Ana" }, text: "Ana" }]);
  const desk = deskWith({ top: { readForm: () => formOf([question("Name")]), undo: () => [] } }, (ask) =>
    isClosed ? { is: "failed", why: "closed" } : plan(ask),
  );
  await desk.filler.fill(TAB, JOB);
  isClosed = true;
  expect(await desk.filler.undo(TAB)).toEqual(done({ is: "undone", job: JOB.id, left: [] }));
});

test("only an answer that the app wants leaves the page, and only when the person keeps it", async () => {
  const questions = [question("Travel"), question("Spoon"), question("Gender"), question("Name")];
  const page = {
    readForm: () => formOf(questions),
    states: (_: number, positions: readonly number[]) => positions.map(() => "has_value"),
    answer: (_: number, position: number) => (position === 0 ? { is: "text", text: "Two days" } : null),
  };
  const desk = deskWith(
    { top: page },
    appWith([
      { key: "a", is: "open", is_reusable: true },
      { key: "b", is: "open", is_reusable: false },
      { key: "c", is: "yours", group: "gender" },
      { key: "d", is: "open", is_reusable: true },
    ]),
  );
  await desk.filler.fill(TAB, JOB);
  const read = (): number[] => desk.uses.flatMap(([, tool, , at]) => (tool === "answer" ? [Number(at)] : []));
  expect(read()).toEqual([]);

  const refused = { is: "failed", why: "refused" };
  expect(await desk.filler.keep(TAB, 1)).toEqual(refused);
  expect(await desk.filler.keep(TAB, 2)).toEqual(refused);
  expect(await desk.filler.keep(TAB, 9)).toEqual(refused);
  expect(read()).toEqual([]);
  // The page has nothing that can be an answer.
  expect(await desk.filler.keep(TAB, 3)).toEqual(refused);

  const kept = await desk.filler.keep(TAB, 0);
  expect(kept).toMatchObject({ value: { fields: [{ text: "Two days", reuse: "kept" }, {}, {}, {}] } });
  const value = { is: "text", text: "Two days" };
  expect(desk.asks.filter(({ ask }) => ask === "keep")).toEqual([
    { ask: "keep", job: JOB.id, key: "a", value },
  ]);
  // The second press has nothing left to keep.
  expect(await desk.filler.keep(TAB, 0)).toEqual(refused);
});
