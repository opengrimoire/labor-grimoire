import type { PageJob } from "../messages";
import { readPosting } from "./posting";
import { drawnText, oneLine, plainText } from "./text";

/** Letters of a text that can be a whole posting. Less is a title or a message of the page. */
const ENOUGH = 300;
/** Parts of the page that can hold the posting. More is a list. */
const MOST_PARTS = 20;
/** The longest title. It matches `LONGEST_FIELD` in `lg-jobs`. */
const LONGEST_TITLE = 300;

/** The part of the page with the job, or the whole page when no part has enough text. */
function mainText(): string {
  for (const parts of ['[itemtype$="/JobPosting"]', "main, [role=main], article"]) {
    const texts = [...document.querySelectorAll(parts)].slice(0, MOST_PARTS).map((part) => drawnText(part));
    const longest = texts.reduce((best, text) => (text.length > best.length ? text : best), "");
    if (longest.length >= ENOUGH) return longest;
  }
  return drawnText(document.body);
}

/** Letters and numbers only, to compare two texts that a page writes in two ways. */
const letters = (text: string): string =>
  text
    .normalize("NFKD")
    .replaceAll(/[^\p{L}\p{N}]/gu, "")
    .toLowerCase();

/** The first title of the page that a person sees. */
function headingOf(): string {
  const titles = [...document.querySelectorAll("h1")]
    .slice(0, MOST_PARTS)
    .map((title) => oneLine(drawnText(title)));
  const title = titles.find((text) => text !== "") ?? "";
  return title.length > LONGEST_TITLE ? "" : title;
}

/**
 * Reads the job of the page. The data for search engines is better than the text, but only when it speaks about the
 * job that the person sees: a page that changes without a new load can still have the data of another one.
 */
export function readJob(): PageJob {
  const text = mainText();
  const heading = headingOf();
  const scripts = [...document.querySelectorAll('script[type="application/ld+json"]')];
  const posting = readPosting(
    scripts.map((script) => script.textContent),
    document.documentElement.lang,
  );
  const title = letters(posting?.title ?? "");
  const isSeen = title !== "" && (letters(text).includes(title) || letters(heading).includes(title));
  if (!posting || !isSeen) {
    return { title: heading, company: "", place: "", salary: "", contract: "", posted: "", text };
  }
  const { description, ...fields } = posting;
  const whole = plainText(description);
  // Some pages only have the start of the posting in their data.
  return { ...fields, text: whole.length >= ENOUGH && whole.length * 2 >= text.length ? whole : text };
}
