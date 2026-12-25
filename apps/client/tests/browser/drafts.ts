import { randomUUID } from "node:crypto";
import { expect, type Page } from "@playwright/test";

/** A file of an invented person, whose facts nobody confirmed. */
const RESUME = {
  basics: {
    name: "Elena Prado",
    email: "elena.prado@example.com",
    summary: "Cashier who likes busy stores.",
  },
  work: [
    {
      name: "Tienda Luna",
      position: "Cashier",
      startDate: "2019-03",
      highlights: ["Served about 200 customers a day", "Closed the register every night"],
    },
  ],
  skills: [{ name: "Excel" }, { name: "Inventory" }],
};

/** Opens the profile of a person who just brought a file. */
export async function openDrafts(page: Page): Promise<void> {
  const id = randomUUID();
  const input = { name: "resume.json", data: Buffer.from(JSON.stringify(RESUME)).toString("base64") };
  const answer = await page.request.post("/core", {
    data: { page: { id, person: null, not_kept: null }, command: "receive", input },
  });
  expect(answer.ok(), await answer.text()).toBe(true);
  await page.goto(`/?page=${id}`);
  await expect(page.getByText("resume.json").first()).toBeVisible();
}
