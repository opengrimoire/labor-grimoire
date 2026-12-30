import { beforeEach, expect, test, vi } from "vitest";
import { CoreError, type Backend, type Left } from "$lib/backend";
import { Everything } from "./everything.svelte";

const seen: string[] = [];
let left: readonly Left[] = [];
let saved: () => Promise<string | null>;

const backend = {
  saveBackup: () => saved(),
  chooseBackup: () => Promise.resolve({ name: "Ana Torres", jobs: 3 }),
  leaveBackup: () => {
    seen.push("forgotten");
    return Promise.resolve();
  },
  restore: () => {
    seen.push("restored");
    return Promise.resolve();
  },
  deleteEverything: () => {
    seen.push("deleted");
    return Promise.resolve(left);
  },
} as unknown as Backend;

function begin(isStored = true): Everything {
  const everything = new Everything();
  const store = {
    rest: () => {
      seen.push("waited");
      return Promise.resolve(isStored);
    },
  };
  everything.start(backend, [store], () => seen.push("loaded"));
  return everything;
}

beforeEach(() => {
  seen.length = 0;
  left = [];
  saved = () => Promise.resolve("backup.sqlite");
});

test("a backup has the last changes, and does not start without them", async () => {
  const everything = begin();
  await everything.save("Save");
  expect(everything.state).toEqual({ is: "saved", name: "backup.sqlite" });
  expect(seen).toEqual(["waited"]);

  const behind = begin(false);
  await behind.save("Save");
  expect(behind.state).toEqual({ is: "failed", work: "save", why: "unsaved" });
});

test("a closed window of the system is not a failure, and a full disk is one", async () => {
  const everything = begin();
  saved = () => Promise.resolve(null);
  await everything.save("Save");
  expect(everything.state).toEqual({ is: "idle" });

  vi.spyOn(console, "error").mockImplementation(() => undefined);
  saved = () => Promise.reject(new CoreError({ kind: "save" }));
  await everything.save("Save");
  expect(everything.state).toEqual({ is: "failed", work: "save", why: "unwritten" });
});

test("a backup takes the place of everything only after the person says so", async () => {
  const everything = begin();
  await everything.choose("Restore");
  expect(everything.state).toMatchObject({ is: "chosen", backup: { name: "Ana Torres", jobs: 3 } });
  await everything.leave();
  expect(everything.state).toEqual({ is: "idle" });
  expect(seen).toEqual(["forgotten"]);

  await everything.restore();
  expect(seen).toEqual(["forgotten"]);
  await everything.choose("Restore");
  await everything.restore();
  expect(seen).toEqual(["forgotten", "waited", "restored", "loaded"]);
});

test("everything goes away once, and the page says what is still there before it loads again", async () => {
  const everything = begin();
  await everything.deleteEverything();
  expect(seen).toEqual([]);

  everything.ask();
  left = ["key"];
  await Promise.all([everything.deleteEverything(), everything.deleteEverything()]);
  expect(everything.state).toEqual({ is: "left", parts: ["key"] });
  expect(seen).toEqual(["waited", "deleted"]);
  await everything.leave();
  expect(seen).toEqual(["waited", "deleted", "loaded"]);
});
