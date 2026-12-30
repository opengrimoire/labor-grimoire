import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { openSettings, showPage } from "./shell";

const CV = `Inés Robledo
ines@example.com | 33 5550 0118

EXPERIENCIA
Cajera, Tienda Roble, 2018 - 2021
• Cobré a 200 clientes al día
`;
const PASTE = "Drop your CV here, or paste its text";

const field = (page: Page, name: string): Locator => page.getByRole("textbox", { name, exact: true });
const button = (page: Page, name: string): Locator => page.getByRole("button", { name, exact: true });
const company = (page: Page): Locator => field(page, "Company");

/** A PDF of one page, with more bytes than a browser sends after its page closed, and of every value. */
function pdf(): Buffer {
  const lines = [
    "Ines Robledo",
    "EXPERIENCE",
    "Cashier, Tienda Roble, 2018 - 2021",
    "Served 200 customers a day",
  ];
  const text = `BT /F 11 Tf 72 720 Td 16 TL ${lines.map((line) => `(${line}) Tj T*`).join(" ")} ET`;
  const picture = Buffer.from(Array.from({ length: 200_000 }, (_, at) => (at * 7) % 256)).toString("latin1");
  const stream = (content: string): string =>
    `<</Length ${String(content.length)}>>\nstream\n${content}\nendstream`;
  const objects = [
    "<</Type/Catalog/Pages 2 0 R>>",
    "<</Type/Pages/Kids[3 0 R]/Count 1>>",
    "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</F 5 0 R>>>>>>",
    stream(text),
    "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>",
    stream(picture),
  ];
  let file = "%PDF-1.4\n";
  const places = objects.map((object, index) => {
    const place = file.length;
    file += `${String(index + 1)} 0 obj\n${object}\nendobj\n`;
    return `${String(place).padStart(10, "0")} 00000 n \n`;
  });
  const table = file.length;
  const count = String(objects.length + 1);
  file += `xref\n0 ${count}\n0000000000 65535 f \n${places.join("")}`;
  file += `trailer\n<</Size ${count}/Root 1 0 R>>\nstartxref\n${String(table)}\n%%EOF`;
  return Buffer.from(file, "latin1");
}

/** Drags invented files from outside over the window, as a file manager does. */
async function drag(page: Page, event: "dragover" | "drop", files: Record<string, string>): Promise<void> {
  const data = await page.evaluateHandle((all) => {
    const transfer = new DataTransfer();
    for (const [name, text] of Object.entries(all)) transfer.items.add(new File([text], name));
    return transfer;
  }, files);
  await page.getByRole("main").dispatchEvent(event, { dataTransfer: data });
}

test("a pasted text becomes drafts, and undo takes them back", async ({ page }) => {
  await page.goto("/");
  await expect(button(page, "Read the text")).toBeDisabled();
  await field(page, PASTE).fill(CV);
  await button(page, "Read the text").click();
  await expect(company(page)).toHaveValue("Tienda Roble");
  await expect(button(page, "Confirm all")).toBeVisible();
  await button(page, "Undo").click();
  await expect(company(page)).toHaveCount(0);
  await expect(field(page, PASTE)).toHaveCount(0);
  await button(page, "Do it again").click();
  await expect(company(page)).toHaveValue("Tienda Roble");
});

test("a person without a CV starts at their name", async ({ page }) => {
  await page.goto("/");
  await button(page, "Start without a CV").click();
  await expect(field(page, "Your name")).toBeFocused();
});

test("a large PDF arrives as it is", async ({ page }) => {
  await page.goto("/");
  await page.locator("input[type=file]").setInputFiles({
    name: "cv.pdf",
    mimeType: "application/pdf",
    buffer: pdf(),
  });
  await expect(company(page)).toHaveValue("Tienda Roble");
  await expect(page.getByText("From cv.pdf").first()).toBeVisible();
});

test("a file dropped on any page opens the profile", async ({ page }) => {
  await page.goto("/");
  await showPage(page, "Find");
  await drag(page, "dragover", { "cv.txt": CV });
  await expect(page.getByText("Drop your CV", { exact: true })).toBeVisible();
  await drag(page, "drop", { "cv.txt": CV });
  await expect(page.getByText("Drop your CV", { exact: true })).toHaveCount(0);
  await expect(company(page)).toHaveValue("Tienda Roble");

  await openSettings(page);
  await drag(page, "drop", { "cv.txt": CV });
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("a file that cannot be read says why, and the pasted text stays", async ({ page }) => {
  await page.goto("/");
  await field(page, PASTE).fill(" . ");
  await button(page, "Read the text").click();
  await expect(page.getByRole("status")).not.toHaveText("");
  await expect(field(page, PASTE)).toHaveValue(" . ");
  await field(page, PASTE).fill(CV);
  await expect(page.getByRole("status")).toHaveText("");
  await drag(page, "drop", { "photo.png": "\u0089PNG\r\n\u001a\n\u0000\u0000" });
  await expect(page.getByRole("status")).toContainText("photo.png");
  await expect(page.getByRole("status")).toContainText("cannot read this type of file");
  await expect(field(page, PASTE)).toHaveValue(CV);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations.map(({ id }) => id)).toEqual([]);
});

test("of several files, the ones with a problem are named beside the drafts of the others", async ({
  page,
}) => {
  await page.goto("/");
  await drag(page, "drop", { "photo.png": "\u0089PNG\r\n\u001a\n\u0000\u0000", "cv.txt": CV });
  await expect(company(page)).toHaveValue("Tienda Roble");
  await expect(page.getByRole("status")).toContainText("photo.png");
  await button(page, "Close").click();
  await expect(page.getByRole("status")).toHaveCount(0);
});

test("another CV comes in from the profile, and the same one says that nothing is new", async ({ page }) => {
  await page.goto("/");
  await field(page, PASTE).fill(CV);
  await button(page, "Read the text").click();
  await expect(company(page)).toHaveValue("Tienda Roble");
  await button(page, "Add a CV").click();
  const dialog = page.getByRole("dialog", { name: "Add a CV" });
  await dialog.getByRole("textbox").fill(CV);
  await dialog.getByRole("button", { name: "Read the text" }).click();
  await expect(dialog.getByRole("status")).toContainText("already in your profile");
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations.map(({ id }) => id)).toEqual([]);
  await dialog
    .getByRole("textbox")
    .fill(`${CV}\nCajera principal, Tienda Sauce, 2021 - 2023\n• Abrí la tienda\n`);
  await dialog.getByRole("button", { name: "Read the text" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(company(page)).toHaveCount(2);
});
