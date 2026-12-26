import { answer, UNCONNECTED, VERSION, type Ask, type Outcome } from "./messages";

/** The program of the app that belongs to each extension. It matches `crates/lg-host/src/extension.rs`. */
export const HOSTS: Readonly<Record<string, string>> = {
  hielopmahgdlfagipdpkackfmadioiim: "org.opengrimoire.labor",
  ealnlpemfgclpecmdibgicdjbhmlinlg: "org.opengrimoire.labor.dev",
};

/** Milliseconds without a question before the program ends. */
export const REST = 5_000;

/** The part of a native port that the line uses. */
export type Port = Pick<chrome.runtime.Port, "postMessage" | "disconnect" | "onMessage" | "onDisconnect">;

const FAILED: Outcome = { is: "failed", why: UNCONNECTED };

/**
 * The way to the app. The browser starts its program at the first question, and the line closes it after a rest. The
 * program has its own time limits, so each question gets an answer or the port closes.
 */
export class AppLine {
  readonly #connect: () => Port;
  #port: Port | undefined;
  #lastId = 0;
  #rest: ReturnType<typeof setTimeout> | undefined;
  /** Who waits for each answer. */
  readonly #waiting = new Map<number, (outcome: Outcome) => void>();

  /** @param connect - Starts the program of the app. */
  constructor(connect: () => Port) {
    this.#connect = connect;
  }

  /** Asks the app. It never fails: a line that breaks is an outcome too. */
  ask(ask: Ask): Promise<Outcome> {
    clearTimeout(this.#rest);
    this.#lastId += 1;
    const id = this.#lastId;
    return new Promise((resolve) => {
      this.#waiting.set(id, resolve);
      try {
        this.#open().postMessage({ version: VERSION, id, ask });
      } catch (error) {
        console.error(error);
        this.#close();
      }
    });
  }

  #open(): Port {
    if (this.#port) return this.#port;
    const port = this.#connect();
    port.onMessage.addListener((message: unknown) => {
      if (this.#port === port) this.#hear(message);
    });
    port.onDisconnect.addListener(() => {
      if (this.#port === port) this.#end();
    });
    this.#port = port;
    return port;
  }

  #hear(message: unknown): void {
    try {
      const { id, result } = answer(message, "answer");
      this.#waiting.get(id)?.(result);
      this.#waiting.delete(id);
    } catch (error) {
      // Nobody knows which question it answers, so the line starts again.
      console.error(error);
      this.#close();
      return;
    }
    if (this.#waiting.size > 0) return;
    this.#rest = setTimeout(() => {
      this.#close();
    }, REST);
  }

  #close(): void {
    const port = this.#port;
    this.#end();
    port?.disconnect();
  }

  /** The port is gone, and nobody gets an answer any more. */
  #end(): void {
    clearTimeout(this.#rest);
    this.#port = undefined;
    const waiting = [...this.#waiting.values()];
    this.#waiting.clear();
    for (const resolve of waiting) resolve(FAILED);
  }
}

/** Starts the program that belongs to this extension. */
export function connectToApp(): Port {
  const host = HOSTS[chrome.runtime.id];
  if (host === undefined) throw new Error("this extension belongs to no app");
  const port = chrome.runtime.connectNative(host);
  port.onDisconnect.addListener(() => {
    // The browser writes an error that nobody reads into the list of errors of the extension.
    const reason = chrome.runtime.lastError?.message;
    if (reason !== undefined) console.info(`The program of the app: ${reason}`);
  });
  return port;
}
