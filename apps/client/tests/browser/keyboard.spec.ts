import { randomUUID } from "node:crypto";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { CV } from "./drafts";
import { paste } from "./postings";

const JOB = [
  "Shop lead",
  "Company: Pan Nube",
  "Guadalajara, Mexico",
  "",
  "Requirements",
  "- Experience with inventory",
  "- Experience with falconry",
].join("\n");

/** More stops than any page has between two places that a person needs. */
const MOST_STOPS = 120;

const button = (page: Page, name: RegExp | string): Locator =>
  page.getByRole("button", { name, exact: true });

/** What is wrong with the place of the keyboard: it is nowhere, or nobody can see where it is. */
function problemOfFocus(page: Page): Promise<string | undefined> {
  return page.evaluate(() => {
    const at = document.activeElement;
    if (!(at instanceof HTMLElement) || at === document.body) return undefined;
    const name = `${at.tagName} ${at.ariaLabel ?? at.textContent.slice(0, 40)}`;
    const { width, height, right, bottom } = at.getBoundingClientRect();
    if (width === 0 || height === 0 || right < 0 || bottom < 0) return `${name} is out of the page`;
    // A text field shows its caret.
    if (at.matches("input, textarea")) return undefined;
    return getComputedStyle(at).outlineStyle === "none" ? `${name} has no outline` : undefined;
  });
}

/** Goes to an element as a person without a pointer does, with one key after another. */
async function go(page: Page, target: Locator): Promise<void> {
  await expect(target.first()).toBeVisible();
  for (let stop = 0; stop < MOST_STOPS; stop += 1) {
    if (await target.first().evaluate((element) => element === document.activeElement)) return;
    await page.keyboard.press("Tab");
    expect(await problemOfFocus(page)).toBeUndefined();
  }
  throw new Error("The keyboard does not reach the element");
}

/** Goes to a button and presses it. The keyboard is then still somewhere, and not at the start of the page. */
async function press(page: Page, target: Locator): Promise<void> {
  await go(page, target);
  await page.keyboard.press("Enter");
  await expect.poll(() => page.evaluate(() => document.activeElement === document.body)).toBe(false);
}

test("a person without a pointer goes from an empty app to a sent application", async ({ page }) => {
  await page.goto(`/?page=${randomUUID()}`);
  await go(page, page.getByRole("textbox", { name: "Drop your CV here, or paste its text" }));
  await page.keyboard.insertText(CV);
  await press(page, button(page, "Read the text"));
  await press(page, button(page, "Confirm all"));
  for (const found of ["Name:", "Email:"]) {
    const question = page.locator("[data-question]").filter({ hasText: found });
    await press(page, question.getByRole("button", { name: "Use", exact: true }));
    await expect(question).toHaveCount(0);
  }
  await expect(page.getByRole("textbox", { name: "Email", exact: true })).toHaveValue(
    "nora.quintana@example.com",
  );
  await press(page, button(page, "Done"));

  await press(page, button(page, "Jobs"));
  await paste(page, JOB);
  const row = page.getByRole("grid").getByRole("row").filter({ hasText: "Pan Nube" });
  await press(page, row);
  await expect(page.locator("[data-page] img")).toHaveCount(1);

  const note = page.locator("[data-note]").filter({ hasText: "falconry" });
  await press(page, note.locator("[aria-pressed]"));
  await press(page, note.getByRole("button", { name: "Add a fact" }));
  await page.keyboard.type("Falconry");
  await page.keyboard.press("Enter");
  await expect(note.locator("[aria-pressed]")).toContainText("On the CV");

  await press(page, button(page, "Save the CV"));
  await page.keyboard.press("Enter");
  await expect(page.getByText(/Nora Quintana.*\.pdf/u).first()).toBeVisible();

  await press(page, button(page, "Answers"));
  await press(page, button(page, "Prepare"));
  await expect(button(page, "Prepare")).toHaveCount(0);
  await expect(page.getByRole("group", { name: /^(Preparing|Needs you)$/u })).toBeFocused();
  await press(page, button(page, "I sent it"));
  await expect(page.getByRole("group", { name: "Sent", exact: true })).toBeFocused();

  await press(page, button(page, "All jobs"));
  await press(page, row.getByRole("button", { name: /Sent/u }));
  await page.keyboard.press("t");
  await expect(page.getByRole("menuitem", { name: "They replied" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(row).toContainText("In contact");
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(row).toContainText("Sent");
});
