import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { addJobs } from "./postings";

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

async function open(page: Page, text = JOB): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [text]);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.getByRole("grid").getByRole("row").nth(1).click();
  await expect(page.locator("[data-page] img")).toHaveCount(1);
}

test("a requirement and its note select each other, and Escape selects nothing", async ({ page }) => {
  await open(page);
  await expect(state(page, "Python")).toContainText("Shown");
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
  await expect(state(page, "falconry")).toContainText("Shown");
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
  await expect(state(page, "Kubernetes")).toContainText("Shown");
});

test("the person says that something is missing, or does not matter, and can go back", async ({ page }) => {
  await open(page);
  await state(page, "falconry").click();
  await note(page, "falconry").getByRole("button", { name: "I do not have it" }).click();
  await expect(state(page, "falconry")).toContainText("Missing");
  await expect(state(page, "falconry")).toBeFocused();
  await note(page, "falconry").getByRole("button", { name: "Propose again" }).click();
  await expect(state(page, "falconry")).toContainText("Unclear");
  await note(page, "falconry").getByRole("button", { name: "Does not matter", exact: true }).last().click();
  await expect(state(page, "falconry")).toContainText("Does not matter");
  await note(page, "falconry").getByRole("button", { name: "It matters" }).click();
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
  await expect(page.getByRole("alert").filter({ hasText: "could not make the CV" })).toBeVisible();
  await expect(page.locator("[data-page] img")).toBeVisible();
  isBroken = false;
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(state(page, "falconry")).toContainText("Missing");
  await expect(page.getByRole("button", { name: "Try again" })).toHaveCount(0);
});
