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

/** An invented person who never had a job. */
export const WITHOUT_JOBS = {
  basics: { name: "Iker Sandoval", email: "iker.sandoval@example.com" },
  education: [
    { institution: "Preparatoria 9", area: "High school", startDate: "2022-08", endDate: "2025-06" },
  ],
  skills: [{ name: "Excel" }],
};

const LONG_ROLE =
  "Regional coordinator of preventive maintenance, spare parts and contractor safety for the northern and western distribution centers";

/** An invented person with 12 jobs in 20 years, and names that are as long as they can be in real life. */
export const TWELVE_JOBS = {
  basics: {
    name: "Maximiliana Montserrat Villavicencio Echeverría de la Torre",
    email: "maximiliana.montserrat.villavicencio.echeverria@correspondence.example.com",
    url: "https://example.com/people/maximiliana-montserrat-villavicencio-echeverria/portfolio/maintenance",
  },
  work: Array.from({ length: 12 }, (_, at) => ({
    name:
      at === 0
        ? "Consolidated Warehousing and Cold Chain Logistics of the North"
        : `Invented plant ${String(at)}`,
    position: at === 0 ? LONG_ROLE : `Maintenance technician ${String(at)}`,
    startDate: `${String(2024 - Math.floor((at * 20) / 12))}-02`,
    endDate: `${String(2025 - Math.floor((at * 20) / 12))}-01`,
    highlights: ["Kept the conveyor belts running", "Wrote the checklists of the night shift"],
  })),
  skills: [{ name: "Welding" }, { name: "Electromechanicalpreventivemaintenanceplanning" }],
};

/** Opens the profile of a person whose file is a JSON Resume. */
export async function openResume(page: Page, resume: object): Promise<void> {
  const id = randomUUID();
  await bring(page, id, "resume.json", JSON.stringify(resume));
  await page.goto(`/?page=${id}`);
  await expect(page.getByText("resume.json").first()).toBeVisible();
}

/** Makes the text as large as a person can ask for in the settings of the system. */
export async function enlargeText(page: Page): Promise<void> {
  const session = await page.context().newCDPSession(page);
  await session.send("Page.setFontSizes", { fontSizes: { standard: 32, fixed: 26 } });
}
