import { chromium, type BrowserContext, type CDPSession, type Page } from "@playwright/test";
import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { Core } from "../../../../apps/client/core.ts";

const REPOSITORY = fileURLToPath(new URL("../../../..", import.meta.url));
const BUILT = fileURLToPath(new URL("../../dist", import.meta.url));
/** The longest time for something that a person would see at once. */
const PATIENCE = 10_000;
/** The most output of cargo, which is one line for each package. */
const LONGEST_OUTPUT = 50_000_000;

/** Repeats a look until it finds something. */
async function patiently<T>(what: string, look: () => Promise<T | undefined>): Promise<T> {
  const end = Date.now() + PATIENCE;
  for (;;) {
    const found = await look();
    if (found !== undefined) return found;
    if (Date.now() > end) throw new Error(`${what}: nothing after ${String(PATIENCE)} ms`);
    await wait(50);
  }
}

/** Builds the program that a browser starts, and returns its path. */
async function buildHost(): Promise<string> {
  const input = ["build", "--quiet", "--locked", "--package", "lg-host", "--message-format", "json"];
  const { stdout } = await promisify(execFile)("cargo", input, {
    cwd: REPOSITORY,
    maxBuffer: LONGEST_OUTPUT,
  });
  for (const line of stdout.split("\n").filter(Boolean)) {
    const { executable } = JSON.parse(line) as { executable?: string | null };
    if (executable) return executable;
  }
  throw new Error("cargo built no program");
}

/** The most presses of Tab that a person needs in the popup. */
const MOST_STOPS = 40;

/** The keys that move in the popup, as the protocol of the browser names them. */
const KEYS = {
  Tab: { key: "Tab", code: "Tab", windowsVirtualKeyCode: 9, text: "" },
  Enter: { key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r" },
  Space: { key: " ", code: "Space", windowsVirtualKeyCode: 32, text: " " },
} as const;

/** Where the focus is in the popup. */
export interface FocusStop {
  readonly name: string;
  readonly isPage: boolean;
  readonly isRadio: boolean;
  readonly isSeen: boolean;
}

/** The popup of the extension, which only the protocol of the browser reaches. */
export class OpenPopup {
  readonly #browser: CDPSession;
  readonly #session: string;
  #last = 0;

  constructor(browser: CDPSession, session: string) {
    this.#browser = browser;
    this.#session = session;
  }

  /** Sends a command of the protocol to the popup. */
  async #send<T>(method: string, params: object): Promise<T> {
    this.#last += 1;
    const id = this.#last;
    const answer = new Promise<string>((resolve) => {
      const hear = (event: { sessionId: string; message: string }): void => {
        if (event.sessionId !== this.#session) return;
        if ((JSON.parse(event.message) as { id?: number }).id !== id) return;
        this.#browser.off("Target.receivedMessageFromTarget", hear);
        resolve(event.message);
      };
      this.#browser.on("Target.receivedMessageFromTarget", hear);
    });
    await this.#browser.send("Target.sendMessageToTarget", {
      sessionId: this.#session,
      message: JSON.stringify({ id, method, params }),
    });
    const { result, error } = JSON.parse(await answer) as { result?: T; error?: { message: string } };
    if (!result) throw new Error(`the popup refused ${method}: ${error?.message ?? "no reason"}`);
    return result;
  }

  /** Runs an expression in the popup. */
  async run(expression: string): Promise<unknown> {
    const { result, exceptionDetails } = await this.#send<{
      result?: { value?: unknown };
      exceptionDetails?: { exception?: { description?: string } };
      // The browser counts it as a press of the person, who has to be there when an extension asks for a site.
    }>("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true, userGesture: true });
    if (exceptionDetails) {
      const why = exceptionDetails.exception?.description ?? "no reason";
      throw new Error(`the popup cannot run ${expression}: ${why}`);
    }
    return result?.value;
  }

  /** A picture of the popup, as PNG. */
  async picture(): Promise<Buffer> {
    const { data } = await this.#send<{ data: string }>("Page.captureScreenshot", { format: "png" });
    return Buffer.from(data, "base64");
  }

  /** What a person reads in the popup, with the texts of its fields. */
  async text(): Promise<string> {
    const text = await this.run(
      `[document.body?.innerText ?? "", ...[...document.querySelectorAll("input")].map((one) => one.value)].join("\\n")`,
    );
    return String(text);
  }

  /** Waits until the popup shows a text, and returns everything that it shows. */
  async shows(text: string): Promise<string> {
    let last = "";
    try {
      return await patiently(text, async () => {
        last = await this.text();
        return last.includes(text) ? last : undefined;
      });
    } catch (error) {
      throw new Error(`the popup does not show "${text}" but "${last}"`, { cause: error });
    }
  }

  /** Presses the button with these words, or with this name for a machine. */
  async press(name: string): Promise<void> {
    await this.#click("button", name);
  }

  /** Chooses the option that has this text. */
  async choose(text: string): Promise<void> {
    await this.#click("label:has(input[type=radio])", text);
  }

  async #click(kind: string, name: string): Promise<void> {
    await patiently(name, async () => {
      const isPressed = await this.run(`(() => {
        const name = ${JSON.stringify(name)};
        const isNamed = (one) => one.innerText.trim() === name || one.innerText.trim().startsWith(name + "\\n") || one.ariaLabel === name;
        const found = [...document.querySelectorAll(${JSON.stringify(kind)})].find((one) => !one.disabled && isNamed(one));
        found?.click();
        return found !== undefined;
      })()`);
      return isPressed === true || undefined;
    });
  }

  /** Goes with Tab to the control with these words, presses it with its key, and returns what every stop showed. */
  async pressWithKeys(name: string): Promise<readonly FocusStop[]> {
    const stops: FocusStop[] = [];
    for (let step = 0; step < MOST_STOPS; step += 1) {
      await this.#key("Tab");
      const stop = await this.focused();
      stops.push(stop);
      if (stop.name.startsWith(name)) {
        await this.#key(stop.isRadio ? "Space" : "Enter");
        return stops;
      }
    }
    throw new Error(`Tab does not reach "${name}", only ${stops.map((stop) => stop.name).join(", ")}`);
  }

  /** The control that has the focus, and if a person can see that it has it. */
  async focused(): Promise<FocusStop> {
    const stop = await this.run(`(() => {
      const one = document.activeElement ?? document.body;
      // A radio button is invisible, and its row has the line. A text field shows its caret.
      const style = getComputedStyle(one.type === "radio" ? one.closest("label") : one);
      return {
        name: (one.ariaLabel ?? one.labels?.[0]?.innerText ?? one.innerText).trim(),
        isPage: one === document.body,
        isRadio: one.type === "radio",
        isSeen:
          one.matches("input:not([type=radio], [type=checkbox]), textarea") ||
          (style.outlineStyle !== "none" && Number.parseFloat(style.outlineWidth) > 0),
      };
    })()`);
    return stop as FocusStop;
  }

  async #key(code: keyof typeof KEYS): Promise<void> {
    const { text, ...event } = KEYS[code];
    await this.#send("Input.dispatchKeyEvent", { ...event, type: text ? "keyDown" : "rawKeyDown", text });
    await this.#send("Input.dispatchKeyEvent", { ...event, type: "keyUp" });
  }

  /** Closes the popup, as a press on the page does. */
  async close(): Promise<void> {
    await this.run("window.close()").catch((error: unknown) => error);
  }

  /** Writes over the field with this label. */
  async write(label: string, text: string): Promise<void> {
    await this.run(`(() => {
      const field = [...document.querySelectorAll("label")].find((one) => one.innerText.trim() === ${JSON.stringify(label)}).control;
      field.value = ${JSON.stringify(text)};
      field.dispatchEvent(new Event("input", { bubbles: true }));
    })()`);
  }
}

/** The invented person who uses the computer. */
const PERSON = "ben-carter";

/** The name that a page has for the counter of the desk. */
const COUNTER = "tellDesk";

/** Tells the desk what only a person may do in a page, also when the page then sends nothing. */
function watchPage(counter: string): void {
  const tell = (what: string): void => {
    (globalThis as unknown as Record<string, (what: string) => void>)[counter]?.(`${what} ${location.href}`);
  };
  const isButton = (one: EventTarget): boolean =>
    one instanceof Element && one.matches("button, summary, a[href], [type=submit], [type=image]");
  addEventListener(
    "submit",
    () => {
      tell("submit");
    },
    true,
  );
  addEventListener(
    "click",
    (event) => {
      if (event.composedPath().some(isButton)) tell("press");
    },
    true,
  );
  for (const way of ["submit", "requestSubmit"] as const) {
    const original = Reflect.get(HTMLFormElement.prototype, way) as (
      this: HTMLFormElement,
      ...input: []
    ) => void;
    HTMLFormElement.prototype[way] = function (this: HTMLFormElement, ...input: []): void {
      tell(way);
      original.apply(this, input);
    };
  }
}

/** The pages of a test with their scripts, by address. */
export type Pages = Readonly<Record<string, string>>;

/**
 * A computer with the app, a real browser with the extension, and the real program between them. The browser reaches
 * only the pages of the test.
 */
export class Desk {
  /** Addresses that a page or the extension wanted and that no test gave. Nothing answered them. */
  readonly outside: string[] = [];
  /** Everything that a page sent and that is not a visit, each submit of a form, and each press on a button or a link. */
  readonly sent: string[] = [];
  readonly #folder: string;
  readonly #program: string;
  readonly #pages = new Map<string, string>();
  #core: Core | undefined;
  #context: BrowserContext | undefined;
  #browser: CDPSession | undefined;
  #id = "";

  private constructor(folder: string, program: string) {
    this.#folder = folder;
    this.#program = program;
  }

  /**
   * Opens the app, installs the extension as the app does, and opens a browser with it.
   *
   * @param channel - Which Chromium it is, as Playwright names it.
   * @param allowed - The sites that the browser allows as soon as the extension asks.
   */
  static async open(channel: string | undefined, allowed: readonly string[] = []): Promise<Desk> {
    const program = await buildHost();
    const desk = new Desk(await mkdtemp(path.join(tmpdir(), "lg-desk-")), program);
    try {
      await desk.openApp();
      await desk.ask("connect_browsers");
      if (allowed.length > 0) await desk.#openAfterAllowing(channel, allowed);
      else await desk.#openBrowser(channel);
    } catch (error) {
      await desk.close();
      throw error;
    }
    return desk;
  }

  async openApp(): Promise<void> {
    this.#core = new Core(["--desk", this.#folder, BUILT, this.#program]);
    await this.ask("jobs");
  }

  async closeApp(): Promise<void> {
    await this.#core?.close();
    this.#core = undefined;
  }

  /** Runs a command of the app, as its window does. */
  async ask(command: string, input: unknown = {}): Promise<unknown> {
    if (!this.#core) throw new Error("the app is closed");
    const answer = await this.#core.ask(
      JSON.stringify({ page: { id: "desk", person: PERSON }, command, input }),
    );
    if ("done" in answer) return answer.done;
    throw new Error(`${command}: ${JSON.stringify(answer)}`);
  }

  /** Opens a page of the test. The other pages can be its frames. */
  async visit(address: string, pages: Pages): Promise<Page> {
    if (!this.#context) throw new Error("the browser is closed");
    this.#pages.clear();
    for (const [one, html] of Object.entries(pages)) this.#pages.set(one, html);
    const page = await this.#context.newPage();
    await page.goto(address);
    return page;
  }

  /** Presses the button of the extension on a page, as a person does. Only that gives it the page. */
  async press(page: Page): Promise<OpenPopup> {
    const browser = this.#browser;
    if (!browser) throw new Error("the browser is closed");
    await page.bringToFront();
    const { targetInfos } = await browser.send("Target.getTargets", { filter: [{ type: "tab" }] });
    const tab = targetInfos.find((target) => target.url === page.url());
    if (!tab) throw new Error("the page has no tab");
    // The protocol of the installed types is older than this command.
    const send = browser.send.bind(browser) as (method: string, params: object) => Promise<unknown>;
    await send("Extensions.triggerAction", { id: this.#id, targetId: tab.targetId });
    const popup = await patiently("the popup", async () => {
      const all = await browser.send("Target.getTargets", { filter: [{}] });
      return all.targetInfos.find((one) => one.type === "page" && one.url.endsWith(`${this.#id}/popup.html`));
    });
    const { sessionId } = await browser.send("Target.attachToTarget", {
      targetId: popup.targetId,
      flatten: false,
    });
    return new OpenPopup(browser, sessionId);
  }

  async close(): Promise<void> {
    await this.#context?.close();
    await this.closeApp();
    await rm(this.#folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }

  /**
   * Opens the browser with an extension that has these sites, and tells it once that it has not. No test can answer the
   * question of the browser, and the browser does not ask about a site that the extension has.
   */
  async #openAfterAllowing(channel: string | undefined, sites: readonly string[]): Promise<void> {
    const file = path.join(this.#folder, "data/extension/labor-grimoire/manifest.json");
    const manifest = await readFile(file, "utf8");
    await writeFile(file, JSON.stringify({ ...(JSON.parse(manifest) as object), host_permissions: sites }));
    await this.#openBrowser(channel);
    const [worker] = this.#context?.serviceWorkers() ?? [];
    await worker?.evaluate(`{
      const { contains } = chrome.permissions;
      chrome.permissions.contains = () => {
        chrome.permissions.contains = contains;
        return Promise.resolve(false);
      };
    }`);
  }

  async #openBrowser(channel: string | undefined): Promise<void> {
    const extension = path.join(this.#folder, "data/extension/labor-grimoire");
    const profile = path.join(this.#folder, "settings/chromium");
    // A person who loads a folder has the developer mode on.
    await mkdir(path.join(profile, "Default"), { recursive: true });
    const preferences = { extensions: { ui: { developer_mode: true } } };
    await writeFile(path.join(profile, "Default/Preferences"), JSON.stringify(preferences));
    const context = await chromium.launchPersistentContext(profile, {
      ...(channel !== undefined && { channel }),
      headless: true,
      locale: "en-US",
      args: [
        `--disable-extensions-except=${extension}`,
        `--load-extension=${extension}`,
        "--enable-unsafe-extension-debugging",
        // The second wall: no name has an address.
        "--host-resolver-rules=MAP * ~NOTFOUND",
      ],
    });
    this.#context = context;
    await context.exposeFunction(COUNTER, (what: string) => void this.sent.push(what));
    await context.addInitScript(watchPage, COUNTER);
    await context.route(/^https?:/u, async (route) => {
      const request = route.request();
      const address = request.url();
      const html = this.#pages.get(address);
      if (request.method() !== "GET") this.sent.push(`${request.method()} ${address}`);
      if (html !== undefined && request.method() === "GET") {
        const type = address.endsWith(".js") ? "text/javascript" : "text/html";
        await route.fulfill({ contentType: `${type}; charset=utf-8`, body: html });
        return;
      }
      if (html === undefined) this.outside.push(address);
      await route.abort();
    });
    const worker = context.serviceWorkers()[0] ?? (await context.waitForEvent("serviceworker"));
    this.#id = new URL(worker.url()).host;
    const browser = context.browser();
    if (!browser) throw new Error("the browser has no protocol");
    this.#browser = await browser.newBrowserCDPSession();
  }
}
