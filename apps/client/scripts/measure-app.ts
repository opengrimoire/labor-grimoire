import { readdir, readFile, readlink } from "node:fs/promises";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import {
  CONTROL,
  DROP,
  ENTER,
  FREE,
  HEADING,
  BACK,
  JOBS,
  PAINTED,
  patiently,
  text,
  visit,
  withDriver,
  type Visit,
} from "./driver.ts";

/**
 * Measures what the real app promises as a whole, on Linux: the start until the first page can be used, the memory of
 * all its processes after some work, and the processor while nobody touches it. It fails over a limit.
 *
 * Usage: `node measure-app.ts <app>`, with an app that was built for release.
 */
/** Milliseconds from the request to start the app to a page that can be used, with the work of the driver. */
const LONGEST_WAIT = 2_000;
/**
 * Megabytes of the app and of the processes of its web view. A page that two of them share counts once. The virtual
 * display has no graphics card, so the drawing in software counts too. This guards against growth: the goal of 300 MB
 * is for a real desktop.
 */
const MOST_MEMORY = 600;
/** The percentage of one processor that the app can use while it waits. */
const MOST_IDLE = 1;
/** How long nobody touches the app: first until it is quiet, and then to measure. */
const [QUIET, IDLE] = [5_000, 20_000];
/** Parts of a second in the times of the system. Linux gives all programs this number. */
const TICKS = 100;

const CV = `Nora Quintana
nora@example.org

EXPERIENCIA
Cajera, Tienda Roble, 2018 - 2021
• Cobré a 200 clientes al día
• Cerré la caja cada noche
Encargada de turno, Mercado Olmo, 2021 - 2025
• Coordiné a seis personas
`;
const TITLES = [
  "Cajera",
  "Encargada de tienda",
  "Supervisora de cajas",
  "Auxiliar de ventas",
  "Recepcionista",
];

interface Process {
  readonly id: string;
  readonly parent: string;
}

/** The processes that run now. One that ends meanwhile is left out. */
async function processes(): Promise<readonly Process[]> {
  const ids = (await readdir("/proc")).filter((name) => /^\d+$/u.test(name));
  const all = await Promise.all(
    ids.map(async (id) => {
      const status = await readFile(`/proc/${id}/status`, "utf8").catch(() => "");
      const parent = /^PPid:\s+(\d+)$/mu.exec(status)?.[1];
      return parent === undefined ? [] : [{ id, parent }];
    }),
  );
  return all.flat();
}

/** The process of the app and the ones that it started. */
async function family(app: string): Promise<readonly string[]> {
  const all = await processes();
  const own = await Promise.all(
    all.map(async ({ id }) => ((await readlink(`/proc/${id}/exe`).catch(() => "")) === app ? [id] : [])),
  );
  const found = new Set(own.flat());
  if (found.size === 0) throw new Error("the app does not run");
  for (let before = 0; before < found.size;) {
    before = found.size;
    for (const { id, parent } of all) if (found.has(parent)) found.add(id);
  }
  return [...found];
}

/** The memory of these processes in megabytes. */
async function memory(ids: readonly string[]): Promise<number> {
  const all = await Promise.all(
    ids.map(async (id) => {
      const [name, sizes] = await Promise.all([
        readFile(`/proc/${id}/comm`, "utf8"),
        readFile(`/proc/${id}/smaps_rollup`, "utf8"),
      ]);
      const size = Number(/^Pss:\s+(\d+) kB$/mu.exec(sizes)?.[1]) / 1024;
      console.log(`      ${name.trim()}: ${size.toFixed(0)} MB`);
      return size;
    }),
  );
  return all.reduce((sum, size) => sum + size, 0);
}

/** The seconds of a processor that these processes used since they started. */
async function used(ids: readonly string[]): Promise<number> {
  const all = await Promise.all(
    ids.map(async (id) => {
      const status = await readFile(`/proc/${id}/stat`, "utf8");
      // The name of the program is in parentheses, and it can have spaces. The times are the fields 14 and 15.
      const fields = status.slice(status.lastIndexOf(")") + 2).split(" ");
      return (Number(fields[11]) + Number(fields[12])) / TICKS;
    }),
  );
  return all.reduce((sum, seconds) => sum + seconds, 0);
}

/** Prints a result with its limit, and makes the program fail when it is over it. */
function check(what: string, found: number, limit: number, unit: string): void {
  // A missing number is a failure too.
  const isGood = found <= limit;
  if (!isGood) process.exitCode = 1;
  console.log(
    `${isGood ? "pass" : "OVER"}  ${what}: ${found.toFixed(unit === "%" ? 2 : 0)} ${unit} (limit ${String(limit)})`,
  );
}

/** Brings a CV in, pastes some jobs and opens the page and the answers of each one. */
async function work({ find, ask }: Visit): Promise<void> {
  await ask("POST", "/execute/sync", { script: DROP, args: [CV] });
  await patiently(() => find("[data-ink=contact-name]"));
  await ask("POST", `${await find(JOBS)}/click`, {});
  for (const [index, title] of TITLES.entries()) {
    const place = await patiently(() => find("main textarea"));
    const posting = [title, "Requisitos:", "- Experiencia en caja", "- Coordinar personas"].join(ENTER);
    await ask("POST", `${place}/value`, { text: `${posting}${CONTROL}ax${FREE}` });
    await ask("POST", `${await find(HEADING)}/value`, { text: `${CONTROL}v${FREE}` });
    // The list already has the jobs before this one, so wait for its own row. The newest is the first.
    await patiently(() => find(`[role=grid] tbody tr:nth-child(${String(index + 1)})`));
    await ask("POST", `${await find("[role=grid] tbody tr td:nth-child(2)")}/click`, {});
    await patiently(() => find("[data-page] img"));
    await ask("POST", "/execute/async", { script: PAINTED, args: [] });
    await ask("POST", `${await find(BACK)}/click`, {});
  }
  const rows = await ask("POST", "/execute/sync", {
    script: `return String(document.querySelectorAll("[role=grid] tbody tr").length);`,
    args: [],
  });
  if (text(rows) !== String(TITLES.length)) throw new Error(`the list has ${text(rows)} jobs`);
}

const [given] = process.argv.slice(2);
if (given === undefined) throw new Error("the path of the app is missing");
const app = path.resolve(given);
await withDriver(async () => {
  for (const what of ["start with an empty home", "start with a person and jobs"]) {
    const before = performance.now();
    await visit(app, async (open) => {
      await patiently(() => open.find("[role=tab], textarea"), 20);
      check(what, performance.now() - before, LONGEST_WAIT, "ms");
      if (what.endsWith("jobs")) return;
      await work(open);
      await wait(QUIET);
      const ids = await family(app);
      check("memory after 5 jobs", await memory(ids), MOST_MEMORY, "MB");
      const start = await used(ids);
      await wait(IDLE);
      check(
        "processor while nobody touches the app",
        (((await used(ids)) - start) / (IDLE / 1000)) * 100,
        MOST_IDLE,
        "%",
      );
    });
  }
});
