import { randomUUID } from "node:crypto";
import type { Locator, Page } from "@playwright/test";
import { en } from "../../src/lib/texts/en";
import { es } from "../../src/lib/texts/es";
import { openReview } from "./drafts";
import { askCore, receiveForm } from "./forms";
import { addJobs, posting } from "./postings";

/** What the pictures of the help need in each language: an invented person, a job and words of a model. */
const SCENES = {
  en: {
    t: en,
    person: "ben-carter",
    job: "ben-carter-1",
    plain: "On a normal day you talk with the shops that use our tools.",
    quote: "you talk with the shops",
    more: "with care",
    unknown: "for 975 shops",
    consent: "I agree to the privacy policy",
    opening: "I like tools that are easy to use, and I build them with the people who use them.",
  },
  es: {
    t: es,
    person: "mariana-lopez",
    job: "mariana-lopez-2",
    plain: "En un día normal hablas con las tiendas que usan nuestras rutas.",
    quote: "hablas con las tiendas",
    more: "con cuidado",
    unknown: "para 975 tiendas",
    consent: "Acepto el aviso de privacidad",
    opening: "Me gusta que las cosas lleguen a tiempo, y lo organizo con quienes las llevan.",
  },
} as const;

export type SceneLanguage = keyof typeof SCENES;

const dialog = (page: Page): Locator => page.getByRole("dialog");
const button = (page: Page | Locator, name: string): Locator =>
  page.getByRole("button", { name, exact: true });

/** Goes to a page of the app. A narrow window has the navigation behind a button. */
async function go(page: Page, name: string): Promise<void> {
  const menu = page.locator("header button[aria-expanded]");
  await page.getByRole("button").first().waitFor();
  if (await menu.isVisible()) await menu.click();
  await button(page, name).click();
}

/** Turns the help on in the settings. */
async function turnOn(page: Page, language: SceneLanguage): Promise<void> {
  const { t } = SCENES[language];
  await go(page, t.navigation.settings);
  await page.getByRole("checkbox", { name: t.help.switch }).check();
}

/** Opens the settings with the form of an own key. */
export async function showServerForm(page: Page, language: SceneLanguage): Promise<void> {
  const { t, person } = SCENES[language];
  await page.goto(`/?page=${randomUUID()}&person=${person}`);
  await turnOn(page, language);
  const server = page.getByRole("region", { name: t.help.server.title });
  await server.getByRole("textbox", { name: t.help.server.address }).fill("https://nobody.example");
  await server.getByLabel(t.help.server.key, { exact: true }).fill("an-invented-key");
  await button(server, t.help.server.connect).click();
  await button(server, t.help.server.connect).and(page.locator(":not([aria-disabled=true])")).waitFor();
  await server.scrollIntoViewIfNeeded();
}

/** Connects the invented service with a model that answers, while the help is on. */
async function connect(page: Page, id: string): Promise<void> {
  const server = { dialect: "compatible", address: "https://models.example", key: "an-invented-key" };
  await askCore(page, id, "connect_server", { server });
  await askCore(page, id, "choose_model", { id: "good" });
  await page.reload();
}

/** Opens the settings with a connected service. */
export async function showServer(page: Page, language: SceneLanguage): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=${SCENES[language].person}`);
  await turnOn(page, language);
  await connect(page, id);
  await go(page, SCENES[language].t.navigation.settings);
  const server = page.getByRole("region", { name: SCENES[language].t.help.server.title });
  await server.getByText("models.example").first().waitFor();
  await server.scrollIntoViewIfNeeded();
}

/** Opens a job with the help on. */
async function openJob(page: Page, language: SceneLanguage, hasServer = false): Promise<void> {
  const { t, person, job, plain } = SCENES[language];
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=${person}`);
  await addJobs(page, id, [`${posting(job)}\n\n${plain}`]);
  await receiveForm(page, id);
  await turnOn(page, language);
  if (hasServer) await connect(page, id);
  await go(page, t.navigation.jobs);
  await page.getByRole("grid").getByRole("row").nth(1).click();
  await page.locator("[data-page] img").first().waitFor({ state: "attached" });
}

/** Shows one side of the application where a narrow window shows only one of them. */
async function side(page: Page, name: string): Promise<void> {
  const choice = button(page, name);
  if (await choice.isVisible()) await choice.click();
}

/** Pastes an answer to the request in the window. `rest` gets the numbered lines of the request. */
async function answer(
  page: Page,
  language: SceneLanguage,
  rest: (lines: ReadonlyMap<number, string>) => object,
): Promise<void> {
  const { help } = SCENES[language].t;
  const text = await dialog(page).getByRole("region", { name: help.text }).innerText();
  const code = /=== (\S+) ===/u.exec(text)?.[1] ?? "";
  const found = [...text.matchAll(/^(\d+)[.:] (.+)$/gmu)];
  const lines = new Map(found.map(([, at, said]) => [Number(at), said ?? ""]));
  await dialog(page)
    .getByRole("textbox", { name: help.answer })
    .fill(JSON.stringify({ request: code, ...rest(lines) }));
  await button(dialog(page), help.read).click();
  await dialog(page).waitFor({ state: "hidden" });
  await page.locator("[data-offer]").first().scrollIntoViewIfNeeded();
}

/** The words of a line alone, without the note in parentheses and without its period. */
function wordsOf(line: string | undefined): string {
  return (line ?? "").replace(/ \([^)]*\)$/u, "").replace(/\.$/u, "");
}

/** Opens the window of a request, with a connected service. */
export async function showWindow(page: Page, language: SceneLanguage): Promise<void> {
  const { t } = SCENES[language];
  await openJob(page, language, true);
  await side(page, t.jobs.sides.cv);
  await button(page, t.help.ask.reword).click();
  await dialog(page).waitFor();
}

/** Opens a CV with better words for some lines. One has a claim without a fact, and one has a consent. */
export async function showRewording(page: Page, language: SceneLanguage): Promise<void> {
  const { t, more, unknown, consent } = SCENES[language];
  await openJob(page, language);
  await side(page, t.jobs.sides.cv);
  await button(page, t.help.ask.reword).click();
  await answer(page, language, (lines) => ({
    lines: [
      { fact: 1, text: `${wordsOf(lines.get(1))} ${more}` },
      { fact: 2, text: `${wordsOf(lines.get(2))} ${unknown}` },
      { fact: 3, text: consent },
    ],
  }));
}

/** Opens a letter with a drafted part. */
export async function showLetter(page: Page, language: SceneLanguage): Promise<void> {
  const { t, opening } = SCENES[language];
  await openJob(page, language);
  await button(page, t.jobs.sides.letter).click();
  await button(page, t.help.ask.letter).click();
  await answer(page, language, () => ({ parts: [{ part: "opening", text: opening, facts: [1, 2] }] }));
}

/** Opens the questions of a form with a draft for the open one. */
export async function showAnswer(page: Page, language: SceneLanguage): Promise<void> {
  const { t, opening } = SCENES[language];
  await openJob(page, language);
  await button(page, t.jobs.sides.form).click();
  await page.getByRole("button", { name: /: Why do you want to work here\?$/u }).click();
  await page.getByRole("menuitem", { name: t.help.ask.answer }).click();
  await answer(page, language, () => ({ text: opening, facts: [1] }));
}

/** Opens a posting with a requirement that a model found. */
export async function showRequirement(page: Page, language: SceneLanguage): Promise<void> {
  const { t, quote } = SCENES[language];
  await openJob(page, language);
  await button(page, t.help.ask.requirements).click();
  await answer(page, language, () => ({ requirements: [{ quote, required: true }] }));
}

/** Opens a profile with two translated lines. */
export async function showTranslation(page: Page, language: SceneLanguage): Promise<void> {
  const { t } = SCENES[language];
  await page.goto(`/?page=${randomUUID()}&person=daniela-ortiz`);
  await turnOn(page, language);
  await go(page, t.navigation.profile);
  await button(page, t.profile.pair.label).click();
  await page.getByRole("menuitem", { name: t.profile.pair.open }).click();
  await page.getByRole("button", { name: new RegExp(`^${t.help.ask.translate}`, "u") }).click();
  await answer(page, language, () => ({
    lines: [
      { fact: 1, text: "Looked after the shop" },
      { fact: 2, text: "Trained 40 people" },
    ],
  }));
}

/** Opens a file that came in, with another reading of it. */
export async function showReading(page: Page, language: SceneLanguage): Promise<void> {
  const { t } = SCENES[language];
  await openReview(page);
  await turnOn(page, language);
  await go(page, t.navigation.profile);
  await button(page, t.help.ask.cv).click();
  await answer(page, language, (lines) => {
    const at = (said: string): number => [...lines].find(([, line]) => line.includes(said))?.[0] ?? 0;
    const facts = [{ text: "Closed the desk every night", lines: [at("Closed the desk")] }];
    const names = { kind: "job", role: "Varela", organization: "Lumbre", place: "" };
    return {
      entries: [{ ...names, lines: [at("Lumbre"), at("Varela")], facts }],
      skills: [{ text: "Excel", lines: [at("Excel")] }],
    };
  });
}
