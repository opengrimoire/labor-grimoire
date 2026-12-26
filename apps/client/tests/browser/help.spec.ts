import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { openReview } from "./drafts";
import { receiveForm } from "./forms";
import { addJobs } from "./postings";

const JOB = [
  "Backend developer",
  "Company: Marrow Pay",
  "Austin, Texas, United States",
  "",
  "Requirements",
  "- Experience with Python",
  "",
  "On a normal day you talk with the shops that use our tools.",
].join("\n");

const button = (page: Page | Locator, name: string): Locator =>
  page.getByRole("button", { name, exact: true });
const offers = (page: Page, kind: string): Locator => page.locator(`[data-offer="${kind}"]`);
const dialog = (page: Page): Locator => page.getByRole("dialog");

/** Turns the help on in the settings. */
async function turnOn(page: Page): Promise<void> {
  await button(page, "Settings").click();
  await page.getByRole("checkbox", { name: "Offer AI help" }).check();
}

/** Opens the job at Marrow Pay with the help on. */
async function openJob(page: Page, hasForm = false): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  if (hasForm) await receiveForm(page, id);
  await turnOn(page);
  await button(page, "Jobs").click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Marrow Pay" }).click();
  await expect(page.locator("[data-page] img")).toHaveCount(1);
}

interface Asked {
  readonly text: string;
  /** The name of the request, which each answer repeats. */
  readonly code: string;
  /** The numbered facts or lines, by their number. */
  readonly numbered: ReadonlyMap<number, string>;
}

/** Reads the text that the person copies. */
async function asked(page: Page): Promise<Asked> {
  const text = await dialog(page).getByRole("region", { name: "Text for the chat" }).innerText();
  const code = /=== (\S+) ===/u.exec(text)?.[1] ?? "";
  expect(code).not.toBe("");
  const found = [...text.matchAll(/^(\d+)[.:] (.+)$/gmu)];
  return { text, code, numbered: new Map(found.map(([, at, said]) => [Number(at), said ?? ""])) };
}

/** Pastes an answer, with the words that a chat likes to write around it. */
async function answer(page: Page, code: string, rest: object): Promise<void> {
  const json = JSON.stringify({ request: code, ...rest }, null, 2);
  await dialog(page)
    .getByRole("textbox", { name: "Answer from the chat" })
    .fill(`Sure! Here it is:\n\n\`\`\`json\n${json}\n\`\`\`\nTell me if you want changes.`);
  await button(dialog(page), "Read the answer").click();
}

test("with the help off no page offers it, and turning it off takes its proposals away", async ({ page }) => {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  await button(page, "Jobs").click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Marrow Pay" }).click();
  await expect(page.locator("[data-page] img")).toHaveCount(1);
  await expect(page.getByRole("button", { name: /\bAI\b/u })).toHaveCount(0);

  await turnOn(page);
  await button(page, "Jobs").click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Marrow Pay" }).click();
  await button(page, "Reword with an AI").click();
  const { code } = await asked(page);
  await answer(page, code, { lines: [{ fact: 1, text: "Built things" }] });
  await expect(offers(page, "fact")).toHaveCount(1);

  await button(page, "Settings").click();
  await page.getByRole("checkbox", { name: "Offer AI help" }).uncheck();
  await button(page, "Jobs").click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Marrow Pay" }).click();
  await expect(page.locator("[data-page] img")).toHaveCount(1);
  await expect(page.locator("[data-offer]")).toHaveCount(0);
  await expect(page.getByRole("button", { name: /\bAI\b/u })).toHaveCount(0);
});

test("the person sees the text that leaves, and it has no contact details", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await openJob(page);
  await button(page, "Reword with an AI").click();
  const { text } = await asked(page);
  expect(text).toContain("Experience with Python");
  expect(text).not.toMatch(/Ben Carter|ben\.carter|@example\.com/u);
  await button(dialog(page), "Copy").click();
  await expect(button(dialog(page), "Copied")).toBeVisible();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  expect(copied.trim()).toBe(text.trim());
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
});

test("a wrong answer says what to do, and the window waits for a better one", async ({ page }) => {
  await openJob(page);
  await button(page, "Reword with an AI").click();
  const { code, numbered } = await asked(page);
  const field = dialog(page).getByRole("textbox", { name: "Answer from the chat" });
  const says = async (said: string, reason: RegExp): Promise<void> => {
    await field.fill(said);
    await button(dialog(page), "Read the answer").click();
    await expect(dialog(page).getByText(reason)).toBeVisible();
  };
  await says("I cannot help with that.", /not the answer that the text asks for/u);
  await says(`{"request":"${code}","lines":[{"fact":1,"te`, /stops before its end/u);
  await says('{"request":"zzzzzz","lines":[{"fact":1,"text":"Built"}]}', /answers another request/u);
  const same = numbered.get(1)?.replace(/ \([^()]*\)$/u, "") ?? "";
  await says(JSON.stringify({ request: code, lines: [{ fact: 1, text: same }] }), /nothing new/u);
  await answer(page, code, { lines: [{ fact: 1, text: "Built things" }] });
  await expect(dialog(page)).toHaveCount(0);
  await expect(offers(page, "fact")).toHaveCount(1);
});

test("a claim without a fact blocks a proposal until the person takes it out", async ({ page }) => {
  await openJob(page);
  await button(page, "Reword with an AI").click();
  const { code } = await asked(page);
  await answer(page, code, {
    lines: [
      { fact: 1, text: "Built things for 975 shops" },
      { fact: 2, text: "Wrote things" },
    ],
  });
  const first = offers(page, "fact").first();
  await expect(first.getByText("Not in your profile:")).toBeVisible();
  await expect(first.locator("q")).toHaveText(["975"]);
  await expect(button(first, "Use")).toHaveCount(0);
  await first.getByRole("textbox", { name: "Proposed text" }).fill("Built things for shops");
  await expect(first.getByText("Not in your profile:")).toHaveCount(0);
  await button(first, "Use").click();
  await expect(offers(page, "fact")).toHaveCount(1);
  await expect(dialog(page)).toHaveCount(0);

  // The job stays on the page, and one undo takes the words back.
  await button(page, "Profile").click();
  const written = page.locator("textarea, input").filter({ visible: true });
  const values = (): Promise<string[]> =>
    written.evaluateAll((all) =>
      all.map((one) =>
        one instanceof HTMLTextAreaElement || one instanceof HTMLInputElement ? one.value : "",
      ),
    );
  await expect.poll(values).toContain("Built things for shops");
  await button(page, "Undo").click();
  await expect.poll(values).not.toContain("Built things for shops");
});

test("what is true becomes a fact, and then the proposal can be used", async ({ page }) => {
  await openJob(page);
  await button(page, "Reword with an AI").click();
  const { code } = await asked(page);
  await answer(page, code, { lines: [{ fact: 1, text: "Built things for 975 shops" }] });
  const offer = offers(page, "fact").first();
  await button(offer, "It is true, add it").click();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  await offer.getByRole("button", { name: /^Add/u }).click();
  await expect(offer.getByText("Not in your profile:")).toHaveCount(0);
  await button(offer, "Use").click();
  await expect(offers(page, "fact")).toHaveCount(0);
});

test("a consent has no way to become a fact", async ({ page }) => {
  await openJob(page);
  await button(page, "Reword with an AI").click();
  const { code } = await asked(page);
  await answer(page, code, { lines: [{ fact: 1, text: "I agree to the privacy policy" }] });
  const offer = offers(page, "fact").first();
  await expect(offer.getByText("Only you can say this:")).toBeVisible();
  await expect(button(offer, "It is true, add it")).toHaveCount(0);
  await expect(button(offer, "Use")).toHaveCount(0);
  await button(offer, "Discard").click();
  await expect(offers(page, "fact")).toHaveCount(0);
});

test("a drafted opening of the letter stands under its part until the person uses it", async ({ page }) => {
  await openJob(page);
  await button(page, "Cover letter").click();
  await button(page, "Draft with an AI").click();
  const { code } = await asked(page);
  await answer(page, code, {
    parts: [{ part: "opening", text: "I like tools that are easy to use.", facts: [1] }],
  });
  const offer = offers(page, "letter");
  await expect(offer.getByText("From these facts:")).toBeVisible();
  const letter = page.getByRole("group", { name: "Cover letter", exact: true });
  const texts = (): Promise<string[]> =>
    letter
      .locator("textarea")
      .evaluateAll((all) => all.map((one) => (one instanceof HTMLTextAreaElement ? one.value : "")));
  await button(offer, "Use").click();
  await expect(offers(page, "letter")).toHaveCount(0);
  await expect.poll(texts).toContain("I like tools that are easy to use.");
});

test("what the person writes after a proposal stays", async ({ page }) => {
  await openJob(page);
  await button(page, "Cover letter").click();
  await button(page, "Draft with an AI").click();
  const { code } = await asked(page);
  await answer(page, code, {
    parts: [{ part: "opening", text: "I like tools that are easy to use.", facts: [1] }],
  });
  const offer = offers(page, "letter");
  const opening = page
    .getByRole("group", { name: "Cover letter", exact: true })
    .getByRole("textbox", { name: "Who you are" });
  await expect(offer).toBeVisible();
  await opening.fill("I wrote this myself.");
  await opening.blur();
  await button(offer, "Use").click();
  await expect(offer.getByText("This changed after you asked. Ask again.")).toBeVisible();
  await expect(opening).toHaveValue("I wrote this myself.");
});

test("a model that has too few facts says what to do", async ({ page }) => {
  await openJob(page, true);
  await button(page, "Answers").click();
  const questions = page.getByRole("group", { name: "Questions of the form" });
  await questions.getByRole("button", { name: /: Why do you want to work here\?$/u }).click();
  await page.getByRole("menuitem", { name: "Draft with an AI" }).click();
  const { code } = await asked(page);
  await answer(page, code, { text: "", facts: [] });
  await expect(dialog(page).getByText(/facts of your profile are not enough/u)).toBeVisible();
});

test("only an open question gets a draft, and it stands under its answer", async ({ page }) => {
  await openJob(page, true);
  await button(page, "Answers").click();
  const questions = page.getByRole("group", { name: "Questions of the form" });
  await expect(questions).toBeVisible();
  const why = "Why do you want to work here?";
  const salary = questions.getByRole("button", { name: "More: What is your expected annual salary?" });
  await expect(salary).toHaveCount(0);
  await questions.getByRole("button", { name: new RegExp(`: ${why.replace("?", "\\?")}$`, "u") }).click();
  await page.getByRole("menuitem", { name: "Draft with an AI" }).click();
  const { code, text } = await asked(page);
  expect(text).toContain(why);
  await answer(page, code, { text: "I like tools that are easy to use.", facts: [1] });
  await button(offers(page, "answer"), "Use").click();
  await expect(offers(page, "answer")).toHaveCount(0);
  await expect(
    questions.getByRole("button", { name: /Why do you want.* I like tools that are easy to use\./u }),
  ).toBeVisible();
});

test("a requirement that a model finds stands beside its words", async ({ page }) => {
  await openJob(page);
  await button(page, "Find requirements with an AI").click();
  const { code } = await asked(page);
  await answer(page, code, {
    requirements: [
      { quote: "you talk with the shops", required: true },
      { quote: "a doctorate in physics", required: true },
    ],
  });
  const offer = offers(page, "requirement");
  await expect(offer).toHaveCount(1);
  const line = page.locator("[data-start]").filter({ hasText: "On a normal day" });
  const [beside, words] = [await offer.boundingBox(), await line.boundingBox()];
  expect(Math.abs((beside?.y ?? 0) - (words?.y ?? 1000))).toBeLessThan(60);
  await button(offer, "Use").click();
  await expect(offers(page, "requirement")).toHaveCount(0);
  await expect(page.locator("[data-words]").filter({ hasText: "you talk with the shops" })).toBeVisible();
});

test("a missing translation stands beside its line", async ({ page }) => {
  await page.goto(`/?page=${randomUUID()}&person=daniela-ortiz`);
  await turnOn(page);
  await button(page, "Profile").click();
  await button(page, "Languages").click();
  await page.getByRole("menuitem", { name: "Both side by side" }).click();
  await button(page, "Translate with an AI: English").click();
  const { code } = await asked(page);
  await answer(page, code, { lines: [{ fact: 1, text: "Looked after things" }] });
  const offer = offers(page, "fact");
  await expect(offer).toHaveCount(1);
  await button(offer, "Use").click();
  await expect(offers(page, "fact")).toHaveCount(0);
});

test("a file that was hard to read gets another reading, and an undo takes it back", async ({ page }) => {
  await openReview(page);
  await turnOn(page);
  await button(page, "Profile").click();
  await button(page, "Read it again with an AI").click();
  const { code, numbered, text } = await asked(page);
  expect(text).not.toMatch(/Nora Quintana|nora\.quintana|5550/u);
  const at = (said: string): number => [...numbered].find(([, line]) => line.includes(said))?.[0] ?? 0;
  await answer(page, code, {
    entries: [
      {
        kind: "job",
        role: "Varela",
        organization: "Lumbre",
        place: "",
        lines: [at("Lumbre"), at("Varela")],
        facts: [{ text: "Closed the desk every night", lines: [at("Closed the desk")] }],
      },
    ],
    skills: [{ text: "Excel", lines: [at("Excel")] }],
  });
  const offer = offers(page, "cv");
  await expect(offer.getByText("Jobs and education")).toBeVisible();
  await button(offer, "Use").click();
  await expect(offers(page, "cv")).toHaveCount(0);
  const role = page.getByRole("textbox", { name: "Your position" }).first();
  await expect(role).toHaveValue("Varela");
  await button(page, "Undo").click();
  await expect(role).not.toHaveValue("Varela");
});
