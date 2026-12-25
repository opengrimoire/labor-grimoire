import { expect, it } from "vitest";
import { isOnlyLink } from "./link";

it("an address alone is not the text of a job", () => {
  for (const text of [
    "https://example.com/jobs/12?ref=a",
    " www.example.com/vacante \n",
    "HTTP://EXAMPLE.COM",
  ]) {
    expect(isOnlyLink(text)).toBe(true);
  }
  for (const text of [
    "",
    "Cajera en Puebla",
    "https://example.com/12\nCajera",
    "Cajera: https://example.com/12",
  ]) {
    expect(isOnlyLink(text)).toBe(false);
  }
});
