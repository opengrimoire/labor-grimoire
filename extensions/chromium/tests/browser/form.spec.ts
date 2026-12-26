import { expect, test } from "@playwright/test";
import forms from "../../../../fixtures/forms/questions.json" with { type: "json" };
import { labelsOf, questionsOf, show, showForm } from "./reader.ts";

const field = (label: string, id: string): string =>
  `<p><label for="${id}">${label}</label><input id="${id}"></p>`;

test("a question has the words that the person sees", async ({ page }) => {
  const labels = await labelsOf(
    page,
    `<label for="a">First name *</label><input id="a">
     <label>Last name <input></label>
     <span id="c">Email</span><input aria-labelledby="c">
     <div><div>Phone</div><div><input></div></div>
     <div><input aria-label="Web page"></div>
     <div><input placeholder="City"></div>
     <div><input></div>`,
  );
  expect(labels).toEqual(["First name", "Last name", "Email", "Phone", "Web page", "City", ""]);
});

test("a field without words does not take those of its neighbor", async ({ page }) => {
  const labels = await labelsOf(page, `<div><div>Email<input></div><div><input name="x"></div></div>`);
  expect(labels).toEqual(["Email", ""]);
});

test("the words that a page hides do not replace the ones that the person sees", async ({ page }) => {
  const [question] = await questionsOf(
    page,
    `<div><p>Do you have a criminal record?</p><input aria-label="Email"></div>`,
  );
  expect(question).toMatchObject({ label: "Email", description: "Do you have a criminal record?" });
});

test("nothing that the person wrote or chose leaves the page", async ({ page }) => {
  const secret = "SENTINEL";
  const reader = await show(
    page,
    `<form>
      ${["text", "email", "tel", "url", "number", "date", "password", "search"].map((type) => `<p><label>${type} field<input type="${type}" class="typed"></label></p>`).join("")}
      <p><label>Long<textarea class="typed"></textarea></label></p>
      <p><label>Before<textarea>${secret} from the page</textarea></label></p>
      <div><p>Drawn</p><div role="textbox" contenteditable="true">${secret} editable</div></div>
      <div><label id="l">Country</label><div class="control"><div id="v">${secret} chosen</div><input role="combobox" aria-labelledby="l" aria-describedby="v" style="position:absolute;top:auto;margin-top:-18px"></div></div>
      <div><label>Level <button type="button" role="combobox">${secret} level</button></label></div>
      <div><p>Pet</p><div role="combobox" tabindex="0">${secret} pet</div></div>
      <div><label>CV<input type="file"></label></div>
    </form>`,
  );
  await page.evaluate((text) => {
    for (const input of document.querySelectorAll<HTMLInputElement>(".typed")) input.value = text;
  }, secret);
  await page.setInputFiles("[type=file]", {
    name: `${secret}.pdf`,
    mimeType: "application/pdf",
    buffer: Buffer.from("x"),
  });
  const form = await reader.read();
  expect(JSON.stringify(form)).not.toContain(secret);
  expect(form).toMatchObject({ is: "form" });
  const labels = form.is === "form" ? form.questions.map(({ label }) => label) : [];
  expect(labels).toEqual(expect.arrayContaining(["text field", "Long", "Country", "CV"]));
});

const HIDDEN = {
  "display: none": `<p style="display:none"><label>Trap<input></label></p>`,
  "the attribute hidden": `<p hidden><label>Trap<input></label></p>`,
  visibility: `<p style="visibility:hidden"><label>Trap<input></label></p>`,
  "no opacity": `<p style="opacity:0"><label>Trap<input></label></p>`,
  "little opacity in two steps": `<div style="opacity:.25"><p style="opacity:.25"><label>Trap<input></label></p></div>`,
  "a place outside of the page": `<p style="position:absolute;left:-9999px"><label>Trap<input></label></p>`,
  "a place over the page": `<p style="position:absolute;top:-500px"><label>Trap<input></label></p>`,
  "a fixed place outside of the window": `<p style="position:fixed;top:200vh"><label>Trap<input></label></p>`,
  "one pixel": `<label>Trap<input style="width:1px;height:1px;padding:0;border:0"></label>`,
  "a box without height": `<div style="height:0;overflow:hidden"><label>Trap<input></label></div>`,
  "a cut": `<p style="position:absolute;clip:rect(0,0,0,0)"><label>Trap<input></label></p>`,
  "a cut with a path": `<p style="clip-path:inset(100%)"><label>Trap<input></label></p>`,
  "a cut of one side": `<p style="clip-path:inset(0 100% 0 0)"><label>Trap<input></label></p>`,
  "a cut in pixels": `<p style="clip-path:inset(500px)"><label>Trap<input></label></p>`,
  "a shape of nothing": `<p style="clip-path:polygon(0 0,0 0,0 0)"><label>Trap<input></label></p>`,
  "a cut around a fixed place": `<div style="clip-path:inset(500px)"><p style="position:fixed;top:0"><label>Trap<input></label></p></div>`,
  "a filter": `<p style="filter:opacity(0)"><label>Trap<input></label></p>`,
  "a filter after a shadow": `<p style="filter:drop-shadow(0 0 2px rgb(0 0 0)) brightness(0)"><label>Trap<input></label></p>`,
  "a mask": `<p style="mask-image:linear-gradient(transparent,transparent)"><label>Trap<input></label></p>`,
  "its back": `<p style="transform:rotateY(180deg);backface-visibility:hidden"><label>Trap<input></label></p>`,
  "the back of its card": `<div style="transform:rotateY(180deg);transform-style:preserve-3d"><p style="backface-visibility:hidden"><label>Trap<input></label></p></div>`,
  "a box that contains it": `<p style="contain:paint;width:1px;height:1px"><label>Trap<input></label></p>`,
  "a box around a fixed place": `<div style="transform:translate(0);overflow:hidden;width:3px;height:3px"><p style="position:fixed"><label>Trap<input></label></p></div>`,
  "a box of three pixels that scrolls": `<p style="overflow:auto;width:3px;height:3px"><label>Trap<input></label></p>`,
  "a cut around its own tree": `<div style="clip-path:inset(50%)"><trap-field><template shadowrootmode="open"><label>Trap<input></label></template></trap-field></div>`,
  "a scale of nothing": `<p style="transform:scale(0)"><label>Trap<input></label></p>`,
  "the type hidden": `<input type="hidden" name="trap" aria-label="Trap">`,
};
for (const [way, html] of Object.entries(HIDDEN)) {
  test(`a field that is hidden with ${way} is not a question`, async ({ page }) => {
    expect(await labelsOf(page, `${field("Email", "e")}${html}`)).toEqual(["Email"]);
  });
}

const SEEN = {
  "round corners": `<div style="clip-path:inset(0 round 8px);overflow:hidden;border-radius:8px">FIELD</div>`,
  "a shadow": `<div style="filter:drop-shadow(0 1px 2px rgb(0 0 0 / 20%)) grayscale(1)">FIELD</div>`,
  "an open card": `<div style="transform:translateZ(0);backface-visibility:hidden;will-change:transform">FIELD</div>`,
  "a dialog": `<div style="position:fixed;inset:0;overflow:auto;contain:content"><div style="height:3000px"></div>FIELD</div>`,
};
for (const [way, html] of Object.entries(SEEN)) {
  test(`a field in ${way} is a question`, async ({ page }) => {
    expect(await labelsOf(page, html.replace("FIELD", field("Email", "e")))).toEqual(["Email"]);
  });
}

test("letters that nobody sees do not change the words of a question", async ({ page }) => {
  const questions = await questionsOf(
    page,
    `<label>Pho&shy;ne&#x202E;&#x200B; number<input></label>
     <label>Level<select><option>Ba&#x2060;sic</option><option>&#x202E;High</option></select></label>`,
  );
  expect(questions).toMatchObject([
    { label: "Phone number" },
    { label: "Level", options: ["Basic", "High"] },
  ]);
});

test("a hidden file field or choice counts when the person sees its own button", async ({ page }) => {
  const labels = await labelsOf(
    page,
    `<div><p>Resume</p><label for="cv">Attach</label><input id="cv" type="file" style="display:none"></div>
     <div><input id="ok" type="checkbox" style="opacity:0;position:absolute"><label for="ok">I can travel</label></div>
     <div>${field("Email", "e")}<input type="checkbox" style="display:none" name="consent"></div>`,
  );
  expect(labels).toEqual(["Resume", "I can travel", "Email"]);
});

test("choices with one name are one question with their words as options", async ({ page }) => {
  const questions = await questionsOf(
    page,
    `<fieldset><legend>Can you travel? *</legend>
       <label><input type="radio" name="t"> Yes</label><label><input type="radio" name="t"> No</label></fieldset>
     <div><p>Shifts</p><ul><li><label><input type="checkbox" name="s"> Morning</label></li>
       <li><label><input type="checkbox" name="s"> Night</label></li></ul></div>
     <p><label>Level<select><option value="">Choose one</option><option>Basic</option><option disabled>Old</option>
       <option>High</option></select></label></p>`,
  );
  expect(questions).toMatchObject([
    { label: "Can you travel?", input: "choice", options: ["Yes", "No"], is_required: true },
    { label: "Shifts", input: "choices", options: ["Morning", "Night"], is_required: false },
    { label: "Level", input: "choice", options: ["Basic", "High"], is_required: false },
  ]);
});

test("a question knows the part of the form that it is in", async ({ page }) => {
  const questions = await questionsOf(
    page,
    `<h1>Baker</h1>${field("Name", "a")}<h2>References</h2>${field("Name", "b")}
     <h2>More</h2><p>${field("Age", "c")}</p><div><p>Emergency contact</p>${field("Phone", "d")}${field("Name", "e")}</div>
     ${field("City", "f")}`,
  );
  expect(questions.map(({ section, label }) => [section, label])).toEqual([
    ["", "Name"],
    ["References", "Name"],
    ["More", "Age"],
    ["More: Emergency contact", "Phone"],
    ["More: Emergency contact", "Name"],
    ["More", "City"],
  ]);
});

test("a search, a newsletter and a menu are not part of the application", async ({ page }) => {
  const labels = await labelsOf(
    page,
    `<nav><label>Site<input></label></nav><div role="search"><label>Find<input></label></div>
     <form><label>Jobs<input type="search"></label></form>
     <form>${field("Name", "a")}${field("Email", "b")}${field("Phone", "c")}</form>
     <form>${field("Your email for news", "n")}<button>Send</button></form>
     <footer>${field("Zip", "z")}</footer>`,
  );
  expect(labels).toEqual(["Name", "Email", "Phone"]);
});

test("fields in the own tree of an element are questions", async ({ page }) => {
  const reader = await show(page, `<h2>You</h2><own-field></own-field>${field("Email", "e")}`);
  await page.evaluate(() => {
    const host = document.querySelector("own-field");
    if (host) host.attachShadow({ mode: "open" }).innerHTML = '<label for="n">Name</label><input id="n">';
  });
  expect(await reader.read()).toMatchObject({
    questions: [{ section: "You", label: "Name" }, { label: "Email" }],
  });
});

test("the names of the fields do not change how a form is read", async ({ page }) => {
  const names = ["id", "name", "form", "elements", "children", "style", "type", "childNodes", "shadowRoot"];
  const inputs = names.map((name) => `<p><label>About ${name}<input name="${name}"></label></p>`).join("");
  expect(await labelsOf(page, `<form>${inputs}</form>`)).toEqual(names.map((name) => `About ${name}`));
  for (const name of ["matches", "parentElement", "getBoundingClientRect"]) {
    const reader = await show(page, `<form style="opacity:0">${field("Trap", name)}</form>`);
    await expect(reader.read()).rejects.toThrow("name of a part of the page");
  }
});

test("a form without a sensible size is not read", async ({ page }) => {
  const many = Array.from({ length: 1000 }, (_, index) =>
    field(`Question ${String(index)}`, `q${String(index)}`),
  );
  expect(await (await show(page, many.join(""))).read()).toEqual({ is: "too_big" });
  const long = `<label>${"word ".repeat(100_000)}<input></label>`;
  expect(await (await show(page, long)).read()).toEqual({ is: "too_big" });
  const options = Array.from({ length: 1500 }, (_, index) => `<option>City ${String(index)}</option>`).join(
    "",
  );
  const [city] = await questionsOf(page, `<label>City<select>${options}</select></label>`);
  expect(city?.options).toHaveLength(1000);
  expect(city?.is_cut).toBe(true);
});

test("reading a form changes nothing in the page", async ({ page }) => {
  const reader = await show(
    page,
    `<form>${field("Name", "a")}<div role="combobox" tabindex="0">Pick</div></form>`,
  );
  await page.evaluate(() => {
    const seen: string[] = [];
    Object.assign(globalThis, { seen });
    new MutationObserver((changes) => seen.push(...changes.map(({ type }) => type))).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true,
    });
    for (const type of ["focus", "blur", "click", "input", "change", "keydown", "mousedown", "submit"]) {
      document.addEventListener(type, () => seen.push(type), true);
    }
  });
  await reader.read();
  expect(await page.evaluate(() => (globalThis as unknown as { seen: string[] }).seen)).toEqual([]);
});

test("the page names the other sites that it shows", async ({ page }) => {
  const reader = await show(
    page,
    `<iframe src="https://forms.example/a"></iframe><iframe src="https://forms.example/b"></iframe>
     <iframe src="https://hidden.example/" style="display:none"></iframe><iframe src="/own"></iframe>
     <iframe src="javascript:0"></iframe>`,
  );
  expect(await reader.read()).toMatchObject({
    frames: ["https://forms.example"],
    hidden_frames: ["https://hidden.example"],
    is_inside: false,
    questions: [],
  });
});

// The app has a test that it understands the same questions.
for (const [name, questions] of Object.entries(forms)) {
  test(`all the questions of ${name} are read`, async ({ page }) => {
    const reader = await showForm(page, name);
    expect(await reader.read()).toMatchObject({ is: "form", id: 1, questions, frames: [] });
  });
}
