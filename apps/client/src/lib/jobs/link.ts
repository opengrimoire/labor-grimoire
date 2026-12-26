import type { Texts } from "$lib/texts/en";
import type { LinkEnd } from "./reading.svelte";

const LINK = /^(?:https?:\/\/|www\.)\S+$/iu;

/** The links of a text that has nothing else, one in each line. Any other text has none. */
export function linksOf(text: string): readonly string[] {
  const lines = text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
  return lines.every((line) => LINK.test(line)) ? [...new Set(lines)] : [];
}

/** A link as a person reads it. The start is the same in all of them. */
export function shownLink(link: string): string {
  return link.replace(/^https?:\/\//iu, "").replace(/\/$/u, "");
}

/** What the page says about a link that did not become a new job. */
export function endText(t: Texts["jobs"]["links"], end: LinkEnd): string {
  return end.why === "forbidden" ? t.forbidden(end.site) : t.ends[end.why];
}
