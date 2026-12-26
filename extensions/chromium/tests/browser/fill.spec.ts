import { expect, test, type Page } from "@playwright/test";
import type { Writing, Written } from "../../src/messages.ts";
import { show, showForm, type Reader } from "./reader.ts";

const text = (value: string): Written => ({ as: "text", text: value });
const options = (...chosen: number[]): Written => ({ as: "options", options: chosen });
const at = (position: number, written: Written): Writing => ({ position, written });
const FILE = { name: "Mariana Lopez CV.pdf", type: "application/pdf", data: btoa("%PDF-1.7 invented") };

/** Counts in the page what must never happen. */
async function watch(page: Page): Promise<() => Promise<unknown>> {
  await page.evaluate(() => {
    const seen: string[] = [];
    Object.assign(globalThis, { seen });
    const press = (event: Event): void => {
      const inside = event
        .composedPath()
        .some((one) => one instanceof Element && one.matches("button, a, summary, [type=submit]"));
      if (inside) seen.push("press");
    };
    for (const name of ["mousedown", "mouseup", "click"]) addEventListener(name, press, true);
    addEventListener("submit", () => seen.push("submit"), true);
    addEventListener("keydown", (event) => event.key === "Enter" && seen.push("Enter"), true);
  });
  return () => page.evaluate(() => (globalThis as unknown as { seen: string[] }).seen);
}

async function write(reader: Reader, ...writings: Writing[]): Promise<readonly string[]> {
  return reader.use("write", 1, writings, false);
}

test("a form with controlled fields, a list of the page and a file is filled and brought back", async ({
  page,
}) => {
  const reader = await showForm(page, "ashby.html");
  const seen = await watch(page);
  await reader.read();
  const form = await reader.use("openLists", 1, [7]);
  if (form.is !== "form") throw new Error("the form is too big");
  expect(form.questions[7]?.options).toEqual(["Basic", "Intermediate", "Advanced", "Native"]);
  expect(await reader.use("states", 1, [0, 7])).toEqual(["empty", "empty"]);

  const states = await write(
    reader,
    at(0, text("Mariana López")),
    at(1, text("mariana@correo.example")),
    at(3, text("+52 81 5555 0100")),
    at(7, options(2)),
    { position: 2, written: { as: "cv" }, file: FILE },
  );
  expect(states).toEqual(["filled", "filled", "filled", "filled", "filled"]);
  await expect(page.locator("#english")).toHaveValue("Advanced");
  await expect(page.getByText(FILE.name)).toBeVisible();

  const left = await reader.use("undo", 1);
  expect(await reader.use("states", 1, [0, 1, 3])).toEqual(["empty", "empty", "empty"]);
  // The page took the file and shows its name, so the person takes it out there.
  expect(left).toEqual([2]);
  expect(await seen()).toEqual([]);
});

test("a field with a value stays, unless the person chose the answer", async ({ page }) => {
  const reader = await show(
    page,
    `<label>Name <input value="Mari"></label><label>City <input></label>
     <label>Country <select><option value="">Select</option><option selected>Chile</option><option>Mexico</option></select></label>
     <fieldset><legend>Shift</legend><label><input type="radio" name="s" checked>Day</label><label><input type="radio" name="s">Night</label></fieldset>`,
  );
  await reader.read();
  expect(
    await write(reader, at(0, text("Mariana")), at(1, text("Puebla")), at(2, options(1)), at(3, options(1))),
  ).toEqual(["has_value", "filled", "has_value", "has_value"]);
  await expect(page.getByLabel("Name")).toHaveValue("Mari");
  await expect(page.getByLabel("Country")).toHaveValue("Chile");

  expect(await reader.use("write", 1, [at(0, text("Mariana"))], true)).toEqual(["filled"]);
  expect(await reader.use("write", 1, [at(2, options(1)), at(3, options(1))], true)).toEqual([
    "filled",
    "filled",
  ]);
  await expect(page.getByLabel("Name")).toHaveValue("Mariana");
  await expect(page.getByLabel("Night")).toBeChecked();
  expect(await reader.use("undo", 1)).toEqual([]);
  await expect(page.getByLabel("Name")).toHaveValue("Mari");
  await expect(page.getByLabel("Country")).toHaveValue("Chile");
  await expect(page.getByLabel("Day")).toBeChecked();
});

test("an answer that the page takes back is not filled", async ({ page }) => {
  const reader = await show(
    page,
    `<label>Name <input id="name"></label><label>Code <input id="code"></label><label>Short <input maxlength="3"></label>
     <label>Years <input type="number"></label>
     <script>
       document.getElementById("name").addEventListener("change", (event) => setTimeout(() => (event.target.value = ""), 100));
       document.getElementById("code").addEventListener("change", (event) => (event.target.value = "other"));
     </script>`,
  );
  await reader.read();
  expect(
    await write(
      reader,
      at(0, text("Mariana")),
      at(1, text("A1")),
      at(2, text("Mariana")),
      at(3, text("many")),
    ),
  ).toEqual(["not_kept", "not_kept", "not_kept", "not_kept"]);
});

test("a field that a file changes later is not filled any more", async ({ page }) => {
  const reader = await show(
    page,
    `<label>CV <input type="file" id="cv"></label><label>Email <input id="email"></label>
     <script>
       document.getElementById("cv").addEventListener("change", () =>
         setTimeout(() => (document.getElementById("email").value = "read@from.example"), 1000));
     </script>`,
  );
  await reader.read();
  expect(
    await write(reader, at(1, text("mariana@correo.example")), {
      position: 0,
      written: { as: "cv" },
      file: FILE,
    }),
  ).toEqual(["not_kept", "filled"]);
  // The same file is not attached twice.
  expect(await write(reader, { position: 0, written: { as: "cv" }, file: FILE })).toEqual(["filled"]);
});

test("no click reaches a button or a link around an answer", async ({ page }) => {
  const reader = await show(
    page,
    `<form><button><label>Send me news <input type="checkbox"></label></button>
     <label>City <input role="combobox" aria-controls="cities"></label>
     <ul id="cities"><li role="option"><button>Puebla</button></li><li><a href="/out"><span role="option">Mexico City</span></a></li>
       <li><label for="terms"><span role="option">Merida</span></label></li></ul>
     <label><input type="checkbox" id="terms">I accept</label></form>`,
  );
  const seen = await watch(page);
  const form = await reader.read();
  if (form.is !== "form") throw new Error("the form is too big");
  const city = form.questions.findIndex(({ label }) => label === "City");
  const news = form.questions.findIndex(({ label }) => label.includes("news"));
  if (news >= 0) expect(await write(reader, at(news, { as: "checked", checked: true }))).toEqual(["by_hand"]);
  expect(form.questions[city]?.options).toEqual(["Puebla", "Mexico City", "Merida"]);
  expect(await write(reader, at(city, options(1)))).toEqual(["by_hand"]);
  expect(await write(reader, at(city, options(2)))).toEqual(["by_hand"]);
  await expect(page.getByLabel("I accept")).not.toBeChecked();
  expect(await seen()).toEqual([]);
});

test("a field that the page drew again is found, unless another one is equal", async ({ page }) => {
  const reader = await show(
    page,
    `<div id="a"><label>Name <input name="name"></label></div><div id="b"><label>Other <input name="x"></label><label>Other <input name="x"></label></div>
     <script>globalThis.again = () => { for (const id of ["a", "b"]) document.getElementById(id).innerHTML += ""; };</script>`,
  );
  await reader.read();
  await page.evaluate(() => {
    (globalThis as unknown as { again: () => void }).again();
  });
  expect(await write(reader, at(0, text("Mariana")), at(1, text("one")))).toEqual(["filled", "gone"]);
  await expect(page.getByLabel("Name")).toHaveValue("Mariana");
});

test("the mark goes away when the person changes the field", async ({ page }) => {
  const reader = await show(
    page,
    `<label>Name <input></label><label>City <input style="box-shadow: none"></label>`,
  );
  await reader.read();
  await write(reader, at(0, text("Mariana")), at(1, text("Puebla")));
  const [name, city] = [page.getByLabel("Name"), page.getByLabel("City")];
  await expect(name).toHaveAttribute("style", /box-shadow/u);
  await name.press("End");
  await name.pressSequentially(" L.");
  await expect(name).not.toHaveAttribute("style", /box-shadow/u);
  // It belongs to the person now, and an undo leaves it.
  expect(await reader.use("states", 1, [0, 1])).toEqual(["has_value", "filled"]);
  expect(await reader.use("undo", 1)).toEqual([]);
  await expect(name).toHaveValue("Mariana L.");
  await expect(city).toHaveValue("");
  await expect(city).toHaveAttribute("style", "box-shadow: none;");
});

test("a change of the person is theirs also after the marks went away", async ({ page }) => {
  const reader = await show(
    page,
    `<label>Name <input></label><label>City <input value="Puebla"></label><label>Street <input></label><label>Site <input id="site"></label>`,
  );
  await reader.read();
  const answers = [
    at(0, text("Mariana")),
    at(1, text("Puebla")),
    at(2, text("Roble 1")),
    at(3, text("a.example")),
  ];
  await write(reader, ...answers);
  await reader.use("unmark", 1);
  await page.getByLabel("Name").fill("Mari");
  await page.getByLabel("City").fill("Atlixco");
  await page.getByLabel("Street").press("ControlOrMeta+a");
  await page.getByLabel("Street").press("Delete");
  // No event tells of this change, as in the lists that a site draws.
  await page.evaluate(() => {
    for (const site of document.querySelectorAll<HTMLInputElement>("#site")) site.value = "b.example";
  });
  expect(await reader.use("states", 1, [0, 1, 2, 3])).toEqual([
    "has_value",
    "has_value",
    "empty",
    "has_value",
  ]);
  expect(await reader.use("undo", 1)).toEqual([]);
  await expect(page.getByLabel("Name")).toHaveValue("Mari");
});

test("an older reading cannot be filled", async ({ page }) => {
  const reader = await show(page, "<label>Name <input></label>");
  await reader.read();
  await reader.read();
  await expect(write(reader, at(0, text("Mariana")))).rejects.toThrow("newer form");
});

test("a list with a choice that the page draws by itself is respected", async ({ page }) => {
  const list = (words: string): string =>
    `<div><label id="l">Country</label><div style="border: 1px solid; height: 30px; display: flex">
      <div>${words}</div><input role="combobox" aria-labelledby="l" aria-controls="o"></div>
      <ul id="o" role="listbox"><li role="option">Chile</li><li role="option">Mexico</li></ul></div>`;
  for (const [words, state] of [
    ["Chile", "has_value"],
    ["Select...", "empty"],
    ["Selecciona una opción", "empty"],
  ] as const) {
    await page.unrouteAll();
    const reader = await show(page, list(words));
    await reader.read();
    expect(await reader.use("states", 1, [0])).toEqual([state]);
  }
});

test("a file that takes the place of its field is filled, and undo leaves it to the person", async ({
  page,
}) => {
  const reader = await show(
    page,
    `<div><label>Resume <input type="file"></label></div>
     <script>document.querySelector("input").addEventListener("change", (event) => {
       event.target.closest("div").textContent = event.target.files[0].name;
     });</script>`,
  );
  await reader.read();
  expect(await write(reader, { position: 0, written: { as: "cv" }, file: FILE })).toEqual(["filled"]);
  expect(await reader.use("undo", 1)).toEqual([0]);
});

test("a place is taken from the list that the page looks up, also inside the label of its field", async ({
  page,
}) => {
  const reader = await show(
    page,
    `<label>Location <input class="location-input"><span id="list"></span></label>
     <script>
       const field = document.querySelector("input"), list = document.querySelector("#list");
       let chosen = "";
       field.addEventListener("keydown", () => setTimeout(() => {
         list.innerHTML = '<span class="dropdown-location">Puebla, Mexico</span><span class="dropdown-location">Puebla, Spain</span>';
         for (const one of list.children) one.addEventListener("mousedown", () => { field.value = chosen = one.textContent; });
       }, 60));
       field.addEventListener("blur", () => { field.value = chosen; list.textContent = ""; });
     </script>`,
  );
  const seen = await watch(page);
  await reader.read();
  expect(await write(reader, at(0, text("Lima, Peru")))).toEqual(["not_kept"]);
  await expect(page.locator("input")).toHaveValue("");
  expect(await write(reader, at(0, text("Puebla, Mexico")))).toEqual(["filled"]);
  await expect(page.locator("input")).toHaveValue("Puebla, Mexico");
  expect(await seen()).toEqual([]);
});

test("the country of a phone is filled when the page shows only its prefix", async ({ page }) => {
  const reader = await show(
    page,
    `<div id="box" style="border:1px solid"><span id="shown"></span><input role="combobox" aria-label="Country" aria-controls="list"></div>
     <div id="list" role="listbox"></div>
     <script>
       const list = document.querySelector("#list"), shown = document.querySelector("#shown");
       document.querySelector("input").addEventListener("mousedown", () => {
         list.innerHTML = '<div role="option">Mexico +52</div><div role="option">Peru +51</div>';
         list.firstChild.addEventListener("click", () => { shown.replaceChildren("+", "52"); list.textContent = ""; });
       });
     </script>`,
  );
  await reader.read();
  await reader.use("openLists", 1, [0]);
  expect(await write(reader, at(0, options(0)))).toEqual(["filled"]);
});

test("a list that gets its options only when it opens takes the text of an answer", async ({ page }) => {
  const reader = await show(
    page,
    `<div style="border:1px solid"><span id="shown"></span><input role="combobox" aria-label="Degree" aria-controls="list"></div>
     <div id="list" role="listbox"></div>
     <script>
       const list = document.querySelector("#list"), shown = document.querySelector("#shown");
       document.querySelector("input").addEventListener("keydown", ({ key }) => {
         if (key !== "ArrowDown") return;
         setTimeout(() => {
           list.innerHTML = '<div role="option">Bachelor</div><div role="option">Master</div>';
           for (const one of list.children)
             one.addEventListener("click", () => { shown.textContent = one.textContent; list.textContent = ""; });
         }, 100);
       });
     </script>`,
  );
  await reader.read();
  expect(await write(reader, at(0, text("Doctor")))).toEqual(["not_kept"]);
  await expect(page.locator("#shown")).toHaveText("");
  expect(await write(reader, at(0, text("Master")))).toEqual(["filled"]);
  await expect(page.locator("#shown")).toHaveText("Master");
});

test("a field that already has the answer is filled, and undo leaves it", async ({ page }) => {
  const reader = await show(page, `<label>Name <input value="Mariana"></label><label>City <input></label>`);
  await reader.read();
  expect(await write(reader, at(0, text("Mariana")), at(1, text("Puebla")))).toEqual(["filled", "filled"]);
  expect(await reader.use("undo", 1)).toEqual([]);
  await expect(page.getByLabel("Name")).toHaveValue("Mariana");
  await expect(page.getByLabel("City")).toHaveValue("");
});

/** What a page can do with a field after the extension read it. */
const CHANGES: Readonly<Record<string, string>> = {
  "is hidden": `box.style.display = "none"`,
  "is out of the page": `box.style.cssText = "position:absolute;left:-9999px"`,
  "asks something else": `box.querySelector("span").textContent = "Do you have a disability?"`,
  "is for a password": `field.type = "password"`,
  "is in a hidden form": `const form = document.createElement("form"); form.hidden = true; document.body.append(form); form.append(box)`,
};
for (const [change, script] of Object.entries(CHANGES)) {
  for (const moment of ["before the fill", "when another field gets its answer", "when it gets the focus"]) {
    test(`a field that ${change} ${moment} gets nothing`, async ({ page }) => {
      const reader = await show(
        page,
        `<label>Email <input id="email"></label><div id="box"><label><span>Phone</span> <input id="phone"></label></div>`,
      );
      await reader.read();
      const change = `{ const box = document.querySelector("#box"); const field = document.querySelector("#phone"); ${script} }`;
      const [target, event] = moment === "when it gets the focus" ? ["#phone", "focus"] : ["#email", "input"];
      if (moment === "before the fill") await page.evaluate(change);
      else
        await page.evaluate(
          `document.querySelector("${target}").addEventListener("${event}", () => ${change})`,
        );
      expect(await write(reader, at(0, text("ana@correo.example")), at(1, text("555 0100")))).toEqual([
        "filled",
        "gone",
      ]);
      await expect(page.locator("#phone")).toHaveValue("");
    });
  }
}

test("a box and a choice whose words changed stay as they are", async ({ page }) => {
  const reader = await show(
    page,
    `<p><label><input type="checkbox" id="adult"> I am 18 or older</label></p>
     <label>Shift <select id="shift"><option value="">Select</option><option>Day</option><option>Night</option></select></label>`,
  );
  await reader.read();
  await page.evaluate(() => {
    const [words] = [...(document.querySelector("#adult")?.parentElement?.childNodes ?? [])].slice(-1);
    if (words) words.textContent = " I accept the terms";
    const [, , last] = document.querySelectorAll("#shift option");
    if (last) last.textContent = "I give my consent";
  });
  expect(await write(reader, at(0, { as: "checked", checked: true }), at(1, options(1)))).toEqual([
    "gone",
    "gone",
  ]);
  await expect(page.locator("#adult")).not.toBeChecked();
  await expect(page.locator("#shift")).toHaveValue("");
});

test("an answer under words that changed is not one that the person can keep", async ({ page }) => {
  const reader = await show(page, `<label><span>Street</span> <input></label>`);
  await reader.read();
  await page.getByRole("textbox").fill("Invented Street 1");
  const isText = { is: "text", text: "Invented Street 1" };
  expect(await reader.use("answer", 1, 0)).toMatchObject(isText);
  await page.evaluate(() => {
    const words = document.querySelector("span");
    if (words) words.textContent = "Do you have a disability?";
  });
  expect(await reader.use("answer", 1, 0)).toBeNull();
});

test("a field under a file field gets its answer after the page takes that one away", async ({ page }) => {
  const reader = await show(
    page,
    `<h2>Apply</h2><label>Name <input></label>
     <div id="cv"><div><label id="title" for="file">Resume*</label></div><input type="file" id="file"></div>
     <div><label>Cover letter <input type="file" id="letter"></label></div>`,
  );
  await reader.read();
  await page.evaluate(() => {
    const file = document.querySelector("#file");
    file?.addEventListener("change", () => {
      file.remove();
      document.querySelector("#cv")?.append("Mariana Lopez CV.pdf");
    });
  });
  const states = await write(
    reader,
    { position: 1, written: { as: "cv" }, file: FILE },
    { position: 2, written: { as: "letter" }, file: { ...FILE, name: "Mariana Lopez letter.pdf" } },
  );
  expect(states).toEqual(["filled", "filled"]);
});
