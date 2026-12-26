import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import type { PageForm, Question } from "../../src/messages.ts";
import type { PageTools } from "../../src/page/tools.ts";

const SCRIPT = readFileSync(new URL("../../dist/page.js", import.meta.url), "utf8");
const FORMS = new URL("../../../../fixtures/forms/", import.meta.url);
const ADDRESS = "https://jobs.example/apply";

type Tool = Exclude<keyof PageTools, "version">;
type Used<K extends Tool> = Awaited<ReturnType<PageTools[K]>>;

/** The tools of the extension in a page, in their own world, as the browser runs them. */
export interface Reader {
  readonly read: () => Promise<PageForm>;
  /** Uses one of the tools. */
  readonly use: <K extends Tool>(tool: K, ...input: Parameters<PageTools[K]>) => Promise<Used<K>>;
}

/** Shows a page without a network, and brings the tools to it. */
export function show(page: Page, body: string): Promise<Reader> {
  const html = `<!doctype html><html lang="en"><title>Apply</title><body>${body}</body></html>`;
  return open(page, ADDRESS, new Map([[ADDRESS, html]]));
}

/** Shows a page of `fixtures/forms`. */
export function showForm(page: Page, name: string): Promise<Reader> {
  const address = (file: string): string => new URL(file, ADDRESS).href;
  const files = [name, "controlled.js"].map((file): [string, string] => [
    address(file),
    readFileSync(new URL(file, FORMS), "utf8"),
  ]);
  return open(page, address(name), new Map(files));
}

async function open(page: Page, address: string, files: ReadonlyMap<string, string>): Promise<Reader> {
  await page.route("**/*", async (route) => {
    const asked = route.request().url();
    const body = files.get(asked);
    const contentType = asked.endsWith(".js") ? "text/javascript" : "text/html; charset=utf-8";
    if (body === undefined) await route.abort();
    else await route.fulfill({ contentType, body });
  });
  await page.goto(address);
  const browser = await page.context().newCDPSession(page);
  const { frameTree } = await browser.send("Page.getFrameTree");
  const { executionContextId } = await browser.send("Page.createIsolatedWorld", {
    frameId: frameTree.frame.id,
  });
  const run = async (expression: string): Promise<unknown> => {
    const { result, exceptionDetails } = await browser.send("Runtime.evaluate", {
      expression,
      contextId: executionContextId,
      returnByValue: true,
      awaitPromise: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  await run('globalThis.chrome = { runtime: { getManifest: () => ({ version_name: "test" }) } }; 0');
  await run(`${SCRIPT}\n;0`);
  const use: Reader["use"] = async (tool, ...input) =>
    (await run(`laborGrimoire.${tool}(...${JSON.stringify(input)})`)) as never;
  return { read: () => use("readForm"), use };
}

/** The questions of a page that has a form. */
export async function questionsOf(page: Page, body: string): Promise<readonly Question[]> {
  const form = await (await show(page, body)).read();
  if (form.is !== "form") throw new Error("the form is too big");
  return form.questions;
}

/** The names of the questions, in their order. */
export async function labelsOf(page: Page, body: string): Promise<readonly string[]> {
  return (await questionsOf(page, body)).map(({ label }) => label);
}
