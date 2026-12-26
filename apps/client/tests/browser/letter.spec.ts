import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { addJobs } from "./postings";

const JOB = [
  "Backend developer",
  "Company: Marrow Pay",
  "Austin, Texas",
  "",
  "Requirements",
  "- Experience with Python",
  "- Experience with Kubernetes",
].join("\n");

const WHY = "Your payment tools are the ones that my family shop uses every day.";

const letter = (page: Page): Locator => page.getByRole("group", { name: "Cover letter", exact: true });
const part = (page: Page, name: string): Locator => letter(page).getByRole("textbox", { name, exact: true });
const save = (page: Page): Locator => page.getByRole("button", { name: "Save the letter" });

/** Opens the letter of the job at Marrow Pay. */
async function open(page: Page, others: readonly string[] = []): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB, ...others]);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Marrow Pay" }).click();
  await expect(page.locator("[data-page] img")).toHaveCount(1);
  await page.getByRole("button", { name: "Cover letter", exact: true }).click();
  await expect(part(page, "Why you write")).toHaveValue(/Marrow Pay/u);
}

test("the letter is ready when the person writes why, and an undo takes that back", async ({ page }) => {
  await open(page);
  await expect(page.getByText("The app does not know yet if the form takes a letter.")).toBeVisible();
  await expect(save(page)).toBeDisabled();
  await expect(
    page.getByText("The letter still needs to say why you want to work at this company."),
  ).toBeVisible();
  await part(page, "Why this company").fill(WHY);
  await expect(save(page)).toBeEnabled();
  await page.getByRole("button", { name: "CV", exact: true }).click();
  await expect(page.getByRole("button", { name: "Save the CV" })).toBeEnabled();
  await page.getByRole("button", { name: "Cover letter", exact: true }).click();
  await expect(part(page, "Why this company")).toHaveValue(WHY);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(part(page, "Why this company")).toHaveValue("");
  await expect(save(page)).toBeDisabled();
});

test("a ready letter can be a file or a text on the clipboard", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page);
  await part(page, "Why this company").fill(WHY);
  await page.getByRole("button", { name: "Copy the text" }).click();
  await expect(page.getByText("The text is copied.")).toBeVisible();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  expect(copied).toContain(WHY);
  expect(copied).toContain("Ben Carter");
  await save(page).click();
  await page.getByRole("menuitem", { name: "PDF" }).click();
  await expect(page.getByText(/Saved as .*Cover letter\.pdf/u)).toBeVisible();
  // The file is of the letter as it was.
  await part(page, "Why this company").fill(`${WHY} I want to help.`);
  await expect(page.getByText(/Saved as/u)).toHaveCount(0);
});

test("a file of the letter is old after another typeface", async ({ page }) => {
  await open(page);
  await part(page, "Why this company").fill(WHY);
  await save(page).click();
  await page.getByRole("menuitem", { name: "PDF" }).click();
  await expect(page.getByText(/Saved as .*Cover letter\.pdf/u)).toBeVisible();
  await page.getByRole("button", { name: "CV", exact: true }).click();
  await page.getByRole("combobox", { name: "Font" }).click();
  await page.getByRole("option", { name: "Book" }).click();
  await page.getByRole("button", { name: "Cover letter", exact: true }).click();
  await expect(save(page)).toBeEnabled();
  await expect(page.getByText(/Saved as/u)).toHaveCount(0);
});

test("a fact goes out of the letter and comes back", async ({ page }) => {
  await open(page);
  const facts = letter(page).getByRole("list", { name: "Your experience in this letter" });
  const first = (await facts.getByRole("listitem").first().getByRole("paragraph").innerText()).trim();
  const count = await facts.getByRole("listitem").count();
  await facts
    .getByRole("button", { name: /^Take out/u })
    .first()
    .click();
  await expect(facts.getByRole("listitem")).toHaveCount(count - 1);
  await page.getByRole("button", { name: /^More of your experience/u }).click();
  await page.getByRole("listitem").filter({ hasText: first }).getByRole("button", { name: "Add" }).click();
  await expect(facts.getByRole("listitem")).toHaveCount(count);
  await expect(facts).toContainText(first);
});

test("a saved paragraph serves the next letter, and the profile shows it", async ({ page }) => {
  await open(page, [JOB.replace("Marrow Pay", "Tidewater Labs")]);
  const text = "I build payment systems that people can trust.";
  await part(page, "Who you are").fill(text);
  await page.getByRole("button", { name: "Options, Who you are" }).click();
  await page.getByRole("menuitem", { name: "Save for other letters" }).click();
  await page.getByRole("button", { name: "Options, Who you are" }).click();
  await expect(page.getByRole("menuitem", { name: "Save for other letters" })).toHaveCount(0);
  await page.keyboard.press("Escape");

  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Tidewater Labs" }).click();
  await page.getByRole("button", { name: "Cover letter", exact: true }).click();
  await expect(part(page, "Who you are")).toHaveValue(text);

  await page.getByRole("button", { name: "Profile", exact: true }).click();
  const saved = page.getByRole("list", { name: "Paragraphs for letters" });
  await saved.getByRole("textbox", { name: "Who you are, English" }).fill("I build payment systems.");
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Tidewater Labs" }).click();
  await page.getByRole("button", { name: "Cover letter", exact: true }).click();
  await expect(part(page, "Who you are")).toHaveValue("I build payment systems.");
});

test("a paragraph can be written, translated and removed in the profile", async ({ page }) => {
  await page.goto(`/?page=${randomUUID()}&person=ben-carter`);
  await page.getByRole("button", { name: "Write a closing" }).click();
  await page.keyboard.type("I can talk any afternoon.");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  const saved = page.getByRole("list", { name: "Paragraphs for letters" });
  await expect(saved.getByRole("textbox", { name: "Closing, English" })).toHaveValue(
    "I can talk any afternoon.",
  );
  await saved.getByRole("button", { name: "Options" }).click();
  await page.getByRole("menuitem", { name: "Write it in Spanish" }).click();
  await page.keyboard.type("Puedo hablar cualquier tarde.");
  await saved.getByRole("button", { name: "Options" }).click();
  await page.getByRole("menuitem", { name: "Remove the paragraph" }).click();
  await expect(saved.getByRole("listitem")).toHaveCount(0);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(saved.getByRole("textbox", { name: "Closing, Spanish" })).toHaveValue(
    "Puedo hablar cualquier tarde.",
  );
});

test("to start again leaves the letter as the app proposes it", async ({ page }) => {
  await open(page);
  const greeting = await part(page, "Greeting").inputValue();
  await expect(page.getByRole("button", { name: "Start the letter over" })).toHaveCount(0);
  await part(page, "Greeting").fill("Hello,");
  await part(page, "Why this company").fill(WHY);
  await page.getByRole("button", { name: "Start the letter over" }).click();
  await expect(part(page, "Greeting")).toHaveValue(greeting);
  await expect(part(page, "Why this company")).toHaveValue("");
  await expect(letter(page)).toBeFocused();
});

test("a narrow window shows the job, the CV or the letter, and each one stays where it was", async ({
  page,
}) => {
  await open(page);
  await page.setViewportSize({ width: 800, height: 560 });
  await part(page, "Why this company").fill(WHY);
  await page.getByRole("button", { name: "Job", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Backend developer" })).toBeVisible();
  await expect(letter(page)).toBeHidden();
  await page.getByRole("button", { name: "Cover letter", exact: true }).click();
  await expect(part(page, "Why this company")).toHaveValue(WHY);
});

test("the letter has no accessibility problem", async ({ page }) => {
  await open(page);
  await part(page, "Who you are").fill("I build payment systems.");
  const found = await new AxeBuilder({ page }).analyze();
  expect(found.violations).toEqual([]);
});
