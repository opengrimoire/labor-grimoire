import { describe, expect, it } from "vitest";
import { checkMessage } from "./commit-messages.ts";
import { isAllowed } from "./licenses.ts";
import { checkFile, checkNames } from "./repository-rules.ts";

const messages = (file: string, source: string): string[] =>
  checkFile(file, source).map(({ message }) => message);

describe("repository rules", () => {
  it("finds a color outside the token file", () => {
    expect(messages("apps/client/src/a.css", "a { color: #0F5E6B }")).toHaveLength(1);
    expect(messages("apps/client/src/a.css", "a { color: rgb(1 2 3) }")).toHaveLength(1);
    expect(messages("apps/client/src/lib/styles/tokens.css", "a { color: #0F5E6B }")).toEqual([]);
    expect(messages("apps/client/src/a.css", "#app { color: var(--color-text) }")).toEqual([]);
    expect(messages("apps/client/src/a.css", "a { border: 1px solid red }")).toHaveLength(1);
    expect(
      messages("apps/client/src/a.css", "a { white-space: nowrap; color: var(--color-red) }"),
    ).toHaveLength(0);
  });

  it("finds names that differ only in their case", () => {
    expect(checkNames(["a/Side.svelte", "a/side.svelte.ts"])).toHaveLength(1);
    expect(checkNames(["a/Side.svelte", "a/side.ts", "b/side.svelte.ts"])).toEqual([]);
    expect(checkNames(["a/days.ts", "a/days.test.ts", "a/Days.ts"])).not.toEqual([]);
  });

  it("does not take a private method or a character for a color", () => {
    expect(
      messages("apps/client/src/a.ts", "class A { #add(): void {} b(): void { this.#add(); } }"),
    ).toEqual([]);
    expect(messages("apps/client/src/A.svelte", "<p>&#8203;</p>")).toEqual([]);
    expect(messages("apps/client/src/a.ts", 'const ink = "#add";')).toHaveLength(1);
  });

  it("finds native controls", () => {
    expect(messages("apps/client/src/A.svelte", "<select></select>")).toEqual(["native select"]);
    expect(messages("apps/client/src/a.ts", "if (window.confirm(text)) go();")).toHaveLength(1);
    expect(messages("apps/client/src/a.ts", "dialog.confirm(text)")).toEqual([]);
  });

  it("finds a press of the extension outside its module, and any way to send a form", () => {
    const [act, other] = ["extensions/chromium/src/page/form/act.ts", "extensions/chromium/src/worker.ts"];
    for (const code of ["button.click()", 'field.dispatchEvent(new Event("input"))']) {
      expect(messages(act, code)).toEqual([]);
      expect(messages(other, code)).toHaveLength(1);
    }
    for (const code of ["form.submit()", "form.requestSubmit()", 'press(field, "Enter")']) {
      expect(messages(act, code)).toHaveLength(1);
      expect(messages(other, code)).toHaveLength(1);
      expect(messages("apps/client/src/a.ts", code)).toEqual([]);
    }
  });

  it("finds a text outside the catalogs", () => {
    expect(messages("apps/client/src/A.svelte", `<p>{open ? "Close" : t.open}</p>`)).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", "<p title={`Close ${a}`}></p>")).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", `<p>{format("short", a)}{a === "x" ? 1 : 2}</p>`)).toEqual(
      [],
    );
    expect(messages("apps/client/src/A.svelte", "<p>Net sales</p>")).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", "<p title={`${a}: ${b}`}></p>")).toEqual([]);
    expect(messages("apps/client/src/A.svelte", `<p style:left="{a}px"></p>`)).toEqual([]);
    expect(messages("apps/client/src/A.svelte", '<button aria-label="Close"></button>')).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", '{#if a}<p title="No {a}">1</p>{/if}')).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", '<p class="x" title={t.close}>{t.sales}</p>')).toEqual([]);
  });
});

describe("commit messages", () => {
  it("accepts one conventional line", () => {
    expect(checkMessage("feat(data): read exact decimals\n")).toEqual([]);
    expect(checkMessage("fix: keep the cursor in the table")).toEqual([]);
  });

  it("refuses other shapes and attributions", () => {
    expect(checkMessage("Added things")).toHaveLength(1);
    expect(checkMessage("feat: a thing\n\nMore text")).toHaveLength(1);
    expect(checkMessage("feat: a thing\n\nCo-authored-by: A <a@example.org>")).toHaveLength(2);
    expect(checkMessage("feat: a thing from openai")).toHaveLength(1);
  });
});

describe("licenses", () => {
  it("evaluates expressions", () => {
    expect(isAllowed("MIT OR GPL-2.0-only")).toBe(true);
    expect(isAllowed("MIT AND GPL-2.0-only")).toBe(false);
    expect(isAllowed("(MIT OR Apache-2.0) AND Unicode-3.0")).toBe(true);
    expect(isAllowed("Unlicense/MIT")).toBe(true);
    expect(isAllowed("Apache-2.0 WITH LLVM-exception OR MIT")).toBe(true);
    expect(isAllowed("")).toBe(false);
  });
});

describe("the network rule", () => {
  it("keeps every request inside the polite client", () => {
    const net = "network outside crates/lg-sources/src/net/";
    expect(messages("crates/lg-app/src/find.rs", "let got = reqwest::get(address);")).toEqual([
      `${net}: reqwest`,
    ]);
    expect(messages("crates/lg-app/Cargo.toml", "reqwest.workspace = true")).toEqual([`${net}: reqwest`]);
    expect(messages("apps/client/src-tauri/src/lib.rs", "TcpStream::connect(place)")).toEqual([
      `${net}: TcpStream`,
    ]);
    expect(messages("crates/lg-sources/src/net/mod.rs", "use reqwest::Client;")).toEqual([]);
    expect(messages("crates/lg-sources/Cargo.toml", "reqwest.workspace = true")).toEqual([]);
    expect(messages("crates/lg-host/src/door.rs", "UnixStream::connect(place)")).toEqual([]);
  });
});
