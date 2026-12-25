import { spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";

/**
 * Operates the real app on a virtual display: one click, one typed text, a second start and a screenshot.
 *
 * Usage: `node drive-app.ts <app> [output.png]`. It needs `xvfb-run`, and the WebKit driver of the installed
 * WebKitGTK in `WEBKIT_DRIVER`. The app starts from an empty home.
 */
const CACHE = path.join(homedir(), ".cache/labor-grimoire");
const DRIVER = process.env["WEBKIT_DRIVER"] ?? path.join(CACHE, "tools/webdriver/usr/bin/WebKitWebDriver");
const PORT = 4488;
const ADDRESS = `http://127.0.0.1:${String(PORT)}`;
const LONGEST_START = 20_000;
const TYPED = "Áé ñandú, 2 años de caja";

/** Name of the field with the identifier of an element, as WebDriver defines it. */
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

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
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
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

async function drive(home: string, app: string, output: string): Promise<void> {
  await patiently(() => request("GET", "/status"));
  const session = await request("POST", "/session", {
    capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: app, args: [] } } },
  });
  const root = `/session/${text(field(session, "sessionId"))}`;
  const find = async (selector: string): Promise<string> => {
    const found = await request("POST", `${root}/element`, { using: "css selector", value: selector });
    return `${root}/element/${text(field(found, ELEMENT))}`;
  };
  try {
    const page = await patiently(() => find("textarea"));
    await request("POST", `${page}/click`, {});
    await request("POST", `${page}/value`, { text: TYPED });
    await startAgain(home, app);
    expectSame("typed text", text(await request("GET", `${page}/property/value`)), TYPED);
    // Settings, the second choice, which is the language, and its first option.
    for (const target of ["nav div button", "main div:nth-child(2) > [role=combobox]", "[role=option]"]) {
      await request("POST", `${await find(target)}/click`, {});
    }
    const language = await request("GET", `${await find("html")}/attribute/lang`);
    expectSame("language after a click", text(language), "es");
    await request("POST", `${root}/execute/async`, { script: PAINTED, args: [] });
    await mkdir(path.dirname(output), { recursive: true });
    await writeFile(output, Buffer.from(text(await request("GET", `${root}/screenshot`)), "base64"));
    console.log(output);
  } finally {
    await request("DELETE", root);
  }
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
const driver = start(home, DRIVER, ["--host=127.0.0.1", `--port=${String(PORT)}`]);
try {
  await drive(home, path.resolve(app), output);
} finally {
  if (driver.pid !== undefined) process.kill(-driver.pid);
  await rm(home, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
