import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { addJobs, RISKY } from "./postings";

const JOB = [
  "Backend developer",
  "Marrow Pay",
  "Austin, Texas",
  "",
  "Requirements",
  "- Experience with Python",
  "- Experience with Kubernetes",
  "- Experience with falconry",
  "",
  "We drink tea at four.",
].join("\n");

const note = (page: Page, words: string): Locator =>
  page.locator("[data-note]").filter({ has: page.getByText(words, { exact: false }) });
const state = (page: Page, words: string): Locator => note(page, words).locator("[aria-pressed]");
const said = (page: Page, words: string): Locator => page.locator("[data-words]").filter({ hasText: words });

async function open(page: Page, text = JOB, address = ""): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter${address}`);
  await addJobs(page, id, [text]);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.getByRole("grid").getByRole("row").nth(1).click();
  await expect(page.locator("[data-page] img")).toHaveCount(1);
}

test("a requirement and its note select each other, and Escape selects nothing", async ({ page }) => {
  await open(page);
  await expect(state(page, "Python")).toContainText("On the CV");
  await said(page, "Python").click();
  await expect(state(page, "Python")).toHaveAttribute("aria-pressed", "true");
  await state(page, "falconry").click();
  await expect(state(page, "Python")).toHaveAttribute("aria-pressed", "false");
  await expect(said(page, "falconry")).toHaveClass(/bg-pencil-soft/u);
  await page.keyboard.press("Escape");
  await expect(said(page, "falconry")).not.toHaveClass(/bg-pencil-soft/u);
});

test("each note stands at the height of its words, and never on another note", async ({ page }) => {
  await open(page);
  await state(page, "Python").click();
  const words = await said(page, "Python").boundingBox();
  const first = await note(page, "Python").boundingBox();
  const second = await note(page, "Kubernetes").boundingBox();
  expect(Math.abs((words?.y ?? 0) - (first?.y ?? 99))).toBeLessThan(6);
  expect(second?.y).toBeGreaterThanOrEqual((first?.y ?? 0) + (first?.height ?? 0));
});

test("a new fact answers the requirement and is in the CV and in the profile", async ({ page }) => {
  await open(page);
  await expect(state(page, "falconry")).toContainText("Unclear");
  await state(page, "falconry").click();
  await note(page, "falconry").getByRole("button", { name: "Add a fact" }).click();
  await page.keyboard.type("Falconry");
  await page.keyboard.press("Enter");
  await expect(state(page, "falconry")).toContainText("On the CV");
  await expect(state(page, "falconry")).toBeFocused();
  await page.getByRole("button", { name: "Profile", exact: true }).click();
  const texts = (): Promise<string[]> =>
    page
      .locator("textarea[data-ink]")
      .evaluateAll((all) => all.map((one) => (one instanceof HTMLTextAreaElement ? one.value : "")));
  await expect.poll(texts).toContain("Falconry");
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(state(page, "falconry")).toContainText("Unclear");
});

test("words that the profile has are offered, so that nobody writes them twice", async ({ page }) => {
  await open(page);
  await state(page, "Kubernetes").click();
  await note(page, "Kubernetes").getByRole("button", { name: "Add a fact" }).click();
  await page.keyboard.type("docker");
  await note(page, "Kubernetes").getByRole("button", { name: "Docker" }).click();
  await expect(state(page, "Kubernetes")).toContainText("On the CV");
});

test("two answers that go away at once are both gone", async ({ page }) => {
  await open(page);
  await state(page, "Python").click();
  const wrong = note(page, "Python").getByRole("button", { name: "No, it does not" });
  const count = await wrong.count();
  expect(count).toBeGreaterThan(1);
  // Both clicks happen before the page can show the first one.
  await wrong.evaluateAll((all) => {
    for (const one of all.slice(0, 2)) if (one instanceof HTMLElement) one.click();
  });
  await expect(wrong).toHaveCount(count - 2);
});

test("the person says that something is missing, or does not matter, and can go back", async ({ page }) => {
  await open(page);
  await state(page, "falconry").click();
  await note(page, "falconry").getByRole("button", { name: "I do not have it" }).click();
  await expect(state(page, "falconry")).toContainText("Missing");
  await expect(state(page, "falconry")).toBeFocused();
  await note(page, "falconry").getByRole("button", { name: "Let the app choose" }).click();
  await expect(state(page, "falconry")).toContainText("Unclear");
  await note(page, "falconry").getByRole("button", { name: "Ignore this", exact: true }).last().click();
  await expect(state(page, "falconry")).toContainText("Ignored");
  await note(page, "falconry").getByRole("button", { name: "Stop ignoring" }).click();
  await expect(state(page, "falconry")).toContainText("Unclear");
});

test("selected words become a requirement", async ({ page }) => {
  await open(page);
  await page.getByText("We drink tea at four.").click({ clickCount: 3 });
  await page.getByRole("button", { name: "Mark as a requirement" }).click();
  await expect(state(page, "We drink tea")).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(note(page, "We drink tea")).toHaveCount(0);
});

test("the arrows move between the notes", async ({ page }) => {
  await open(page);
  await state(page, "Python").focus();
  await page.keyboard.press("ArrowDown");
  await expect(state(page, "Kubernetes")).toBeFocused();
  await page.keyboard.press("End");
  await expect(state(page, "falconry")).toBeFocused();
});

test("a wrong or empty field of the job is corrected in its place", async ({ page }) => {
  await open(page, "Marrow Pay\nis looking for people\n\nRequirements\n- Experience with Python\n");
  const company = page.getByRole("textbox", { name: "Company", exact: true });
  await expect(company).toHaveValue("");
  await page.getByRole("button", { name: "Choose from the text: Company" }).click();
  await page.getByRole("menuitem", { name: "Marrow Pay" }).click();
  await expect(company).toHaveValue("Marrow Pay");
  await page.getByRole("textbox", { name: "Job title", exact: true }).fill("Developer");
  await page.getByRole("button", { name: "All jobs" }).click();
  await expect(page.getByRole("grid").getByRole("row").nth(1)).toContainText("Developer");
});

test("a change of the width keeps the selection and what was typed", async ({ page }) => {
  await open(page);
  await state(page, "falconry").click();
  await note(page, "falconry").getByRole("button", { name: "Add a fact" }).click();
  await page.keyboard.type("Owl");
  const field = page.getByRole("textbox", { name: "What you know or did" });
  await page.setViewportSize({ width: 560, height: 700 });
  await expect(field).toHaveValue("Owl");
  await expect(field).toBeFocused();
  await page.getByRole("button", { name: "CV", exact: true }).click();
  await expect(field).toBeHidden();
  await expect(page.locator("[data-page] img")).toBeVisible();
  await page.getByRole("button", { name: "Job", exact: true }).click();
  await expect(field).toHaveValue("Owl");
  await expect(state(page, "falconry")).toHaveAttribute("aria-pressed", "true");
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
});

test("the screen has no accessibility problem, also with an open note", async ({ page }) => {
  await open(page);
  await state(page, "Python").click();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await state(page, "falconry").click();
  await note(page, "falconry").getByRole("button", { name: "Add a fact" }).click();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

test("a CV that cannot be made says so, and the page keeps the last one", async ({ page }) => {
  await open(page);
  let isBroken = true;
  await page.route("**/core", async (route) => {
    const { command } = route.request().postDataJSON() as { command: string };
    if (isBroken && command === "cv") await route.fulfill({ status: 422, json: { kind: "document" } });
    else await route.continue();
  });
  await state(page, "falconry").click();
  await note(page, "falconry").getByRole("button", { name: "I do not have it" }).click();
  await expect(page.getByRole("alert").filter({ hasText: "could not update the CV" })).toBeVisible();
  await expect(page.locator("[data-page] img")).toBeVisible();
  isBroken = false;
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(state(page, "falconry")).toContainText("Missing");
  await expect(page.getByRole("button", { name: "Try again" })).toHaveCount(0);
});

const line = (page: Page, words: string): Locator =>
  page.getByRole("group", { name: "Lines of the CV" }).getByRole("button", { name: words });
const why = (page: Page): Locator => page.getByRole("region", { name: "Why this line is here" });

test("a requirement and the lines of the CV select each other", async ({ page }) => {
  await open(page);
  await state(page, "Python").click();
  const marked = page.locator('button[data-line][aria-pressed="true"]');
  await expect(marked.first()).toBeInViewport();
  const name = (await marked.first().getAttribute("aria-label")) ?? "";
  await expect(why(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(marked).toHaveCount(0);
  await line(page, name).first().click();
  await expect(said(page, "Python")).toHaveClass(/bg-pencil-soft/u);
  await why(page).getByRole("button", { name: "Python" }).click();
  await expect(state(page, "Python")).toBeFocused();
  await expect(state(page, "Python")).toHaveAttribute("aria-pressed", "true");
});

test("the person leaves a line out and puts it back, and the keyboard stays in the CV", async ({ page }) => {
  await open(page);
  await line(page, "Docker").first().click();
  await why(page).getByRole("button", { name: "Leave it out" }).click();
  await expect(line(page, "Docker")).toHaveCount(0);
  await expect(page.locator("button[data-line]:focus")).toHaveCount(1);
  await page.getByRole("button", { name: /Not on this CV/u }).click();
  const other = page.getByRole("listitem").filter({ hasText: "You left it out" });
  await expect(other).toContainText("Docker");
  await other.getByRole("button", { name: "Put it on the CV" }).click();
  await expect(line(page, "Docker").first()).toHaveAttribute("aria-pressed", "true");
  await expect(why(page)).toContainText("You decided to keep it.");
  await why(page).getByRole("button", { name: "Let the app choose" }).click();
  await expect(why(page)).not.toContainText("You decided to keep it.");
});

test("the arrows go through the lines, and with Alt they move one", async ({ page }) => {
  await open(page);
  const names = (): Promise<(string | null)[]> =>
    page.locator("button[data-line]").evaluateAll((all) => all.map((one) => one.getAttribute("aria-label")));
  const before = await names();
  await line(page, "Docker").first().focus();
  const at = before.indexOf("Docker");
  await page.keyboard.press("Alt+ArrowUp");
  await expect.poll(async () => (await names()).indexOf("Docker")).toBe(at - 1);
  await expect(line(page, "Docker").first()).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator("button[data-line]:focus")).toHaveAttribute("aria-label", before[at - 1] ?? "");
  await page.keyboard.press("ControlOrMeta+Z");
  await expect.poll(names).toEqual(before);
});

test("two fast moves of a line are two places", async ({ page }) => {
  await open(page);
  const names = (): Promise<(string | null)[]> =>
    page.locator("button[data-line]").evaluateAll((all) => all.map((one) => one.getAttribute("aria-label")));
  const before = await names();
  await line(page, "Docker").first().focus();
  await page.keyboard.press("Alt+ArrowUp");
  await page.keyboard.press("Alt+ArrowUp");
  await expect.poll(async () => (await names()).indexOf("Docker")).toBe(before.indexOf("Docker") - 2);
  await expect(line(page, "Docker").first()).toBeFocused();
});

test("the CV changes its language, length and letters", async ({ page }) => {
  await open(page);
  const image = page.locator("[data-page] img").first();
  const changes = async (list: string, option: string): Promise<void> => {
    const old = await image.getAttribute("src");
    await page.getByRole("combobox", { name: list }).click();
    await page.getByRole("option", { name: option, exact: true }).click();
    await expect(page.getByRole("combobox", { name: list })).toContainText(option);
    if (list !== "Length of the CV") await expect.poll(() => image.getAttribute("src")).not.toBe(old);
  };
  await changes("Font", "Book");
  await changes("Length of the CV", "2 pages");
  await changes("Language of the CV", "Español");
  await expect(page.locator("button[data-line]").first()).toHaveAttribute("lang", "es");
});

test("the sheet has no accessibility problem, also with a line and the list of the rest", async ({
  page,
}) => {
  await open(page);
  await line(page, "Docker").first().click();
  await page.getByRole("button", { name: /Not on this CV/u }).click();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

async function save(page: Page, kind: "PDF" | "Word"): Promise<void> {
  await page.getByRole("button", { name: "Save the CV" }).click();
  await page.getByRole("menuitem", { name: kind }).click();
}

test("a saved CV says its name until the CV changes", async ({ page }) => {
  await open(page);
  await save(page, "Word");
  await expect(page.getByText("Saved as Ben Carter CV.docx")).toBeVisible();
  await line(page, "Python").first().click();
  await why(page).getByRole("button", { name: "Leave it out" }).click();
  await expect(page.getByText("Saved as")).toHaveCount(0);
});

test("a change that the CV does not show keeps the name of the saved file", async ({ page }) => {
  await open(page);
  await save(page, "PDF");
  await expect(page.getByText("Saved as Ben Carter CV.pdf")).toBeVisible();
  await page.getByRole("combobox", { name: "Length of the CV" }).click();
  await page.getByRole("option", { name: "2 pages" }).click();
  await expect(page.getByRole("combobox", { name: "Length of the CV" })).toContainText("2 pages");
  await page.getByRole("combobox", { name: "Length of the CV" }).click();
  await page.getByRole("option", { name: "1 page" }).click();
  await expect(page.getByText("Saved as Ben Carter CV.pdf")).toBeVisible();
});

test("a file that does not say what the CV says is saved, and the page shows where", async ({ page }) => {
  await open(page, JOB, "&save=different");
  await save(page, "PDF");
  await expect(page.getByText("Saved as Ben Carter CV.pdf")).toBeVisible();
  await expect(
    page.getByText("This file does not say exactly what the CV says", { exact: false }),
  ).toBeVisible();
  await expect(page.getByText("Pyth on and Terraform")).toBeVisible();
});

test("a place that refuses the file says what to do, and a closed dialog says nothing", async ({ page }) => {
  await open(page, JOB, "&save=refused");
  await save(page, "PDF");
  await expect(page.getByRole("alert").filter({ hasText: "choose another folder" })).toBeVisible();
  await open(page, JOB, "&save=closed");
  await save(page, "PDF");
  await expect(page.getByRole("button", { name: "Save the CV" })).not.toHaveAttribute("aria-busy", "true");
  await expect(page.getByText("Saved as")).toHaveCount(0);
});

test("the text that a machine reads follows the CV and the type of file", async ({ page }) => {
  await open(page);
  const read = page.getByRole("button", { name: "What a program reads in this file" });
  await read.click();
  const text = page.getByRole("region", { name: "What a program reads in this file" });
  await expect(text).toContainText("Ben Carter");
  await expect(text).toContainText("Python");
  await page.getByRole("combobox", { name: "Type of file" }).click();
  await page.getByRole("option", { name: "Word" }).click();
  await expect(text).toContainText("Ben Carter");
  await page.getByRole("combobox", { name: "Font" }).click();
  await page.getByRole("option", { name: "Book", exact: true }).click();
  await expect(text).toContainText("Python");
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations.filter(({ impact }) => impact === "serious" || impact === "critical")).toEqual([]);
  await read.click();
  await expect(text).toHaveCount(0);
  await expect(line(page, "Python").first()).toBeVisible();
});

test("a sign that a PDF cannot show leads to its line", async ({ page }) => {
  await open(page);
  await state(page, "falconry").click();
  await note(page, "falconry").getByRole("button", { name: "Add a fact" }).click();
  await page.keyboard.insertText("Falconry \u{1F985}");
  await page.keyboard.press("Enter");
  await expect(page.getByText("A PDF cannot show these characters", { exact: false })).toBeVisible();
  await page.locator("[data-sheet] li").getByRole("button", { name: "Falconry" }).click();
  await expect(line(page, "Falconry").first()).toHaveAttribute("aria-pressed", "true");
  await save(page, "PDF");
  await expect(page.getByRole("alert").filter({ hasText: "Try the other type" })).toBeVisible();
  await save(page, "Word");
  await expect(page.getByText("Saved as Ben Carter CV.docx")).toBeVisible();
});

test("warnings stay on the page without a CV, and when the requirement does not matter", async ({ page }) => {
  await page.route("**/core", async (route) => {
    if (route.request().postData()?.includes('"command":"cv"') === true) await route.abort();
    else await route.continue();
  });
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [RISKY]);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.getByRole("grid").getByRole("row").nth(1).click();
  await expect(page.getByText("The app could not make the CV for this job.", { exact: false })).toBeVisible();
  const signs = page.getByRole("region", { name: "Signs of a scam" });
  await expect(signs).toContainText("Asks you for money: Pagar $350");
  await expect(state(page, "because of their age")).toContainText("Federal Labor Law, articles 3 and 133");
  await page.unroute("**/core");

  await page.getByRole("button", { name: "Try again" }).click();
  const age = state(page, "Edad de 18 a 28 años");
  await age.click();
  await note(page, "Edad de 18 a 28 años")
    .getByRole("button", { name: "Ignore this", exact: true })
    .last()
    .click();
  await expect(age).toContainText("Ignored");
  await expect(state(page, "because of their age")).toBeVisible();
});

test("a sign of a scam leads to its words and says why", async ({ page }) => {
  await open(page, RISKY);
  const sign = page.getByRole("region", { name: "Signs of a scam" }).getByRole("button");
  await sign.click();
  await expect(said(page, "Pagar $350")).toHaveClass(/bg-pencil-soft/u);
  await expect(state(page, "An honest employer")).toHaveAttribute("aria-pressed", "true");
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(sign).toHaveAttribute("aria-pressed", "false");
});

test("a job without signs says nothing about them", async ({ page }) => {
  await open(page);
  await expect(page.getByText(/scam/iu)).toHaveCount(0);
});
