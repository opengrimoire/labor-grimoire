/**
 * The real app on a virtual display, through the WebKit driver of the installed WebKitGTK. It needs `xvfb-run`, and the
 * driver in `WEBKIT_DRIVER`.
 */
import { spawn, type ChildProcess } from "node:child_process";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";

export const CACHE = path.join(homedir(), ".cache/labor-grimoire");
const DRIVER = process.env["WEBKIT_DRIVER"] ?? path.join(CACHE, "tools/webdriver/usr/bin/WebKitWebDriver");
const PORT = 4488;
const ADDRESS = `http://127.0.0.1:${String(PORT)}`;
export const LONGEST_START = 20_000;
/** The tab of the jobs, which is the second one at the start. */
export const JOBS = "[role=tablist] > :nth-child(2) [role=tab]";
/** The way back from a job to the list, which is the first button of its page. */
export const BACK = "main button";
/** Something of a page that takes the focus and no text. */
export const HEADING = "main h1";
/** How the window was when a visit failed. */
const FAILURE = path.join(CACHE, "shots/failure.png");
/** The longest time for one answer of the driver. A command that hangs would stop everything without a reason. */
const LONGEST_ANSWER = 30_000;
/** Keys as WebDriver writes them: control, enter, and the end of all the keys that are down. */
export const [CONTROL, ENTER, FREE] = ["\uE009", "\uE007", "\uE000"];

/** Name of the field with the identifier of an element, as WebDriver defines it. */
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

/** Drops a file with this text on the window, as a file manager does. */
export const DROP = `
  const files = new DataTransfer();
  files.items.add(new File([arguments[0]], "cv.txt"));
  document.body.dispatchEvent(new DragEvent("drop", { dataTransfer: files, bubbles: true, cancelable: true }));`;

/** Ends when the fonts are ready and the page was painted with them. Before that, a screenshot has an old page. */
export const PAINTED = `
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

export function field(value: unknown, name: string): unknown {
  if (typeof value !== "object" || value === null || !(name in value)) throw new Error(`no field ${name}`);
  return new Map(Object.entries(value)).get(name);
}

export function text(value: unknown): string {
  if (typeof value !== "string") throw new Error("the driver did not answer with a text");
  return value;
}

/** Repeats an action until it works or the time ends, with a rest between two tries. */
export async function patiently<T>(action: () => Promise<T>, rest = 200): Promise<T> {
  const end = Date.now() + LONGEST_START;
  for (;;) {
    try {
      return await action();
    } catch (error) {
      if (Date.now() > end) throw error;
      await wait(rest);
    }
  }
}

/** What a visit can do with the open app. */
export interface Visit {
  find: (selector: string) => Promise<string>;
  ask: (method: string, address: string, body?: unknown) => Promise<unknown>;
}

/** Keeps what the window shows. */
export async function photograph(ask: Visit["ask"], output: string): Promise<string> {
  await mkdir(path.dirname(output), { recursive: true });
  await writeFile(output, Buffer.from(text(await ask("GET", "/screenshot")), "base64"));
  console.log(output);
  return output;
}

/** Opens the app, uses it and closes it, also when something fails. */
export async function visit(app: string, use: (visit: Visit) => Promise<void>): Promise<void> {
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
  } catch (error) {
    // The first error is the one that explains, also when the driver no longer answers.
    const picture = await photograph(ask, FAILURE).catch(String);
    const end = await request("DELETE", root).then(() => "closed", String);
    throw new Error(`the visit failed (picture: ${picture}, app: ${end})`, {
      cause: error,
    });
  }
  await request("DELETE", root);
}

/** Runs a program on its own virtual display, in the home of this test. */
export function start(home: string, program: string, input: readonly string[] = []): ChildProcess {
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

/** Starts the driver with an empty home, and removes both at the end. */
export async function withDriver(use: (home: string) => Promise<void>): Promise<void> {
  const home = await mkdtemp(path.join(tmpdir(), "lg-drive-"));
  const driver = start(home, DRIVER, ["--host=127.0.0.1", `--port=${String(PORT)}`]);
  try {
    await patiently(() => request("GET", "/status"));
    await use(home);
  } finally {
    if (driver.pid !== undefined) process.kill(-driver.pid);
    await rm(home, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}
