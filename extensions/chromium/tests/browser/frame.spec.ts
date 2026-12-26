import { readFileSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { Desk } from "./desk.ts";
import { preparedJob } from "./jobs.ts";

const SITE = "https://boards.greenhouse.io";
const FORM = `${SITE}/embed/job_app?for=hotelmirador`;
const PAGE = "https://hotel-mirador.example/work";
const FORMS = new URL("../../../../fixtures/forms/", import.meta.url);

test("a form in the frame of another site is filled after the person allows the site", async ({
  channel,
}) => {
  test.setTimeout(120_000);
  const desk = await Desk.open(channel, [`${SITE}/*`]);
  try {
    const page = await desk.visit(PAGE, {
      [PAGE]: `<h1>Work with us</h1><label>Email for news <input type="email" name="news"></label>
        <iframe src="${FORM}" width="900" height="1600"></iframe>`,
      [FORM]: readFileSync(new URL("workable.html", FORMS), "utf8"),
      [`${SITE}/embed/controlled.js`]: readFileSync(new URL("controlled.js", FORMS), "utf8"),
    });
    const form = page.frameLocator("iframe");
    await expect(form.locator("#firstname")).toBeVisible();
    const job = await preparedJob(desk);
    const popup = await desk.press(page);
    await popup.press("Fill the form of this page");
    await popup.choose(job.title);
    await popup.press("Fill this form");
    await popup.shows("The form of this page is from boards.greenhouse.io.");
    await expect(form.locator("#email")).toHaveValue("");

    if (process.env["POPUP_PICTURES"] !== undefined)
      await writeFile(`${process.env["POPUP_PICTURES"]}/frame.png`, await popup.picture());
    await popup.press("Allow and fill");
    await popup.shows("Filled:");
    await expect(form.locator("#email")).not.toHaveValue("");
    await expect(page.locator("[name=news]")).toHaveValue("");
    expect(desk.outside).toEqual([]);
    expect(desk.sent).toEqual([]);
  } finally {
    await desk.close();
  }
});
