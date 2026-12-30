import { expect, test } from "vitest";
import { partsOf } from "$lib/ui/parts";
import { wordsGone } from "./diff";

const marked = (parts: readonly { text: string; isMarked: boolean }[]): string =>
  parts.map(({ text, isMarked }) => (isMarked ? `[${text}]` : text)).join("");

test("the old text shows the words that go away", () => {
  expect(marked(wordsGone("Sold bread in a shop", "Sold fresh bread in a bakery"))).toBe(
    "Sold bread in a [shop]",
  );
  expect(marked(wordsGone("I did the accounts", "Kept the accounts"))).toBe("[I did ]the accounts");
});

test("the same words and other words have nothing in between", () => {
  expect(marked(wordsGone("Kept the accounts", "kept the accounts"))).toBe("Kept the accounts");
  expect(marked(wordsGone("Uno dos", "One two"))).toBe("[Uno dos]");
  expect(wordsGone("", "One two")).toEqual([]);
  expect(marked(wordsGone("Uno dos", ""))).toBe("[Uno dos]");
});

test("a text is cut where its marks are", () => {
  const text = "Led a team of 12";
  expect(
    marked(
      partsOf(text, [
        { start: 14, end: 16 },
        { start: 0, end: 3 },
      ]),
    ),
  ).toBe("[Led] a team of [12]");
  expect(marked(partsOf(text, []))).toBe(text);
});

test("marks that overlap or end after the text break nothing", () => {
  const places = [
    { start: 0, end: 5 },
    { start: 3, end: 7 },
    { start: 9, end: 40 },
  ];
  const parts = partsOf("Led a team of", places);
  expect(parts.map(({ text }) => text).join("")).toBe("Led a team of");
  expect(marked(parts)).toBe("[Led a][ t]ea[m of]");
});
