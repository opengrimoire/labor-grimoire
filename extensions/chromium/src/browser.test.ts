import { expect, test } from "vitest";
import { browserOf } from "./browser";

const NOTHING = { brand: "Not_A Brand", version: "8" };
const CHROMIUM = { brand: "Chromium", version: "161" };

test.each([
  ["chrome", [NOTHING, CHROMIUM, { brand: "Google Chrome", version: "161" }]],
  ["brave", [{ brand: "Brave", version: "161" }, NOTHING, CHROMIUM]],
  ["edge", [CHROMIUM, { brand: "Microsoft Edge", version: "161" }, NOTHING]],
  ["chromium", [CHROMIUM, NOTHING]],
  [null, [CHROMIUM, NOTHING, { brand: "Opera", version: "120" }]],
])("a browser is %s by the names that it gives", (browser, brands) => {
  expect(browserOf({ brands })).toBe(browser);
});

test("a browser that does not say its name has none", () => {
  for (const data of [undefined, null, "Chromium", {}, { brands: "Chromium" }, { brands: [null, 3, {}] }]) {
    expect(browserOf(data)).toBeNull();
  }
});
