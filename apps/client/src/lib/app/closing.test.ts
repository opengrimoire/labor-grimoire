import { expect, test } from "vitest";
import type { Backend } from "$lib/backend";
import { closeWhenStored } from "./closing";

test("the window closes after the person leaves the field and everything is stored", async () => {
  const seen: string[] = [];
  const closing = Promise.withResolvers<undefined>();
  const stored = Promise.withResolvers<undefined>();
  const backend = {
    closing: () => closing.promise,
    closeWindow: () => {
      seen.push("closed");
      return Promise.resolve();
    },
  } as unknown as Backend;
  const field = document.body.appendChild(document.createElement("input"));
  field.addEventListener("blur", () => seen.push("left"));
  field.focus();
  const end = closeWhenStored(backend, [
    {
      rest: async () => {
        seen.push("waits");
        await stored.promise;
        seen.push("stored");
      },
    },
  ]);
  expect(seen).toEqual([]);
  closing.resolve(undefined);
  await Promise.resolve();
  await Promise.resolve();
  expect(seen).toEqual(["left", "waits"]);
  stored.resolve(undefined);
  await end;
  expect(seen).toEqual(["left", "waits", "stored", "closed"]);
  field.remove();
});
