import { afterEach, expect, test, vi } from "vitest";
import { CoreError, type Backend, type CvView, type SavedCv } from "$lib/backend";
import { FileStore } from "./files.svelte";

const view = (): CvView => ({
  pages: [],
  lines: [],
  others: [],
  groups: [],
  coverage: [],
  missing_signs: [],
  is_longer: false,
  language: "en",
  is_language_chosen: false,
  length: "one",
  design: "sans",
});

const now = (one: CvView | undefined) => (): Promise<CvView | undefined> => Promise.resolve(one);

function store(saveCv: Backend["saveCv"]): FileStore {
  const files = new FileStore();
  // The store asks the core for nothing else.
  files.start({ saveCv } as unknown as Backend);
  return files;
}

afterEach(() => vi.restoreAllMocks());

test("a saved file is only a file of the CV that it was made from", async () => {
  const file: SavedCv = { name: "Ana CV.pdf", difference: null };
  const files = store(() => Promise.resolve(file));
  const one = view();
  await files.save("j1", "pdf", "Save", now(one));
  expect(files.of(one)).toEqual({ is: "saved", view: one, file });
  expect(files.of(view())).toEqual({ is: "nothing" });
});

test("a dialog that closes without a place says nothing", async () => {
  const files = store(() => Promise.resolve(null));
  const one = view();
  await files.save("j1", "pdf", "Save", now(one));
  expect(files.of(one)).toEqual({ is: "nothing" });
});

test("only one dialog is open at a time", async () => {
  const { promise, resolve } = Promise.withResolvers<null>();
  const saveCv = vi.fn(() => promise);
  const files = store(saveCv);
  const one = view();
  const first = files.save("j1", "pdf", "Save", now(one));
  await files.save("j1", "docx", "Save", now(one));
  expect(files.of(view())).toEqual({ is: "saving" });
  resolve(null);
  await first;
  expect(saveCv).toHaveBeenCalledTimes(1);
});

test("a failure of the place is not one of the file", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const one = view();
  const place = store(() => Promise.reject(new CoreError({ kind: "save" })));
  await place.save("j1", "pdf", "Save", now(one));
  expect(place.of(one).is).toBe("unsaved");
  const made = store(() => Promise.reject(new CoreError({ kind: "document" })));
  await made.save("j1", "pdf", "Save", now(one));
  expect(made.of(one).is).toBe("unmade");
});

test("a file that ends after the person opened another job says nothing there", async () => {
  const files = store(() => Promise.resolve({ name: "Ana CV.pdf", difference: null }));
  await files.save("j1", "pdf", "Save", now(undefined));
  expect(files.of(view())).toEqual({ is: "nothing" });
});
