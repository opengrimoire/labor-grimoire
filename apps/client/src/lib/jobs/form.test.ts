import { expect, test, vi } from "vitest";
import FILES from "../../../../../fixtures/boundary/files-view.json";
import SHEET from "../../../../../fixtures/boundary/sheet-view.json";
import { Steps } from "$lib/app/steps.svelte";
import type { Backend, FilesView, FormField, JobRow, Proposal, SheetView } from "$lib/backend";
import { filesView } from "$lib/backend/files";
import { sheetView } from "$lib/backend/forms";
import {
  copyOf,
  formerQuestion,
  formerText,
  groupsOf,
  isOnlyHere,
  needsCountry,
  rowOf,
  shownAddress,
  waitingIn,
} from "./form";
import { FormStore } from "./form.svelte";

const sheet = sheetView(SHEET, "sheet");
const files = filesView(FILES, "files");

const PROPOSAL: Proposal = {
  written: { as: "text", text: "15000" },
  text: "15,000 MXN al mes",
  value: { is: "text", text: "15,000" },
  from: { is: "here" },
};

function field(one: Partial<FormField>, question: Partial<FormField["question"]> = {}): FormField {
  return {
    key: "k1",
    question: {
      section: "",
      label: "Pretensión salarial",
      description: "",
      options: [],
      input: "text",
      is_required: true,
      is_cut: false,
      ...question,
    },
    asks: { is: "known", kind: "expected_salary" },
    scope: { is: "in", country: "MX" },
    state: { is: "ready", proposal: PROPOSAL },
    ...one,
  };
}

test("only a sure answer goes to the clipboard, as the form takes it", () => {
  expect(copyOf(field({}))).toBe("15000");
  expect(copyOf(field({ state: { is: "look", proposal: PROPOSAL } }))).toBeUndefined();
  expect(copyOf(field({ state: { is: "open", before: null } }))).toBeUndefined();
  const file: Proposal = { ...PROPOSAL, written: { as: "cv" }, text: "", value: null };
  expect(copyOf(field({ state: { is: "ready", proposal: file } }))).toBeUndefined();
  const chosen: Proposal = { ...PROPOSAL, written: { as: "options", options: [1] }, text: "Sí" };
  expect(copyOf(field({ state: { is: "ready", proposal: chosen } }))).toBe("Sí");
});

test("the app shows what it proposes as not sure, and gives no answer to a private question", () => {
  expect(rowOf(field({ state: { is: "look", proposal: PROPOSAL } }))).toMatchObject({
    is: "answer",
    isSure: false,
  });
  expect(rowOf(field({ state: { is: "yours", group: "age" } }))).toEqual({ is: "page", why: "yours" });
  expect(rowOf(field({ state: { is: "unknown" } }))).toEqual({ is: "page", why: "unknown" });
});

test("the person can correct an answer of the profile, which has only words", () => {
  const known: Proposal = { ...PROPOSAL, value: null, from: { is: "profile" } };
  expect(rowOf(field({ state: { is: "ready", proposal: known } }))).toMatchObject({
    value: { is: "text", text: known.text },
  });
});

test("a letter is never written in the sheet, not even for a field of text", () => {
  const letter = field(
    { asks: { is: "known", kind: "letter_file" }, state: { is: "open", before: null } },
    { input: "long_text" },
  );
  expect(rowOf(letter)).toEqual({ is: "file", document: "letter", isReady: false });
});

test("a former answer can be used again only where any text fits", () => {
  const before = { question: "¿Por qué tú?", text: "Soy puntual." };
  const asks = { is: "known", kind: "about_you" } as const;
  const long = field({ asks, state: { is: "open", before } }, { input: "long_text" });
  expect([formerQuestion(long), formerText(long)]).toEqual([before.question, before.text]);
  const choice = field({ asks, state: { is: "open", before } }, { input: "choice", options: ["Sí", "No"] });
  expect([formerQuestion(choice), formerText(choice)]).toEqual([before.question, undefined]);
});

test("an answer for one application is told apart from one for all", () => {
  expect(isOnlyHere(field({}))).toBe(true);
  const kept: Proposal = { ...PROPOSAL, from: { is: "library", id: "a1", question: null } };
  expect(isOnlyHere(field({ state: { is: "ready", proposal: kept } }))).toBe(false);
});

test("an optional question and one that the app does not know wait for nobody", () => {
  const open = { state: { is: "open", before: null } } as const;
  const view = (...fields: FormField[]): SheetView => ({ ...sheet, fields });
  expect(waitingIn(view(field(open), field(open, { is_required: false }), field({})))).toBe(1);
  expect(waitingIn(view(field({ ...open, asks: { is: "unknown" } })))).toBe(0);
});

test("the country is a question only when an answer depends on it", () => {
  const view = { ...sheet, is_country_chosen: false, fields: [field({})] };
  expect(needsCountry(view)).toBe(false);
  expect(needsCountry({ ...view, is_country_chosen: true })).toBe(true);
  expect(needsCountry({ ...view, fields: [field({ scope: { is: "unknown" } })] })).toBe(true);
});

test("questions keep the order of the form under its headings", () => {
  const one = (key: string, section: string): FormField => field({ key }, { section });
  const groups = groupsOf([one("a", ""), one("b", "Datos"), one("c", "Datos"), one("d", "")]);
  expect(groups.map(({ section, fields }) => [section, fields.map(({ key }) => key)])).toEqual([
    ["", ["a"]],
    ["Datos", ["b", "c"]],
    ["", ["d"]],
  ]);
});

test("an email address stands without the word that programs need", () => {
  expect(shownAddress("mailto:empleos@casanube.example.mx")).toBe("empleos@casanube.example.mx");
  expect(shownAddress("https://casanube.example.mx/empleos")).toBe("https://casanube.example.mx/empleos");
});

function start(core: Partial<Backend>): { store: FormStore; steps: Steps; rows: JobRow[] } {
  const rows: JobRow[] = [];
  const steps = new Steps();
  const store = new FormStore(steps, (row) => rows.push(row));
  store.start({ sheet: () => Promise.resolve(sheet), ...core } as unknown as Backend);
  steps.start(core as unknown as Backend, { can_undo: false, can_redo: false });
  return { store, steps, rows };
}

test("an answer shows the questions as they are after it, and the state of the job", async () => {
  const reply = vi.fn<Backend["reply"]>(() =>
    Promise.resolve({ jobs: [{ ...sheet.row, state: "ready" }], can_undo: true, can_redo: false }),
  );
  const { store, rows } = start({ reply });
  await store.show("j1");
  expect(await store.reply("j1", "k1", { reply: "accept" })).toBe(true);
  expect(reply).toHaveBeenCalledWith([{ job: "j1", key: "k1" }], { reply: "accept" });
  expect(rows.map(({ state }) => state)).toContain("ready");
});

test("the files of a job that the person left do not appear in the next one", async () => {
  let finish: (view: FilesView) => void = () => undefined;
  const { store } = start({ files: () => new Promise<FilesView>((resolve) => (finish = resolve)) });
  await store.show("j1");
  const reading = store.readFiles();
  await store.show("j2");
  finish(files);
  await reading;
  expect(store.files).toBeUndefined();
});

test("an address that does not open is said, and the next try takes it back", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const openAddress = vi.fn<Backend["openAddress"]>().mockRejectedValueOnce(new Error("no program"));
  const { store } = start({ openAddress });
  await store.show("j1");
  await store.openAddress();
  expect(store.unopened).toBe("address");
  openAddress.mockResolvedValueOnce();
  await store.openAddress();
  expect(store.unopened).toBeUndefined();
});
