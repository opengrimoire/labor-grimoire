import { expect, it } from "vitest";
import { linksOf, shownLink } from "./link";

it("a text with only links gives each of them once", () => {
  expect(linksOf(" www.example.com/vacante \r\n")).toEqual(["www.example.com/vacante"]);
  expect(linksOf("HTTP://EXAMPLE.COM")).toEqual(["HTTP://EXAMPLE.COM"]);
  expect(linksOf("https://example.com/1?a=b\n\nhttps://example.com/2\nhttps://example.com/1?a=b")).toEqual([
    "https://example.com/1?a=b",
    "https://example.com/2",
  ]);
});

it("the text of a job is no link, also when it has one", () => {
  for (const text of [
    "",
    " \n",
    "Cajera en Puebla",
    "https://example.com/12\nCajera",
    "Cajera: https://example.com/12",
  ]) {
    expect(linksOf(text)).toEqual([]);
  }
});

it("a link shows without the start that all of them have", () => {
  expect(shownLink("https://example.com/")).toBe("example.com");
  expect(shownLink("www.example.com/vacante/7")).toBe("www.example.com/vacante/7");
});
