import { readFileSync } from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";

const FOLDER = path.join(import.meta.dirname, "../../../../fixtures/jobs");

/** The text of an invented job, such as "ben-carter-1". */
export function posting(name: string): string {
  return readFileSync(path.join(FOLDER, `${name}.txt`), "utf8");
}

/** An invented job with a sign of a scam and a limit on who can apply. */
export const RISKY = [
  "Cajera",
  "Tienda Sol",
  "Mérida, Yucatán, México",
  "",
  "Requisitos:",
  "- Edad de 18 a 28 años",
  "- Manejo de caja",
  "",
  "Pagar $350 por tu examen médico antes de empezar.",
].join("\n");

/** Presses the keys that paste a text, wherever the focus is. */
export async function paste(page: Page, text: string): Promise<void> {
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.evaluate((copied) => navigator.clipboard.writeText(copied), text);
  await page.keyboard.press("ControlOrMeta+V");
}

/** Gives postings to the core of a page, the last one on top of the list. */
export async function addJobs(page: Page, id: string, texts: readonly string[]): Promise<void> {
  // This can be the first request to the core, which then starts with the person of the page.
  const person = new URL(page.url()).searchParams.get("person");
  for (const text of texts) {
    const answer = await page.request.post("/core", {
      data: { page: { id, person, not_kept: null }, command: "add_job", input: { text } },
    });
    if (!answer.ok()) throw new Error(await answer.text());
  }
}
