import { expect, test } from "vitest";
import { shortcutOf } from "./keys";

const press = (key: string, more: Partial<KeyboardEvent> = {}): Parameters<typeof shortcutOf>[0] => ({
  key,
  code: "",
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  metaKey: false,
  ...more,
});

test("the keys of a shortcut say what it does", () => {
  expect(shortcutOf(press("t", { ctrlKey: true }))?.name).toBe("newTab");
  expect(shortcutOf(press("T", { ctrlKey: true, shiftKey: true }))?.name).toBe("reopenTab");
  expect(shortcutOf(press("Tab", { ctrlKey: true, shiftKey: true }))?.name).toBe("previousTab");
  expect(shortcutOf(press("PageDown", { ctrlKey: true }))?.name).toBe("nextTab");
  expect(shortcutOf(press("F6"))?.name).toBe("goTo");
});

test("a digit is a position also when the keyboard gives another sign", () => {
  expect(shortcutOf(press("¡", { altKey: true, code: "Digit3" }))).toEqual({ name: "tabAt", at: 2 });
  expect(shortcutOf(press("9", { altKey: true, code: "Digit9" }))?.name).toBe("lastTab");
});

test("other keys do nothing", () => {
  expect(shortcutOf(press("t"))).toBeUndefined();
  expect(shortcutOf(press("t", { ctrlKey: true, altKey: true }))).toBeUndefined();
});
