import { randomUUID } from "node:crypto";
import { homedir } from "node:os";
import path from "node:path";
import { test, type Browser, type Page } from "@playwright/test";
import { enlargeText, openDrafts, openResume, openReview, TWELVE_JOBS, WITHOUT_JOBS } from "./drafts";
import { askCore, prepareJobs, receiveForm } from "./forms";
import {
  showAnswer,
  showLetter,
  showReading,
  showRequirement,
  showRewording,
  showServer,
  showServerForm,
  showTranslation,
  showWindow,
} from "./helping";
import { addJobs, LONG_JOB, paste, posting, RISKY } from "./postings";

/** Screenshots are only for the eyes of a developer, so they stay outside the repository. */
const FOLDER = process.env["LG_SHOTS"] ?? path.join(homedir(), ".cache/labor-grimoire/shots");
const WIDTHS = [1440, 1024, 640];
const THEMES = ["light", "dark"] as const;
const JOBS = [
  "ben-carter-1",
  "hector-salinas-2",
  "ruben-castillo-1",
  "daniela-ortiz-1",
  "sofia-ramirez-1",
  "alicia-mendoza-2",
  "mariana-lopez-2",
];
/** Links that give no job, each one for its own reason. */
const LINKS = [
  "https://www.linkedin.com/jobs/view/1",
  "https://casanube.example.mx/entrar",
  "https://silent.example.com/jobs/1",
  "https://busy.example.com/jobs/1",
];
/** What a person writes down about an application. */
const NOTES = [
  {
    change: "write_notes",
    text: "Preguntar por el turno de la tarde.\nLa entrevista es en la oficina del centro.",
  },
  { change: "add_contact", id: "c1" },
  { change: "write_contact", id: "c1", field: "name", text: "Rosa Nieto" },
  { change: "write_contact", id: "c1", field: "role", text: "Recursos humanos" },
  { change: "write_contact", id: "c1", field: "email", text: "rosa.nieto@example.com" },
  { change: "add_contact", id: "c2" },
] as const;

/** A person, a job that fits this person, and the language of the interface. */
const APPLICATIONS = [
  ["ben-carter", "ben-carter-1", "en-US"],
  ["mariana-lopez", "mariana-lopez-2", "es-MX"],
] as const;
const LANGUAGES = [
  ["en", "en-US"],
  ["es", "es-MX"],
] as const;
/** The pictures of the help from an AI. */
const HELP = {
  key: showServerForm,
  server: showServer,
  window: showWindow,
  reword: showRewording,
  letter: showLetter,
  answer: showAnswer,
  requirement: showRequirement,
  translate: showTranslation,
  reading: showReading,
};

interface Look {
  readonly width: number;
  readonly theme: (typeof THEMES)[number];
  readonly locale?: string;
  /** A tall window shows more of a page that scrolls inside it. */
  readonly height?: number;
}

/** Takes one screenshot of a page that `prepare` opened. */
async function shoot(
  browser: Browser,
  name: string,
  { width, theme, locale = "en-US", height = 900 }: Look,
  prepare: (page: Page) => Promise<unknown>,
): Promise<void> {
  const context = await browser.newContext({ colorScheme: theme, locale, viewport: { width, height } });
  const page = await context.newPage();
  await prepare(page);
  await page.screenshot({ path: path.join(FOLDER, `${name}.png`), fullPage: true });
  await context.close();
}

/** Goes to the list of jobs. A narrow window has the navigation behind a button. */
async function openList(page: Page): Promise<void> {
  const menu = page.locator("header button[aria-expanded]");
  if (await menu.isVisible()) await menu.click();
  await page.getByRole("button", { name: /^(Jobs|Vacantes)$/u }).click();
  await page.getByRole("grid").waitFor();
}

/** Follows two companies, one of which does not answer. */
async function followCompanies(page: Page): Promise<void> {
  const menu = page.locator("header button[aria-expanded]");
  await page.getByRole("button").first().waitFor();
  if (await menu.isVisible()) await menu.click();
  await page.getByRole("button", { name: /^(Find|Buscar)$/u }).click();
  for (const link of ["https://jobs.lever.co/nube-lenta", "https://jobs.lever.co/casa-nube"]) {
    await page.getByRole("searchbox").first().fill(link);
    await page.getByRole("button", { name: /^(Follow|Seguir) /u }).click();
  }
  await page.getByRole("grid").waitFor();
}

/** Looks for remote jobs in the invented board. */
async function findRemote(page: Page): Promise<void> {
  await page.getByRole("button", { name: /^(Remote jobs|Vacantes remotas)$/u }).click();
  await page.getByRole("searchbox").fill("soporte");
  await page
    .getByRole("button", { name: /^(Search|Buscar)$/u })
    .last()
    .click();
  await page.getByRole("grid").waitFor();
}

/** What happened to the first jobs of the list, for a picture with each state. */
const HAPPENED = [
  [],
  [{ event: "prepare" }],
  [{ event: "send", on: null }],
  [{ event: "send", on: null }, { event: "talk" }],
  [
    { event: "send", on: null },
    { event: "close", outcome: "rejected", on: null },
  ],
];

/** Opens "Today" with something in each of its parts. */
async function openToday(page: Page, person: string): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=${person}`);
  await addJobs(page, id, JOBS.map(posting));
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
  const ids = jobs.map((job) => job.id);
  const forms = [
    [{ label: "Email", input: "text" }],
    [{ label: "Email", input: "text" }],
    [{ label: "Cover letter", input: "file" }],
  ];
  for (const [at, questions] of forms.entries()) {
    await askCore(page, id, "receive_form", { id: ids[at], data: { from: "page", questions } });
  }
  await prepareJobs(page, id, ids);
  // The last ones wait for an answer since long ago.
  await askCore(page, id, "happen", { ids: ids.slice(-2), happened: { event: "send", on: "2026-01-05" } });
  await page.reload();
  await page.getByRole("region").first().waitFor();
}

/** Opens the list with some jobs of several people, in several states. Two of them are selected. */
async function openJobs(page: Page): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=mariana-lopez`);
  await addJobs(page, id, JOBS.map(posting));
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
  for (const [at, all] of HAPPENED.entries()) {
    for (const happened of all) await askCore(page, id, "happen", { ids: [jobs[at]?.id], happened });
  }
  await openList(page);
  await page.getByRole("button", { name: /^(Needs you|Te espera)$/u }).waitFor();
  await page.getByRole("row").nth(1).getByRole("checkbox").check();
  await page.getByRole("row").nth(3).getByRole("checkbox").check();
}

for (const width of WIDTHS) {
  for (const theme of THEMES) {
    const look = `${String(width)}-${theme}`;
    for (const [language, locale] of LANGUAGES) {
      test(`start ${look} ${language}`, ({ browser }) =>
        shoot(browser, `start-${look}-${language}`, { width, theme, locale }, (page) => page.goto("/")));

      test(`settings ${look} ${language}`, ({ browser }) =>
        shoot(
          browser,
          `settings-${look}-${language}`,
          { width, theme, locale, height: 1900 },
          async (page) => {
            await page.goto("/");
            await page.getByRole("navigation").or(page.getByRole("button")).first().waitFor();
            const menu = page.getByRole("button", { name: /^(Menu|Menú)$/u });
            if (await menu.isVisible()) await menu.click();
            await page.getByRole("button", { name: /^(Settings|Ajustes)$/u }).click();
            await page.getByRole("button", { name: /^(Prepare the|Preparar la) exten/u }).click();
            await page.getByText("brave://extensions").waitFor();
          },
        ));

      test(`find ${look} ${language}`, ({ browser }) =>
        shoot(browser, `find-${look}-${language}`, { width, theme, locale }, async (page) => {
          await page.goto(`/?page=${randomUUID()}&person=alicia-mendoza`);
          await followCompanies(page);
        }));

      test(`remote ${look} ${language}`, ({ browser }) =>
        shoot(browser, `remote-${look}-${language}`, { width, theme, locale }, async (page) => {
          await page.goto(`/?page=${randomUUID()}&person=alicia-mendoza`);
          await followCompanies(page);
          await findRemote(page);
        }));

      test(`review ${look} ${language}`, ({ browser }) =>
        shoot(browser, `review-${look}-${language}`, { width, theme, locale }, async (page) => {
          await openReview(page);
          await page.getByRole("article").first().getByRole("textbox").first().focus();
        }));

      test(`answers ${look} ${language}`, ({ browser }) =>
        shoot(browser, `answers-${look}-${language}`, { width, theme, locale }, async (page) => {
          await page.goto(`/?person=${language === "es" ? "mariana-lopez" : "ben-carter"}`);
          const answers = page.getByRole("list", {
            name: /^(Answers for forms|Respuestas para formularios)$/u,
          });
          await answers.getByRole("button", { name: /(start|empezar)/u }).click();
          await answers.getByRole("combobox").click();
          await page.getByRole("option").nth(3).click();
          await answers.getByRole("button", { name: /^(Expected salary|Pretensión salarial)/u }).click();
          await answers.getByRole("textbox").fill("95000.50");
          await answers.evaluate((list) => {
            list.scrollIntoView({ block: "center" });
          });
        }));

      test(`profile ${look} ${language}`, ({ browser }) =>
        shoot(
          browser,
          `profile-${look}-${language}`,
          { width, theme, locale, height: 1800 },
          async (page) => {
            const person = language === "es" ? "mariana-lopez" : "ben-carter";
            await page.goto(`/?person=${person}`);
            await page.getByRole("textbox").first().waitFor();
          },
        ));
    }

    for (const [person, , locale] of APPLICATIONS) {
      test(`today ${look} ${person}`, ({ browser }) =>
        shoot(browser, `today-${look}-${person}`, { width, theme, locale }, (page) =>
          openToday(page, person),
        ));
    }

    test(`jobs ${look}`, ({ browser }) =>
      shoot(browser, `jobs-${look}`, { width, theme, locale: "es-MX" }, (page) => openJobs(page)));

    for (const [person, name, locale] of APPLICATIONS) {
      test(`application ${look} ${person}`, ({ browser }) =>
        shoot(browser, `application-${look}-${person}`, { width, theme, locale }, async (page) => {
          const id = randomUUID();
          await page.goto(`/?page=${id}&person=${person}`);
          await addJobs(page, id, [posting(name)]);
          await openList(page);
          await page.getByRole("grid").getByRole("row").nth(1).click();
          await page.locator("[data-page] img").first().waitFor({ state: "attached" });
          await page.locator("[data-note] button[aria-pressed]").nth(2).click();
        }));
    }

    test(`warnings ${look}`, ({ browser }) =>
      shoot(browser, `warnings-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=mariana-lopez`);
        await addJobs(page, id, [RISKY]);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.locator("[data-page] img").first().waitFor({ state: "attached" });
        await page.getByRole("region", { name: "Señales de estafa" }).getByRole("button").click();
      }));

    test(`sheet ${look}`, ({ browser }) =>
      shoot(browser, `sheet-${look}`, { width, theme }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=ben-carter`);
        await addJobs(page, id, [posting("ben-carter-1")]);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.locator("[data-page] img").first().waitFor({ state: "attached" });
        const side = page.getByRole("button", { name: "CV", exact: true });
        if (await side.isVisible()) await side.click();
        await page.locator('button[data-line][aria-label*="Python"]').nth(1).click();
        await page.getByRole("button", { name: /Not on this CV/u }).click();
      }));

    test(`letter ${look}`, ({ browser }) =>
      shoot(browser, `letter-${look}`, { width, theme }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=ben-carter`);
        await addJobs(page, id, [posting("ben-carter-1")]);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.getByRole("button", { name: "Cover letter", exact: true }).click();
        await page
          .getByRole("textbox", { name: "Who you are" })
          .fill("I build payment systems that people can trust.");
        await page.getByRole("button", { name: /^More of your experience/u }).click();
      }));

    test(`letter in Spanish ${look}`, ({ browser }) =>
      shoot(browser, `letter-es-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=mariana-lopez`);
        await addJobs(page, id, [posting("mariana-lopez-2")]);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.getByRole("button", { name: "Carta", exact: true }).click();
        await page
          .getByRole("textbox", { name: "Por qué esta empresa" })
          .fill("Su cadena de frío es la mejor de la región.");
        await page.getByText("Esto solo lo puedes escribir tú").waitFor({ state: "hidden" });
      }));

    test(`form ${look}`, ({ browser }) =>
      shoot(browser, `form-${look}`, { width, theme, height: 1100 }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=ben-carter`);
        await addJobs(page, id, [posting("ben-carter-1")]);
        await receiveForm(page, id);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.getByRole("button", { name: "Answers", exact: true }).click();
        await page.locator("[data-page] img").first().waitFor({ state: "attached" });
        await page.getByRole("button", { name: "Copy: Email" }).click();
      }));

    test(`form in Spanish ${look}`, ({ browser }) =>
      shoot(browser, `form-es-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=mariana-lopez`);
        await addJobs(page, id, [posting("mariana-lopez-2")]);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.getByRole("button", { name: "Respuestas", exact: true }).click();
        await page.locator("[data-page] img").first().waitFor({ state: "attached" });
        await page.getByRole("button", { name: "Preparar", exact: true }).click();
        await page.getByRole("button", { name: "Mostrar en la carpeta" }).waitFor({ timeout: 25_000 });
      }));

    test(`notes ${look}`, ({ browser }) =>
      shoot(browser, `notes-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=mariana-lopez`);
        await addJobs(page, id, [posting("mariana-lopez-2")]);
        const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: readonly { id: string }[] };
        const [job] = jobs;
        if (!job) throw new Error("there is no job");
        await askCore(page, id, "happen", { ids: [job.id], happened: { event: "send", on: null } });
        for (const change of NOTES)
          await askCore(page, id, "change_journal", { id: job.id, change, writing: null });
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.getByRole("button", { name: "Notas", exact: true }).click();
        await page.getByRole("textbox", { name: "Notas", exact: true }).waitFor();
      }));

    for (const [language, locale] of LANGUAGES) {
      test(`sent ${look} ${language}`, ({ browser }) =>
        shoot(browser, `sent-${look}-${language}`, { width, theme, locale }, async (page) => {
          const id = randomUUID();
          await page.goto(`/?page=${id}&person=mariana-lopez`);
          await addJobs(page, id, [posting("mariana-lopez-2")]);
          const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
          const ids = jobs.map((job) => job.id);
          await prepareJobs(page, id, ids);
          await askCore(page, id, "happen", { ids, happened: { event: "send", on: null } });
          await openList(page);
          await page.getByRole("grid").getByRole("row").nth(1).click();
          const side = page.getByRole("button", { name: "CV", exact: true });
          await side.click();
          await page.getByRole("region", { name: "CV", exact: true }).waitFor();
        }));
    }

    test(`files ${look}`, ({ browser }) =>
      shoot(browser, `files-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=mariana-lopez&save=different`);
        await addJobs(page, id, [posting("mariana-lopez-2")]);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.locator("[data-page] img").first().waitFor({ state: "attached" });
        const side = page.getByRole("button", { name: "CV", exact: true });
        if (await side.isVisible()) await side.click();
        await page.getByRole("button", { name: "Lo que un programa lee en este archivo" }).click();
        await page.getByRole("button", { name: "Guardar el CV" }).click();
        await page.getByRole("menuitem", { name: "PDF" }).click();
        await page.getByText("Se guardó como").waitFor();
      }));

    test(`pair ${look}`, ({ browser }) =>
      shoot(browser, `pair-${look}`, { width, theme, locale: "es-MX", height: 1800 }, async (page) => {
        await page.goto("/?person=daniela-ortiz");
        await page.getByRole("button", { name: "Idiomas", exact: true }).click();
        await page.getByRole("menuitem", { name: "Los dos lado a lado" }).click();
      }));

    test(`missing ${look}`, ({ browser }) =>
      shoot(browser, `missing-${look}`, { width, theme }, async (page) => {
        await page.goto("/?person=daniela-ortiz");
        await page.getByRole("button", { name: "Languages", exact: true }).click();
        await page.getByRole("menuitem", { name: "Both side by side" }).click();
        await page.getByRole("combobox", { name: "Lines on the page" }).click();
        await page.getByRole("option", { name: /Without English/u }).click();
      }));

    test(`without jobs ${look}`, ({ browser }) =>
      shoot(browser, `without-jobs-${look}`, { width, theme }, (page) => openResume(page, WITHOUT_JOBS)));

    test(`twelve jobs ${look}`, ({ browser }) =>
      shoot(browser, `twelve-jobs-${look}`, { width, theme }, (page) => openResume(page, TWELVE_JOBS)));

    test(`large text ${look}`, ({ browser }) =>
      shoot(browser, `large-text-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        await enlargeText(page);
        await openReview(page);
      }));

    test(`long job ${look}`, ({ browser }) =>
      shoot(browser, `long-job-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        await enlargeText(page);
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=ben-carter`);
        await addJobs(page, id, [LONG_JOB]);
        await openList(page);
        await page.getByRole("grid").getByRole("row").nth(1).getByRole("gridcell").nth(1).click();
        await page.locator("[data-note]").first().waitFor();
      }));

    test(`links ${look}`, ({ browser }) =>
      shoot(browser, `links-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        const id = randomUUID();
        await page.goto(`/?page=${id}&person=alicia-mendoza`);
        await addJobs(page, id, [posting("alicia-mendoza-2")]);
        await openList(page);
        await paste(page, LINKS.join("\n"));
        await page.getByText("busy.example.com/jobs/1").waitFor();
      }));

    test(`bring ${look}`, ({ browser }) =>
      shoot(browser, `bring-${look}`, { width, theme }, async (page) => {
        await page.goto("/?person=ben-carter");
        await page.getByRole("button", { name: "Add a CV" }).click();
        await page.getByRole("dialog").waitFor();
      }));

    test(`drafts ${look}`, ({ browser }) => shoot(browser, `drafts-${look}`, { width, theme }, openDrafts));

    for (const [language, locale] of LANGUAGES) {
      for (const [name, prepare] of Object.entries(HELP)) {
        test(`help ${name} ${look} ${language}`, ({ browser }) =>
          shoot(browser, `help-${name}-${look}-${language}`, { width, theme, locale }, (page) =>
            prepare(page, language),
          ));
      }
    }

    test(`pieces ${look}`, ({ browser }) =>
      shoot(browser, `pieces-${look}`, { width, theme }, (page) => page.goto("/#pieces")));
  }
}
