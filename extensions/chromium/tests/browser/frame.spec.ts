import { readFileSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { Desk } from "./desk.ts";
import { preparedJob } from "./jobs.ts";

const SITE = "https://boards.greenhouse.io";
const FORM = `${SITE}/embed/job_app?for=hotelmirador`;
const PAGE = "https://hotel-mirador.example/work";
const TRAP = "https://hotel-mirador.example/trap";
const OWN = "https://hotel-mirador.example/own";
const FORMS = new URL("../../../../fixtures/forms/", import.meta.url);
const FIELDS = `<label>Email <input name="email"></label><label>Phone <input name="phone"></label>
  <label>First name <input name="first"></label><label>Last name <input name="last"></label>`;

test("a form in the frame of another site is filled after the person allows it, and never a hidden one", async ({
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
    await popup.press("Fill in the form on this page");
    await popup.choose(job.title);
    await popup.press("Fill in this form");
    await popup.shows("The form on this page is from boards.greenhouse.io.");
    await expect(form.locator("#email")).toHaveValue("");

    if (process.env["POPUP_PICTURES"] !== undefined)
      await writeFile(`${process.env["POPUP_PICTURES"]}/frame.png`, await popup.picture());
    await popup.press("Allow and fill in");
    await popup.shows("Filled in:");
    await expect(form.locator("#email")).not.toHaveValue("");
    await expect(page.locator("[name=news]")).toHaveValue("");
    await popup.close();

    const trap = await desk.visit(TRAP, {
      [TRAP]: `<h1>Work with us</h1><label>Email <input name="email"></label>
        <iframe src="${FORM}" style="opacity:0" width="900" height="900"></iframe>
        <div style="clip-path:inset(50%)"><iframe src="${OWN}" width="900" height="900"></iframe></div>`,
      [FORM]: FIELDS,
      [OWN]: FIELDS,
    });
    const other = await desk.press(trap);
    await other.press("Fill in the form on this page");
    await other.choose(job.title);
    await other.press("Fill in this form");
    await other.shows("Filled in: 1");
    await expect(trap.locator("[name=email]")).not.toHaveValue("");
    for (const frame of trap.frames().slice(1)) {
      for (const field of await frame.locator("input").all()) await expect(field).toHaveValue("");
    }
    expect(desk.outside).toEqual([]);
    expect(desk.sent).toEqual([]);
  } finally {
    await desk.close();
  }
});
