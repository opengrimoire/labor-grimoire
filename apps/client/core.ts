import { spawn, type ChildProcessByStdio } from "node:child_process";
import { createInterface } from "node:readline";
import type { Readable, Writable } from "node:stream";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../..", import.meta.url));
const PROGRAM = ["run", "--quiet", "--locked", "--package", "lg-app", "--example", "bridge", "--"];

/** One answer of the bridge. It matches `Answer` in `crates/lg-app/examples/bridge.rs`. */
export type Answer = { readonly done: unknown } | { readonly failed: unknown } | { readonly wrong: string };

/** The core as a program that answers one line for each line. The number before both says which ones belong together. */
export class Core {
  readonly #program: ChildProcessByStdio<Writable, Readable, null>;
  readonly #waiting = new Map<string, (answer: string | undefined) => void>();
  readonly #end: Promise<void>;
  #last = 0;
  #isOver = false;

  /** @param input - What the program gets when it starts. */
  constructor(input: readonly string[] = []) {
    this.#program = spawn("cargo", [...PROGRAM, ...input], {
      cwd: REPOSITORY,
      stdio: ["pipe", "pipe", "inherit"],
    });
    createInterface({ input: this.#program.stdout }).on("line", (line) => {
      const end = line.indexOf(" ");
      const number = line.slice(0, end);
      this.#waiting.get(number)?.(line.slice(end + 1));
      this.#waiting.delete(number);
    });
    this.#end = new Promise((resolve) => {
      const end = (): void => {
        this.#isOver = true;
        for (const answer of this.#waiting.values()) answer(undefined);
        this.#waiting.clear();
        resolve();
      };
      this.#program.on("error", end).on("close", end);
      // Its end is an event of its own, and a request that waits gets its answer there.
      this.#program.stdin.on("error", end);
    });
  }

  /** @param request - The request as JSON in one line. */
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

  /** Lets the program end, and waits for it. */
  close(): Promise<void> {
    this.#program.stdin.end();
    return this.#end;
  }
}
