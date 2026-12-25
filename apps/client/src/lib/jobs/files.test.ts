import { afterEach, expect, test, vi } from "vitest";
import { CoreError, type Backend, type CvView, type SavedCv } from "$lib/backend";
import { FileStore } from "./files.svelte";

const view = (revision = "r1"): CvView => ({
  revision,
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

const rest = (): Promise<unknown> => Promise.resolve();

function store(saveCv: Backend["saveCv"]): FileStore {
  const files = new FileStore();
  // The store asks the core for nothing else.
  files.start({ saveCv } as unknown as Backend);
  return files;
}

afterEach(() => vi.restoreAllMocks());

test("a saved file is only a file of the CV that it was made from", async () => {
  const file: SavedCv = { revision: "r1", name: "Ana CV.pdf", difference: null };
  const files = store(() => Promise.resolve(file));
  await files.save("j1", "pdf", "Save", rest);
  // The page can make the same CV again, and it is still the one of the file.
  for (const one of [view(), view()]) {
    expect(files.of("j1", one)).toEqual({ is: "saved", job: "j1", file });
  }
  expect(files.of("j1", view("r2"))).toEqual({ is: "nothing" });
  expect(files.of("j2", view())).toEqual({ is: "nothing" });
});

test("a file waits for the last changes", async () => {
  const last = Promise.withResolvers<undefined>();
  const saveCv = vi.fn(() => Promise.resolve(null));
  const files = store(saveCv);
  const saved = files.save("j1", "pdf", "Save", () => last.promise);
  expect(files.of("j1", view())).toEqual({ is: "saving" });
  expect(saveCv).not.toHaveBeenCalled();
  last.resolve(undefined);
  await saved;
  expect(saveCv).toHaveBeenCalledTimes(1);
});

test("a dialog that closes without a place says nothing", async () => {
  const files = store(() => Promise.resolve(null));
  await files.save("j1", "pdf", "Save", rest);
  expect(files.of("j1", view())).toEqual({ is: "nothing" });
});

test("only one dialog is open at a time", async () => {
  const { promise, resolve } = Promise.withResolvers<null>();
  const saveCv = vi.fn(() => promise);
  const files = store(saveCv);
  const first = files.save("j1", "pdf", "Save", rest);
  await files.save("j1", "docx", "Save", rest);
  expect(files.of("j1", view())).toEqual({ is: "saving" });
  resolve(null);
  await first;
  expect(saveCv).toHaveBeenCalledTimes(1);
});

test("a failure of the place is not one of the file, and it stays until the next try", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const place = store(() => Promise.reject(new CoreError({ kind: "save" })));
  await place.save("j1", "pdf", "Save", rest);
  expect(place.of("j1", view())).toEqual({ is: "unsaved", job: "j1" });
  expect(place.of("j1", view("r2")).is).toBe("unsaved");
  expect(place.of("j2", view()).is).toBe("nothing");
  const made = store(() => Promise.reject(new CoreError({ kind: "document" })));
  await made.save("j1", "pdf", "Save", rest);
  expect(made.of("j1", view()).is).toBe("unmade");
});
