import { once } from "node:events";
import { access, constants, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { SHAPES } from "../src/lib/ui/lucide/shapes.ts";
import {
  CACHE,
  CONTROL,
  DROP,
  ENTER,
  FREE,
  HEADING,
  JOBS,
  LONGEST_START,
  PAINTED,
  field,
  patiently,
  photograph,
  start,
  text,
  visit,
  withDriver,
  type Visit,
} from "./driver.ts";

/**
 * Operates the real app on a virtual display: a CV that is dropped on the window, one typed text that is still there
 * after the app ends at once, a job that is pasted with the keyboard and the page of its CV, a second start while the
 * app is open, an answer that the clipboard takes to another field, a change of the language, the extension with its
 * registration in an invented Chrome, and a screenshot.
 *
 * Usage: `node drive-app.ts <app> [output.png]`. It needs `xvfb-run`, and the WebKit driver of the installed
 * WebKitGTK in `WEBKIT_DRIVER`. The app starts from an empty home.
 */
/** Time to store the last text. The end of a visit kills the app, and nothing can finish then. */
const SETTLED = 500;
const TYPED = "Áé ñandú, 2 años de caja";
const COMPANY = "Tienda Roble";
const CV = `EXPERIENCIA\nCajera, ${COMPANY}, 2018 - 2021\n• Cobré a 200 clientes al día\n`;
/** The field with the name of the person, which is on the page of the profile and not on the first one. */
const NAME = "[data-ink=contact-name]";
const ORGANIZATION = "[data-ink$=-organization]";
/** The field with the title of the job. */
const TITLE = "[data-ink=job-title]";
const POSTING = ["Cajera", "Requisitos:", "- Experiencia en caja"] as const;
/** Tells the size of the page of a CV that the app could draw, or nothing. */
const DRAWN = `
  const image = document.querySelector("[data-page] img");
  return image && image.complete ? String(image.naturalWidth > 0 && image.clientWidth > 0) : "no image";`;

/** Opens the answers of the job, with the choice of that name in the switch that the window shows. */
const ANSWERS = `
  const choices = [...document.querySelectorAll("[role=group] > button[aria-pressed]")];
  choices.find((one) => one.checkVisibility({ visibilityProperty: true }) && one.textContent.trim() === "Answers").click();`;
/** The line with the address of the form, which is the first one, and its field. */
const APPLY = "[data-question]";
/** An answer that is ready, which is one with a button to copy it. */
const COPY = "[role=group] li [data-question] > button";
const COPIED = `return document.querySelector("${COPY}").parentElement.querySelector("button > span:last-child").textContent;`;

/** The folder that Chrome makes for its person, inside the home, and a file that it writes there when it starts. */
const CHROME = ".config/google-chrome";
const STARTED = "Local State";
/** The button that opens the settings, the Spanish of its second row, and its part about the extension. */
const SETTINGS = "header button[aria-haspopup=dialog]";
const SPANISH = "dialog[open] section > div:last-child > :nth-child(2) button:first-of-type";
const EXTENSION = "dialog[open] nav button:nth-of-type(3)";
/** The button that connects the browsers, and the folder that the person loads in one, which is the last step. */
const CONNECT = "dialog[open] section > div:last-child button";
const FOLDER = "dialog[open] section ol > li:last-child code";

function expectSame(what: string, found: string, expected: string): void {
  if (found !== expected) throw new Error(`${what}: found "${found}" and not "${expected}"`);
  console.log(`${what}: ${found}`);
}

/** Connects the invented Chrome of this home, and reads what a real one would read. */
async function connect(home: string, { find, ask }: Visit): Promise<void> {
  await ask("POST", `${await patiently(() => find(CONNECT))}/click`, {});
  const folder = text(await ask("GET", `${await patiently(() => find(FOLDER))}/text`));
  await access(path.join(folder, "manifest.json"));
  const hosts = path.join(home, CHROME, "NativeMessagingHosts");
  const [registration, ...others] = await readdir(hosts);
  if (registration === undefined || others.length > 0)
    throw new Error("Chrome does not have one registration");
  const host: unknown = JSON.parse(await readFile(path.join(hosts, registration), "utf8"));
  const program = text(field(host, "path"));
  await access(program, constants.X_OK);
  // The name starts with the digest of the program.
  expectSame("program that Chrome starts", path.basename(program).replace(/^[0-9a-f]+-/u, ""), "labor-host");
}

async function drive(home: string, app: string, output: string): Promise<void> {
  await visit(app, async ({ find, ask }) => {
    await patiently(() => find("textarea"));
    await ask("POST", "/execute/sync", { script: DROP, args: [CV] });
    const name = await patiently(() => find(NAME));
    await ask("POST", `${name}/click`, {});
    await ask("POST", `${name}/value`, { text: TYPED });
    await wait(SETTLED);
  });
  await visit(app, async ({ find, ask }) => {
    const name = await patiently(() => find(NAME));
    expectSame("typed text after a restart", text(await ask("GET", `${name}/property/value`)), TYPED);
    const company = await ask("GET", `${await find(ORGANIZATION)}/property/value`);
    expectSame("company of a dropped CV after a restart", text(company), COMPANY);
    await startAgain(home, app);
    await ask("POST", `${await find(JOBS)}/click`, {});
    const field = await patiently(() => find("main textarea"));
    // The text goes to the clipboard and back, and nothing has the focus when it is pasted.
    await ask("POST", `${field}/value`, { text: `${POSTING.join(ENTER)}${CONTROL}ax${FREE}` });
    await ask("POST", `${await find(HEADING)}/value`, { text: `${CONTROL}v${FREE}` });
    await ask("POST", `${await patiently(() => find("[role=grid] tbody tr td:nth-child(2)"))}/click`, {});
    const title = await ask("GET", `${await patiently(() => find(TITLE))}/property/value`);
    expectSame("title of a pasted job", text(title), POSTING[0]);
    await patiently(() => find("[data-page] img"));
    expectSame(
      "page of the CV is drawn",
      text(await ask("POST", "/execute/sync", { script: DRAWN, args: [] })),
      "true",
    );
    await ask("POST", "/execute/async", { script: PAINTED, args: [] });
    await photograph(ask, output.replace(/\.png$/u, "-job.png"));
    await ask("POST", "/execute/sync", { script: ANSWERS, args: [] });
    await ask("POST", `${await patiently(() => find(COPY))}/click`, {});
    const answer = text(await ask("POST", "/execute/sync", { script: COPIED, args: [] }));
    await patiently(() => find(`${COPY} path[d="${SHAPES.check}"]`));
    await ask("POST", `${await find(`${APPLY} button`)}/click`, {});
    const address = await patiently(() => find(`${APPLY} input`));
    await ask("POST", `${address}/value`, { text: `${CONTROL}v${FREE}` });
    expectSame("copied answer in another field", text(await ask("GET", `${address}/property/value`)), answer);
    await photograph(ask, output.replace(/\.png$/u, "-answers.png"));
    for (const target of [SETTINGS, SPANISH]) {
      await ask("POST", `${await patiently(() => find(target))}/click`, {});
    }
    const language = await ask("GET", `${await find("html")}/attribute/lang`);
    expectSame("language after a click", text(language), "es");
    await ask("POST", `${await find(EXTENSION)}/click`, {});
    await connect(home, { find, ask });
    await ask("POST", "/execute/async", { script: PAINTED, args: [] });
    await photograph(ask, output);
  });
}

/** Starts the app while it is open. The second one has to end by itself. */
async function startAgain(home: string, app: string): Promise<void> {
  const second = start(home, app);
  const end = new AbortController();
  const code = await Promise.race([
    once(second, "exit").then(([code]: unknown[]) => String(code)),
    wait(LONGEST_START, "still open", { signal: end.signal }),
  ]);
  end.abort();
  if (second.pid !== undefined && code === "still open") process.kill(-second.pid);
  expectSame("exit code of a second start", code, "0");
}

const [app, output = path.join(CACHE, "shots/app.png")] = process.argv.slice(2);
if (app === undefined) throw new Error("the path of the app is missing");
await withDriver(async (home) => {
  await mkdir(path.join(home, CHROME), { recursive: true });
  await writeFile(path.join(home, CHROME, STARTED), "{}");
  await drive(home, path.resolve(app), output);
});
