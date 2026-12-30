import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { addJobs } from "./postings";
import { closeSettings, openSettings, showPage } from "./shell";

const JOB = [
  "Backend developer",
  "Company: Marrow Pay",
  "Austin, Texas, United States",
  "",
  "Requirements",
  "- Experience with Python",
].join("\n");
const KEY = "an-invented-key";

const button = (page: Page | Locator, name: string): Locator =>
  page.getByRole("button", { name, exact: true });
const dialog = (page: Page): Locator => page.getByRole("dialog");
const settings = (page: Page): Locator =>
  page.getByRole("region", { name: "Connect an AI with your own key" });

/** Opens the settings with the help on. */
async function begin(page: Page): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  await openSettings(page, "AI help");
  await page.getByRole("switch", { name: "Offer AI help" }).click();
}

/** Types a server in its form. */
async function connect(page: Page, address: string, key: string): Promise<void> {
  await settings(page).getByRole("textbox", { name: "Address" }).fill(address);
  await settings(page).getByLabel("Key", { exact: true }).fill(key);
  await button(settings(page), "Connect").click();
}

async function choose(page: Page, model: string): Promise<void> {
  await settings(page).getByRole("combobox", { name: "Model" }).click();
  await page.getByRole("option", { name: model }).click();
  await expect(settings(page).getByRole("combobox", { name: "Model" })).toContainText(model);
}

/** Closes the settings, and opens the job. */
async function openJob(page: Page): Promise<void> {
  await closeSettings(page);
  await showPage(page, "Jobs");
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Marrow Pay" }).click();
}

/** Opens the window of a request over the CV of the open job. */
async function reword(page: Page): Promise<void> {
  await button(page, "Reword with an AI").click();
  await expect(dialog(page)).toBeVisible();
}

test("a server is connected in the settings, and its key does not come back", async ({ page }) => {
  await begin(page);
  await connect(page, "http://models.example", KEY);
  await expect(settings(page).getByText(/must start with https/u)).toBeVisible();
  await connect(page, "https://nobody.example", KEY);
  await expect(settings(page).getByText(/cannot connect to the service/u)).toBeVisible();
  await connect(page, "https://models.example", "wrong-key");
  await expect(settings(page).getByText("The service does not accept the key.")).toBeVisible();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);

  await connect(page, "https://models.example", KEY);
  await expect(settings(page).getByText("Connected to models.example.")).toBeVisible();
  await expect(settings(page).getByText("only until it closes")).toBeVisible();
  await choose(page, "Good");
  expect(await page.content()).not.toContain(KEY);
  await button(settings(page), "Change the key").click();
  await expect(settings(page).getByLabel("Key", { exact: true })).toHaveValue("");
  await expect(settings(page).getByRole("textbox", { name: "Address" })).toHaveValue(
    "https://models.example/v1",
  );
  await button(settings(page), "Cancel").click();

  // With an empty field, the same server keeps its key and its model.
  await button(settings(page), "Change the key").click();
  await expect(settings(page).getByText("Leave it empty to keep the key that the app has.")).toBeVisible();
  await button(settings(page), "Connect").click();
  await expect(settings(page).getByText("Connected to models.example.")).toBeVisible();
  await expect(settings(page).getByRole("combobox", { name: "Model" })).toContainText("Good");

  // The page of now has no list, and the model is still there.
  await closeSettings(page);
  await showPage(page, "Profile");
  await openSettings(page, "AI help");
  await button(settings(page), "Disconnect").click();
  await expect(button(settings(page), "Connect")).toBeVisible();
});

test("the app sends the text only after a press, and its proposals stand on the page", async ({ page }) => {
  const sent: string[] = [];
  page.on("request", (request) => {
    const body = request.postData() ?? "";
    if (body.includes('"send_help"')) sent.push(body);
  });
  await begin(page);
  await connect(page, "https://models.example", KEY);
  await choose(page, "Good");
  await openJob(page);
  await reword(page);
  await expect(
    dialog(page).getByText(/sends this text to models\.example, for the model Good/u),
  ).toBeVisible();
  await expect(button(dialog(page), "Copy")).toBeVisible();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  expect(sent).toHaveLength(0);
  await button(dialog(page), "Send to models.example").click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator('[data-offer="fact"]')).toHaveCount(1);
  expect(sent).toHaveLength(1);
});

test("a sending can stop, and a useless answer says so and leads to the settings", async ({ page }) => {
  await begin(page);
  await connect(page, "https://models.example", KEY);
  await choose(page, "Slow");
  await openJob(page);
  await reword(page);
  await button(dialog(page), "Send to models.example").click();
  await expect(dialog(page).getByRole("status")).toHaveText(/The model is writing/u);
  await button(dialog(page), "Stop").click();
  await expect(dialog(page).getByRole("status")).toHaveText("");
  await expect(dialog(page).getByRole("alert")).toHaveCount(0);
  // Closing the window ends a sending too.
  await button(dialog(page), "Send to models.example").click();
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);

  await openSettings(page, "AI help");
  await choose(page, "Chatty");
  await closeSettings(page);
  await reword(page);
  await button(dialog(page), "Send to models.example").click();
  await expect(dialog(page).getByRole("alert")).toHaveText(/nothing that the app can use/u);
  await button(dialog(page), "Open Settings").click();
  await choose(page, "Poor");
  await closeSettings(page);
  await reword(page);
  await button(dialog(page), "Send to models.example").click();
  await expect(dialog(page).getByRole("alert")).toHaveText(/no credit left/u);
});
