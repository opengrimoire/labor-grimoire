import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AppLine, REST, type Port } from "./app-line";
import type { Ask } from "./messages";

const HELLO: Ask = { ask: "hello", browser: null };
const UNCONNECTED = { is: "failed", why: "unconnected" };

/** The program of the app, as the browser shows it. */
class FakePort {
  readonly sent: unknown[] = [];
  isClosed = false;
  answer: (message: unknown) => void = () => undefined;
  end: () => void = () => undefined;

  /** The browser has many more functions in a port, and the line uses only these. */
  port(): Port {
    const port = {
      postMessage: (message: unknown) => {
        this.sent.push(message);
      },
      disconnect: () => {
        this.isClosed = true;
      },
      onMessage: {
        addListener: (listener: (message: unknown) => void) => {
          this.answer = listener;
        },
      },
      onDisconnect: {
        addListener: (listener: () => void) => {
          this.end = listener;
        },
      },
    };
    return port as unknown as Port;
  }
}

function open(): { line: AppLine; ports: FakePort[] } {
  const ports: FakePort[] = [];
  const line = new AppLine(() => {
    const fake = new FakePort();
    ports.push(fake);
    return fake.port();
  });
  return { line, ports };
}

const done = (id: number, value: string): unknown => ({ version: 1, id, result: { is: "done", value } });

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(console, "error").mockImplementation(() => undefined);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("each question gets its own answer from one program", async () => {
  const { line, ports } = open();
  const [first, second] = [line.ask(HELLO), line.ask(HELLO)];
  expect(ports).toHaveLength(1);
  expect(ports[0]?.sent).toEqual([
    { version: 1, id: 1, ask: HELLO },
    { version: 1, id: 2, ask: HELLO },
  ]);
  ports[0]?.answer(done(2, "two"));
  ports[0]?.answer(done(1, "one"));
  expect(await first).toEqual({ is: "done", value: "one" });
  expect(await second).toEqual({ is: "done", value: "two" });
});

test("the program ends after a rest, and never while somebody waits", async () => {
  const { line, ports } = open();
  const first = line.ask(HELLO);
  ports[0]?.answer(done(1, "one"));
  await first;
  vi.advanceTimersByTime(REST - 1);
  const second = line.ask(HELLO);
  vi.advanceTimersByTime(REST * 2);
  expect(ports[0]?.isClosed).toBe(false);
  ports[0]?.answer(done(2, "two"));
  await second;
  vi.advanceTimersByTime(REST);
  expect(ports[0]?.isClosed).toBe(true);
  void line.ask(HELLO);
  expect(ports).toHaveLength(2);
});

test("a program that cannot start or that ends leaves nobody waiting", async () => {
  const { line, ports } = open();
  const asked = [line.ask(HELLO), line.ask(HELLO)];
  ports[0]?.end();
  expect(await Promise.all(asked)).toEqual([UNCONNECTED, UNCONNECTED]);

  const broken = new AppLine(() => {
    throw new Error("no program");
  });
  expect(await broken.ask(HELLO)).toEqual(UNCONNECTED);
});

test("an answer that nobody can read closes the line", async () => {
  const { line, ports } = open();
  const asked = line.ask(HELLO);
  ports[0]?.answer({ version: 1, id: 1, result: { is: "done", value: 1, more: 2 } });
  expect(await asked).toEqual(UNCONNECTED);
  expect(ports[0]?.isClosed).toBe(true);
});
