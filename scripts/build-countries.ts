/**
 * Makes the list of the countries where each company had open jobs, from the notes of
 * `cargo run -p lg-sources --example countries`. It asks nothing from any site, and it keeps no job.
 *
 * Use: `node scripts/build-countries.ts <day of the notes, such as 2026-12-26> <file of notes>...`
 */
import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";

const DATA = path.join(import.meta.dirname, "../crates/lg-sources/data");
const LIST = path.join(DATA, "countries.tsv");
const COUNTRIES = /^[A-Z]{2}(?: [A-Z]{2})*$/u;
/** How the notes end when the site gave its jobs. `part` means that the company has more jobs than the first ones. */
const GOOD_ENDS: readonly string[] = ["all", "part"];

const [day, ...files] = process.argv.slice(2);
if (day === undefined || !/^\d{4}-\d{2}-\d{2}$/u.test(day) || files.length === 0)
  throw new Error("Give the day of the notes and at least one file.");

/** The boards of the list of companies, as `system/place/board`. A note of any other board has no use. */
const known = new Set<string>();
let part = "";
for (const line of (await readFile(path.join(DATA, "companies.tsv"), "utf8")).split("\n")) {
  if (line.startsWith("# ")) part = line.slice(2).replace(" ", "/");
  else if (line !== "") known.add(`${part}/${line.split("\t", 1).join("")}`);
}

const parts = new Map<string, string[]>();
let left = 0;
for (const file of files) {
  for (const line of (await readFile(file, "utf8")).split("\n")) {
    if (line === "") continue;
    const [key = "", countries = "", end = ""] = line.split("\t");
    if (!known.has(key) || !COUNTRIES.test(countries) || !GOOD_ENDS.includes(end)) {
      left += 1;
      continue;
    }
    const [system = "", place = "", board = ""] = key.split("/");
    const title = `# ${system} ${place}`;
    parts.set(title, [...(parts.get(title) ?? []), `${board}\t${countries}`]);
  }
}
const lines = [...parts].sort().flatMap(([title, boards]) => [title, ...boards.sort()]);
await writeFile(LIST, `${[`## ${day}`, ...lines].join("\n")}\n`);
console.log(`${String(lines.length - parts.size)} companies with a country, ${String(left)} left out`);
