/**
 * Makes the list of companies that the app can follow, from a local copy of the registry of boards of career-ops
 * (CC BY 4.0). It asks nothing from any site.
 *
 * Use: `node scripts/build-companies.ts <folder "employers/boards" of the registry>`
 */
import { readFile, readdir, writeFile } from "node:fs/promises";
import path from "node:path";

const LIST = path.join(import.meta.dirname, "../crates/lg-sources/data/companies.tsv");
/** The systems that the app can read, and how the registry names the region of the second place of each one. */
const SYSTEMS = [
  "ashby",
  "greenhouse",
  "lever",
  "personio",
  "recruitee",
  "smartrecruiters",
  "workable",
] as const;
const LONGEST_NAME = 120;

type System = (typeof SYSTEMS)[number];

interface Company {
  readonly place: "main" | "other";
  readonly board: string;
  readonly name: string;
}

/** A text of a line of the registry, on one line. */
function field(line: object, name: string): string {
  const value: unknown = Reflect.get(line, name);
  return typeof value === "string" ? value.replaceAll(/\s+/gu, " ").trim() : "";
}

/** Reads one line. Nothing when it has no board or no address of a known place. */
function companyOf(system: System, text: string): Company | undefined {
  const line: unknown = JSON.parse(text);
  if (typeof line !== "object" || line === null) return undefined;
  const board = field(line, "board");
  const name = field(line, "name");
  const address = field(line, "careers_url");
  if (board === "" || name === "" || name.length > LONGEST_NAME || !URL.canParse(address)) return undefined;
  const { hostname } = new URL(address);
  const isOther = system === "personio" ? hostname.endsWith(".com") : hostname.includes(".eu.");
  // The board as an address writes it, which is how the app keeps it.
  return { place: isOther ? "other" : "main", board: encodeURIComponent(decodeURIComponent(board)), name };
}

const compare = (one: string, other: string): number => (one < other ? -1 : Number(one > other));

async function read(system: System, folder: string): Promise<readonly Company[]> {
  const files = (await readdir(folder)).filter((file) => file.endsWith(".ndjson")).sort(compare);
  const found = new Map<string, Company>();
  for (const file of files) {
    const text = await readFile(path.join(folder, file), "utf8");
    for (const line of text.split("\n").filter((one) => one.trim() !== "")) {
      const company = companyOf(system, line);
      if (company) found.set(`${company.place} ${company.board}`, company);
    }
  }
  return [...found.values()].sort((one, other) => compare(one.board, other.board));
}

const [root] = process.argv.slice(2);
if (root === undefined) throw new Error("Give the folder `employers/boards` of the registry.");
const lines: string[] = [];
for (const system of SYSTEMS) {
  const companies = await read(system, path.join(root, system));
  for (const place of ["main", "other"] as const) {
    const here = companies.filter((company) => company.place === place);
    if (here.length === 0) continue;
    lines.push(`# ${system} ${place}`, ...here.map((company) => `${company.board}\t${company.name}`));
    console.log(`${system} ${place}: ${String(here.length)} companies`);
  }
}
await writeFile(LIST, `${lines.join("\n")}\n`);
console.log(`${LIST}: ${String(lines.join("\n").length)} letters`);
