import { spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { access, constants, mkdir, mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";

/**
 * Operates the real app on a virtual display: a CV that is dropped on the window, one typed text that is still there
 * after the app ends at once, a job that is pasted with the keyboard and the page of its CV, a second start while the
 * app is open, an answer that the clipboard takes to another field, a change of the language, the extension with its
 * registration in an invented Chrome, and a screenshot.
 *
 * Usage: `node drive-app.ts <app> [output.png]`. It needs `xvfb-run`, and the WebKit driver of the installed
 * WebKitGTK in `WEBKIT_DRIVER`. The app starts from an empty home.
 */
const CACHE = path.join(homedir(), ".cache/labor-grimoire");
const DRIVER = process.env["WEBKIT_DRIVER"] ?? path.join(CACHE, "tools/webdriver/usr/bin/WebKitWebDriver");
const PORT = 4488;
const ADDRESS = `http://127.0.0.1:${String(PORT)}`;
const LONGEST_START = 20_000;
/** The longest time for one answer of the driver. A command that hangs would stop everything without a reason. */
const LONGEST_ANSWER = 30_000;
/** Time to store the last text. The end of a visit kills the app, and nothing can finish then. */
const SETTLED = 500;
const TYPED = "Áé ñandú, 2 años de caja";
const COMPANY = "Tienda Roble";
const CV = `EXPERIENCIA\nCajera, ${COMPANY}, 2018 - 2021\n• Cobré a 200 clientes al día\n`;
/** The field with the name of the person, which is on the page of the profile and not on the first one. */
const NAME = "[data-ink=contact-name]";
const ORGANIZATION = "[data-ink$=-organization]";
/** The page of the jobs, which is the second one of the navigation. */
const JOBS = "nav > button:nth-of-type(2)";
/** The field with the title of the job. */
const TITLE = "[data-ink=job-title]";
const POSTING = ["Cajera", "Requisitos:", "- Experiencia en caja"] as const;
/** Keys as WebDriver writes them: control, enter, and the end of all the keys that are down. */
const [CONTROL, ENTER, FREE] = ["\uE009", "\uE007", "\uE000"];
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
/** The button that connects the browsers, and the folder that the person loads in one, which is the last step. */
const CONNECT = "section[aria-labelledby=extension-title] button";
const FOLDER = "section[aria-labelledby=extension-title] ol > li:last-child code";

/** Name of the field with the identifier of an element, as WebDriver defines it. */
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

/** Drops a file with this text on the window, as a file manager does. */
const DROP = `
  const files = new DataTransfer();
  files.items.add(new File([arguments[0]], "cv.txt"));
  document.body.dispatchEvent(new DragEvent("drop", { dataTransfer: files, bubbles: true, cancelable: true }));`;

/** Ends when the fonts are ready and the page was painted with them. Before that, a screenshot has an old page. */
const PAINTED = `
  const done = arguments[arguments.length - 1];
  document.fonts.ready.then(() => {
    requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(() => done(document.fonts.status), 500)));
  });`;

async function request(method: string, address: string, body?: unknown): Promise<unknown> {
  const response = await fetch(ADDRESS + address, {
    method,
    headers: { "content-type": "application/json" },
    signal: AbortSignal.timeout(LONGEST_ANSWER),
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  }).catch((cause: unknown) => {
    throw new Error(`${method} ${address}: no answer`, { cause });
  });
  const answer: unknown = await response.json();
  if (!response.ok) throw new Error(`${method} ${address}: ${JSON.stringify(answer).slice(0, 400)}`);
  return field(answer, "value");
}

function field(value: unknown, name: string): unknown {
  if (typeof value !== "object" || value === null || !(name in value)) throw new Error(`no field ${name}`);
  return new Map(Object.entries(value)).get(name);
}

function text(value: unknown): string {
  if (typeof value !== "string") throw new Error("the driver did not answer with a text");
  return value;
}

/** Repeats an action until it works or the time ends. */
async function patiently<T>(action: () => Promise<T>): Promise<T> {
  const end = Date.now() + LONGEST_START;
  for (;;) {
    try {
      return await action();
    } catch (error) {
      if (Date.now() > end) throw error;
      await wait(200);
    }
  }
}

function expectSame(what: string, found: string, expected: string): void {
  if (found !== expected) throw new Error(`${what}: found "${found}" and not "${expected}"`);
  console.log(`${what}: ${found}`);
}

/** What a visit can do with the open app. */
interface Visit {
  find: (selector: string) => Promise<string>;
  ask: (method: string, address: string, body?: unknown) => Promise<unknown>;
}

/** Opens the app, uses it and closes it, also when something fails. */
async function visit(app: string, use: (visit: Visit) => Promise<void>): Promise<void> {
  const session = await request("POST", "/session", {
    capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: app, args: [] } } },
  });
  const root = `/session/${text(field(session, "sessionId"))}`;
  const ask: Visit["ask"] = (method, address, body) => request(method, root + address, body);
  const find: Visit["find"] = async (selector) => {
    const found = await ask("POST", "/element", { using: "css selector", value: selector });
    return `/element/${text(field(found, ELEMENT))}`;
  };
  try {
    await use({ find, ask });
  } finally {
    await request("DELETE", root);
  }
}

/** Keeps what the window shows. */
async function photograph(ask: Visit["ask"], output: string): Promise<void> {
  await mkdir(path.dirname(output), { recursive: true });
  await writeFile(output, Buffer.from(text(await ask("GET", "/screenshot")), "base64"));
  console.log(output);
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
  await patiently(() => request("GET", "/status"));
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
    await ask("POST", `${await find("main")}/value`, { text: `${CONTROL}v${FREE}` });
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
    await patiently(() => find(`${COPY} path[d^="M3"]`));
    await ask("POST", `${await find(`${APPLY} button`)}/click`, {});
    const address = await patiently(() => find(`${APPLY} input`));
    await ask("POST", `${address}/value`, { text: `${CONTROL}v${FREE}` });
    expectSame("copied answer in another field", text(await ask("GET", `${address}/property/value`)), answer);
    await photograph(ask, output.replace(/\.png$/u, "-answers.png"));
    // Settings, the second choice, which is the language, and its first option.
    for (const target of ["nav div button", "main .grid > :nth-child(2) [role=combobox]", "[role=option]"]) {
      await ask("POST", `${await find(target)}/click`, {});
    }
    const language = await ask("GET", `${await find("html")}/attribute/lang`);
    expectSame("language after a click", text(language), "es");
    await connect(home, { find, ask });
    await ask("POST", "/execute/async", { script: PAINTED, args: [] });
    await photograph(ask, output);
  });
}

/** Runs a program on its own virtual display, in the home of this test. */
function start(home: string, program: string, input: readonly string[] = []): ChildProcess {
  return spawn("xvfb-run", ["-a", program, ...input], {
    stdio: "inherit",
    // The group makes it possible to stop the display and the program together.
    detached: true,
    env: {
      PATH: process.env["PATH"],
      LANG: "en_US.UTF-8",
      HOME: home,
      XDG_RUNTIME_DIR: home,
      TAURI_AUTOMATION: "true",
      TAURI_WEBVIEW_AUTOMATION: "true",
      // A virtual display has no graphics card and no desktop services.
      LIBGL_ALWAYS_SOFTWARE: "1",
      DBUS_SESSION_BUS_ADDRESS: "disabled:",
    },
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
const home = await mkdtemp(path.join(tmpdir(), "lg-drive-"));
await mkdir(path.join(home, CHROME), { recursive: true });
await writeFile(path.join(home, CHROME, STARTED), "{}");
const driver = start(home, DRIVER, ["--host=127.0.0.1", `--port=${String(PORT)}`]);
try {
  await drive(home, path.resolve(app), output);
} finally {
  if (driver.pid !== undefined) process.kill(-driver.pid);
  await rm(home, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
