import { afterEach, expect, test, vi } from "vitest";
import { CoreError, type Backend, type SavedCv } from "$lib/backend";
import { FileStore, type Paper } from "./files.svelte";

const cv = (job = "j1"): Paper => ({ job, is: "cv" });

const rest = (): Promise<boolean> => Promise.resolve(true);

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
  await files.save(cv(), "pdf", "Save", rest);
  expect(files.of(cv(), "r1")).toEqual({ is: "saved", paper: cv(), file });
  expect(files.of({ job: "j1", is: "letter" }, "r1")).toEqual({ is: "nothing" });
  expect(files.of(cv(), "r2")).toEqual({ is: "nothing" });
  expect(files.of(cv("j2"), "r1")).toEqual({ is: "nothing" });
});

test("no file is made without the last changes", async () => {
  const saveCv = vi.fn(() => Promise.resolve(null));
  const files = store(saveCv);
  await files.save(cv(), "pdf", "Save", () => Promise.resolve(false));
  expect(files.of(cv(), "r1").is).toBe("behind");
  expect(saveCv).not.toHaveBeenCalled();
});

test("a file waits for the last changes", async () => {
  const last = Promise.withResolvers<boolean>();
  const saveCv = vi.fn(() => Promise.resolve(null));
  const files = store(saveCv);
  const saved = files.save(cv(), "pdf", "Save", () => last.promise);
  expect(files.of(cv(), "r1")).toEqual({ is: "saving" });
  expect(saveCv).not.toHaveBeenCalled();
  last.resolve(true);
  await saved;
  expect(saveCv).toHaveBeenCalledTimes(1);
});

test("a dialog that closes without a place says nothing", async () => {
  const files = store(() => Promise.resolve(null));
  await files.save(cv(), "pdf", "Save", rest);
  expect(files.of(cv(), "r1")).toEqual({ is: "nothing" });
});

test("only one dialog is open at a time", async () => {
  const { promise, resolve } = Promise.withResolvers<null>();
  const saveCv = vi.fn(() => promise);
  const files = store(saveCv);
  const first = files.save(cv(), "pdf", "Save", rest);
  await files.save(cv(), "docx", "Save", rest);
  expect(files.of(cv(), "r1")).toEqual({ is: "saving" });
  resolve(null);
  await first;
  expect(saveCv).toHaveBeenCalledTimes(1);
});

test("a failure of the place is not one of the file, and it stays until the next try", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const place = store(() => Promise.reject(new CoreError({ kind: "save" })));
  await place.save(cv(), "pdf", "Save", rest);
  expect(place.of(cv(), "r1")).toEqual({ is: "unsaved", paper: cv() });
  expect(place.of(cv(), "r2").is).toBe("unsaved");
  expect(place.of(cv("j2"), "r1").is).toBe("nothing");
  const made = store(() => Promise.reject(new CoreError({ kind: "document" })));
  await made.save(cv(), "pdf", "Save", rest);
  expect(made.of(cv(), "r1").is).toBe("unmade");
});
