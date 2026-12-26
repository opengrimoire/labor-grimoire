import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { openAgain } from "./again";
import { askCore, askTravel } from "./forms";
import { addJobs, paste, posting } from "./postings";

const field = (page: Page): Locator =>
  page.getByRole("textbox", { name: "Paste the text or the link of a job here" });
const rows = (page: Page): Locator => page.getByRole("grid", { name: "Jobs" }).locator("tbody tr");
const heading = (page: Page, name: string): Locator => page.getByRole("heading", { level: 1, name });

const CASHIER =
  "Cashier\nTienda Luna\nPuebla\n\nRequirements\n- Two years of experience with a cash register\n";
const BAKER = "Baker\nPan Nube\nToluca\n\nRequirements\n- Can start at 5 in the morning\n";

async function open(page: Page): Promise<void> {
  await page.goto(`/?page=${randomUUID()}&person=ben-carter`);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(field(page)).toBeVisible();
}

test("a pasted job is in the list at once, also when the focus is not in the field", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await field(page).focus();
  await paste(page, BAKER);
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText("Baker");
  await expect(field(page)).toHaveValue("");
  await openAgain(page);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(rows(page)).toHaveCount(2);
});

test("the text of a job that is there already opens it", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await field(page).fill(CASHIER);
  await page.getByRole("button", { name: "Add the job" }).click();
  await expect(heading(page, "Cashier")).toBeVisible();
  await expect(heading(page, "Cashier")).toBeFocused();
  await page.getByRole("button", { name: "All jobs" }).click();
  await expect(rows(page)).toHaveCount(1);
  await expect(field(page)).toHaveValue("");
});

const links = (page: Page): Locator => page.getByRole("list", { name: "Links that you pasted" });
const SITE = "https://casanube.example.mx";

test("a pasted link brings its job, and the field is free while the site answers", async ({ page }) => {
  await open(page);
  await paste(page, "https://silent.example.com/jobs/1");
  await expect(field(page)).toHaveValue("");
  await expect(links(page).getByRole("listitem")).toContainText("silent.example.com/jobs/1 Reading the page");
  await paste(page, `${SITE}/vacantes/panadera\n${SITE}/vacantes/almacen\n`);
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).filter({ hasText: "Panadera o panadero" })).toContainText("Casa Nube");
  await expect(rows(page).filter({ hasText: "Auxiliar de almacén" })).toHaveCount(1);
  await expect(links(page).getByRole("listitem")).toHaveCount(1);
  // The link stays while the person looks at another page.
  await page.getByRole("button", { name: "Profile", exact: true }).click();
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await links(page).getByRole("button", { name: "Remove this link" }).click();
  await expect(links(page)).toHaveCount(0);
  await expect(field(page)).toBeFocused();
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(rows(page)).toHaveCount(1);
});

test("a link without a job says why, and what to do", async ({ page }) => {
  await open(page);
  await paste(
    page,
    [
      "https://www.linkedin.com/jobs/view/1",
      `${SITE}/entrar`,
      `${SITE}/vacantes/ninguna`,
      "https://busy.example.com/jobs/1",
    ].join("\n"),
  );
  const items = links(page).getByRole("listitem");
  await expect(items.nth(0)).toContainText("LinkedIn does not let apps read its pages.");
  await expect(items.nth(1)).toContainText("The app could not find a job posting there.");
  await expect(items.nth(2)).toContainText("This page does not exist, or the job is closed.");
  await expect(items.nth(3)).toContainText("The site is too busy now.");
  await expect(rows(page)).toHaveCount(0);
  await expect(links(page).getByRole("button", { name: "Try again" })).toHaveCount(1);
  const again = items.nth(3).getByRole("button", { name: "Try again" });
  await again.focus();
  await page.keyboard.press("Enter");
  await expect(items.nth(3)).toContainText("The site is too busy now.");
  await expect(again).toBeFocused();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
});

test("a link of a job that is there already says so, and opens it", async ({ page }) => {
  await open(page);
  await paste(page, `${SITE}/vacantes/panadera`);
  await expect(rows(page)).toHaveCount(1);
  await expect(links(page)).toHaveCount(0);
  await paste(page, `${SITE}/vacantes/panadera`);
  await expect(links(page)).toContainText("This job is already in your list.");
  await links(page).getByRole("button", { name: "Open the job" }).click();
  await expect(heading(page, "Panadera o panadero")).toBeFocused();
  await page.getByRole("button", { name: "All jobs" }).click();
  await expect(links(page)).toHaveCount(0);
});

test("too many links, and a text without a job, stay in the field with the reason", async ({ page }) => {
  await open(page);
  await field(page).focus();
  const many = Array.from({ length: 51 }, (_, at) => `${SITE}/${String(at)}`).join("\n");
  await paste(page, many);
  await expect(page.getByText("This has too many links at once. Paste at most 50.")).toBeVisible();
  await expect(field(page)).toHaveValue(many);
  await field(page).fill("a".repeat(100_001));
  await expect(page.getByText("This has too many links at once.")).toHaveCount(0);
  await page.getByRole("button", { name: "Add the job" }).click();
  await expect(page.getByText("This text is much longer than a job.")).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
});

test("a job is opened and removed with the keyboard, and undo brings it back", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await paste(page, BAKER);
  await expect(rows(page)).toHaveCount(2);
  await rows(page).first().focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(heading(page, "Cashier")).toBeVisible();
  await expect(heading(page, "Cashier")).toBeFocused();
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await rows(page).first().focus();
  // The checkbox, the state and the menu of the row.
  for (let stop = 0; stop < 3; stop += 1) await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menuitem", { name: "Remove" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toBeFocused();
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText("Baker");
});

test("the keyboard goes back to the row of the job", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await paste(page, BAKER);
  await expect(rows(page)).toHaveCount(2);
  await rows(page).last().focus();
  await page.keyboard.press("Enter");
  await expect(heading(page, "Cashier")).toBeFocused();
  await page.getByRole("button", { name: "All jobs" }).focus();
  await page.keyboard.press("Enter");
  await expect(rows(page).last()).toBeFocused();
});

test("a text that is added twice at once is one job, and the list stays", async ({ page }) => {
  await open(page);
  await field(page).fill(CASHIER);
  await page.getByRole("button", { name: "Add the job" }).dblclick();
  await expect(rows(page)).toHaveCount(1);
  await expect(field(page)).toHaveValue("");
  await expect(heading(page, "Cashier")).toHaveCount(0);
});

test("undo on the page of the jobs goes to the profile when the last step was there", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Profile", exact: true }).click();
  const name = page.getByRole("textbox", { name: "Your name", exact: true });
  await name.fill("Ben Carter Jr.");
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(name).toHaveValue("Ben Carter");
});

test("the list and the page of a job have no accessibility problem", async ({ page }) => {
  await open(page);
  await paste(page, posting("ben-carter-1"));
  await expect(rows(page)).toHaveCount(1);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await rows(page).first().click();
  await expect(heading(page, "Developer Advocate, Payments Platform")).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

const state = (row: Locator, name: string): Locator => row.getByRole("button", { name, exact: true });

/** Opens the list with some jobs, each with a form of one question that the person did not answer. */
async function openPrepared(page: Page, texts: readonly string[]): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, texts);
  await askTravel(page, id);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(rows(page)).toHaveCount(texts.length);
}

test("the app prepares the jobs that the person selects, and only those", async ({ page }) => {
  await openPrepared(page, [CASHIER, BAKER, posting("ben-carter-1")]);
  const bar = page.getByRole("region", { name: "Selected jobs" });
  await expect(bar).toHaveCount(0);
  await rows(page).nth(1).getByRole("checkbox").check();
  await rows(page).last().focus();
  await page.keyboard.press("Space");
  await expect(bar).toContainText("Selected: 2");
  await bar.getByRole("button", { name: "Prepare 2" }).click();
  await expect(bar).toHaveCount(0);
  await expect(rows(page).last()).toBeFocused();
  for (const at of [1, 2])
    await expect(state(rows(page).nth(at), "Needs you")).toBeVisible({ timeout: 20_000 });
  await expect(state(rows(page).first(), "Saved")).toBeVisible();
  await page.getByRole("checkbox", { name: "Select all" }).check();
  await expect(bar).toContainText("Selected: 3");
  await page.keyboard.press("Escape");
  await expect(bar).toHaveCount(0);
});

test("the state of a job changes in its row, and goes back", async ({ page }) => {
  await openPrepared(page, [CASHIER]);
  const row = rows(page).first();
  await state(row, "Saved").click();
  await expect(page.getByRole("menuitem")).toHaveText(["Prepare", "I sent it", "I do not want this job"]);
  await page.getByRole("menuitem", { name: "I sent it" }).click();
  await state(row, "Sent").click();
  await page.getByRole("menuitem", { name: "They replied" }).click();
  await state(row, "In contact").click();
  await page.getByRole("menuitem", { name: "They said no" }).click();
  await state(row, "They said no").click();
  await expect(page.getByRole("menuitem")).toHaveText(["Go back to the previous status"]);
  await page.keyboard.press("Enter");
  await expect(state(row, "In contact")).toBeVisible();
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(state(row, "They said no")).toBeVisible();
  await expect(heading(page, "Jobs")).toBeVisible();
});

test("an answer in one job changes the state of the others in the list", async ({ page }) => {
  await openPrepared(page, [CASHIER, BAKER]);
  await page.getByRole("checkbox", { name: "Select all" }).check();
  await page.getByRole("button", { name: "Prepare 2" }).click();
  for (const at of [0, 1])
    await expect(state(rows(page).nth(at), "Needs you")).toBeVisible({ timeout: 20_000 });
  await rows(page).first().press("Enter");
  await page.getByRole("button", { name: "Answers", exact: true }).click();
  const travel = page.getByRole("group", { name: "Questions of the form" }).getByRole("listitem");
  await travel.getByRole("button").first().click();
  await travel.getByRole("combobox").click();
  await page.getByRole("option", { name: "Yes", exact: true }).click();
  await expect(travel.getByRole("button", { name: /^Copy/u })).toBeVisible();
  await page.getByRole("button", { name: "All jobs" }).click();
  for (const at of [0, 1]) await expect(state(rows(page).nth(at), "Ready")).toBeVisible();
});

test("a job whose files cannot be made says why in its row", async ({ page }) => {
  await openPrepared(page, [CASHIER]);
  const id = new URL(page.url()).searchParams.get("page") ?? "";
  await askCore(page, id, "change", {
    changes: [{ change: "write_detail", detail: "name", text: "Ben Carter \u{1F9C1}" }],
    writing: null,
  });
  await state(rows(page).first(), "Saved").click();
  await page.getByRole("menuitem", { name: "Prepare" }).click();
  await expect(rows(page).first()).toContainText("A PDF cannot show one of the characters", {
    timeout: 20_000,
  });
  await expect(state(rows(page).first(), "Needs you")).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

test("the list shows the jobs with the typed words, and a button changes only those", async ({ page }) => {
  await openPrepared(page, [CASHIER, BAKER]);
  const search = page.getByRole("searchbox", { name: "Find in your jobs" });
  const bar = page.getByRole("region", { name: "Selected jobs" });
  await page.getByRole("checkbox", { name: "Select all" }).check();
  await search.fill("bak");
  await expect(rows(page)).toHaveCount(1);
  await expect(bar).toContainText("Selected: 1");
  await search.fill("nurse");
  await expect(page.getByText("No job has these words.")).toBeVisible();
  await expect(bar).toHaveCount(0);
  await search.fill("bak");
  await rows(page).first().click();
  await expect(heading(page, "Baker")).toBeVisible();
  await page.getByRole("button", { name: "All jobs" }).click();
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toBeFocused();
  await expect(search).toHaveValue("bak");
});

test("a long list draws its rows when they come near, and the keyboard reaches the last one", async ({
  page,
}) => {
  test.slow();
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  const texts = Array.from({ length: 450 }, (_, at) => `Cook ${String(at)}\n\nRequirements\n- Likes soup\n`);
  await addJobs(page, id, texts);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(rows(page)).toHaveCount(200);
  await expect(page.getByRole("grid", { name: "Jobs" })).toHaveAttribute("aria-rowcount", "451");
  await rows(page).nth(199).scrollIntoViewIfNeeded();
  await expect(rows(page)).toHaveCount(400);
  await rows(page).first().focus();
  await page.keyboard.press("End");
  await expect(rows(page)).toHaveCount(450);
  await expect(rows(page).last()).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(heading(page, "Cook 0")).toBeVisible();
  await page.getByRole("button", { name: "All jobs" }).click();
  await expect(rows(page).last()).toBeFocused();
});

const AGAIN = "Night cook\nCompany: Casa Lumbre\n\nRequirements\n- Experience with a grill\n";

test("the page of a job says what the person did at the company before", async ({ page }) => {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [AGAIN.replace("Night cook", "Waiter"), `${AGAIN}- Works on Sundays\n`, AGAIN]);
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
  await askCore(page, id, "happen", { ids: [jobs[2]?.id], happened: { event: "send", on: null } });
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(rows(page)).toHaveCount(3);
  await rows(page).first().click();
  const company = page.getByRole("region", { name: "This company" });
  await expect(company).toContainText("The same job is also saved as:");
  await expect(company).toContainText("You applied here before:");
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await company.getByRole("button", { name: "Waiter, Casa Lumbre" }).click();
  await expect(heading(page, "Waiter")).toBeFocused();
  await expect(company).toHaveCount(0);
});

test("the list is saved as a table, and a place that refuses it says what to do", async ({ page }) => {
  await open(page);
  const save = page.getByRole("button", { name: "Save the list (CSV)" });
  await expect(save).toHaveCount(0);
  await paste(page, CASHIER);
  await save.click();
  await expect(page.getByText(/^Saved as Jobs \d{4}-\d\d-\d\d\.csv$/)).toBeVisible();
  await page.goto(`/?page=${randomUUID()}&person=ben-carter&save=refused`);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await paste(page, CASHIER);
  await save.click();
  await expect(page.getByRole("alert").filter({ hasText: "choose another folder" })).toBeVisible();
  await expect(page.getByText("Saved as")).toHaveCount(0);
});
