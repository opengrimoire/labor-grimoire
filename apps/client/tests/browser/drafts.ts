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

/** A CV of an invented person. Nothing in it says which name of a job is the position. */
export const CV = `Nora Quintana
nora.quintana@example.com | 33 5550 0142
Guadalajara, Mexico

SUMMARY
Shop lead who likes clear shelves and short queues.

WORK EXPERIENCE
Lumbre    2020 - 2022
Varela
- Closed the desk every night
- Trained four new people

Almena    2017 - 2019
Robledal
- Counted the stock each month

EDUCATION
Dalia 7    2011 - 2014

SKILLS
Excel, Inventory, Point of sale

LANGUAGES
Spanish: native
English: B1

INTERESTS
Mountain bikes and old radios

REFERENCES
On request
`;

/** The same CV some years later. */
export const LATER_CV = CV.replace("2020 - 2022", "2020 - 2024").replace("English: B1", "English: B2");

/** Gives a file to the core of a page. */
export async function bring(page: Page, id: string, name: string, text: string): Promise<void> {
  const input = { name, data: Buffer.from(text).toString("base64") };
  const answer = await page.request.post("/core", {
    data: { page: { id, person: null, not_kept: null }, command: "receive", input },
  });
  expect(answer.ok(), await answer.text()).toBe(true);
}

/** Opens the profile of a person who just brought a file. */
export async function openDrafts(page: Page): Promise<void> {
  const id = randomUUID();
  await bring(page, id, "resume.json", JSON.stringify(RESUME));
  await page.goto(`/?page=${id}`);
  await expect(page.getByText("resume.json").first()).toBeVisible();
}

/** Opens the profile of a person who just brought a CV with open questions. Gives the name of the page. */
export async function openReview(page: Page): Promise<string> {
  const id = randomUUID();
  await bring(page, id, "nora.txt", CV);
  await page.goto(`/?page=${id}`);
  await expect(page.getByText("nora.txt").first()).toBeVisible();
  return id;
}
