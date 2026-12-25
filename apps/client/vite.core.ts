import { spawn, type ChildProcessByStdio } from "node:child_process";
import type { IncomingMessage, ServerResponse } from "node:http";
import { createInterface } from "node:readline";
import type { Readable, Writable } from "node:stream";
import { fileURLToPath } from "node:url";
import type { Plugin, PreviewServer, ViteDevServer } from "vite";

/** The page of the invented data sends its commands here. It matches `ADDRESS` in `src/lib/backend/sample.ts`. */
const ADDRESS = "/core";
/** The status of a command that failed as it can in the desktop app. */
const FAILED = 422;
const REPOSITORY = fileURLToPath(new URL("../..", import.meta.url));
const PROGRAM = ["run", "--quiet", "--locked", "--package", "lg-app", "--example", "bridge"];

/** One answer of the bridge. It matches `Answer` in `crates/lg-app/examples/bridge.rs`. */
type Answer = { readonly done: unknown } | { readonly failed: unknown } | { readonly wrong: string };

/** The core as a program that answers one line for each line. The number before both says which ones belong together. */
class Core {
  readonly #program: ChildProcessByStdio<Writable, Readable, null>;
  readonly #waiting = new Map<string, (answer: string | undefined) => void>();
  #last = 0;
  #isOver = false;

  constructor() {
    this.#program = spawn("cargo", PROGRAM, { cwd: REPOSITORY, stdio: ["pipe", "pipe", "inherit"] });
    createInterface({ input: this.#program.stdout }).on("line", (line) => {
      const end = line.indexOf(" ");
      const number = line.slice(0, end);
      this.#waiting.get(number)?.(line.slice(end + 1));
      this.#waiting.delete(number);
    });
    const end = (): void => {
      this.#isOver = true;
      for (const answer of this.#waiting.values()) answer(undefined);
      this.#waiting.clear();
    };
    this.#program.on("error", end).on("close", end);
    // Its end is an event of its own, and a request that waits gets its answer there.
    this.#program.stdin.on("error", end);
  }

  async ask(request: string): Promise<Answer> {
    if (this.#isOver) return { wrong: "The core stopped. Its reason is in the terminal." };
    const line = await new Promise<string | undefined>((resolve) => {
      this.#last += 1;
      const number = String(this.#last);
      this.#waiting.set(number, resolve);
      this.#program.stdin.write(`${number} ${request}\n`);
    });
    return line === undefined ? { wrong: "The core stopped." } : (JSON.parse(line) as Answer);
  }

  close(): void {
    this.#program.stdin.end();
  }
}

async function readBody(request: IncomingMessage): Promise<string> {
  const parts: Buffer[] = [];
  for await (const part of request) parts.push(part as Buffer);
  return Buffer.concat(parts).toString("utf8");
}

async function answer(core: Core, request: IncomingMessage, response: ServerResponse): Promise<void> {
  // The body is JSON in one line, because JSON has no line break outside of its texts.
  const found = await core.ask((await readBody(request)).replaceAll(/[\r\n]+/gu, " "));
  response.setHeader("Content-Type", "wrong" in found ? "text/plain" : "application/json");
  response.statusCode = "done" in found ? 200 : "failed" in found ? FAILED : 500;
  response.end("wrong" in found ? found.wrong : JSON.stringify("done" in found ? found.done : found.failed));
}

/** Gives the page of the invented data the same core as the desktop app. It works only on a development server. */
export function core(): Plugin {
  const serve = ({
    middlewares,
    httpServer,
  }: Pick<PreviewServer | ViteDevServer, "middlewares" | "httpServer">): void => {
    const program = new Core();
    httpServer?.once("close", () => {
      program.close();
    });
    middlewares.use(ADDRESS, (request, response, next) => {
      answer(program, request, response).catch(next);
    });
  };
  return {
    name: "core",
    apply: (_, { command, mode, isPreview }) =>
      mode === "sample" && (command === "serve" || isPreview === true),
    configureServer: serve,
    configurePreviewServer: serve,
  };
}
