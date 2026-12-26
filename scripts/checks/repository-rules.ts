import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { parse } from "svelte/compiler";

/** One broken rule, with its place. */
export interface Problem {
  file: string;
  line: number;
  message: string;
}

/** The only files that may hold color values. */
const COLOR_FILES = new Set(["apps/client/src/lib/styles/tokens.css"]);

/** Development pages are not part of a release, so their texts are not translated. */
const DEVELOPMENT_PAGES = "apps/client/src/dev/";

/** Attributes that a person can read or hear. */
const TEXT_ATTRIBUTES = new Set([
  "alt",
  "aria-description",
  "aria-label",
  "aria-placeholder",
  "aria-roledescription",
  "aria-valuetext",
  "label",
  "placeholder",
  "title",
]);

/** A color value. `#add()` is a private method and `&#8203;` is a character. */
const COLOR =
  /(?<![.&])#(?:[0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})\b(?!\()|\b(?:rgba?|hsla?|hwb|lab|lch|oklch|oklab|color)\(/giu;
/** Color names in a declaration. The list has the names that people really type. */
const NAMED_COLOR =
  /(?:color|background|border[a-z-]*|fill|stroke|outline|shadow)\s*:[^;{}"]*(?<![\w-])(?:black|white|red|green|blue|yellow|orange|purple|pink|gr[ae]y|silver|gold|navy|teal)(?![\w-])/giu;
const NATIVE_DIALOG =
  /\b(?:window|globalThis)\s*\.\s*(?:confirm|alert|prompt)\b|(?<![.\w])(?:confirm|alert|prompt)\(/gu;
/** The only file of the extension that can press something in a page. */
const ACTS = "extensions/chromium/src/page/form/act.ts";
const PRESS = /\.click\(|\bdispatchEvent\b/gu;
const SUBMIT = /\b(?:requestSubmit|submit)\s*\(|["'`]Enter["'`]/gu;
/** The only places that can ask the internet, so each request keeps the limits and the rules for the sites. */
const NET = ["crates/lg-sources/src/net/", "crates/lg-sources/Cargo.toml"];
const NETWORK =
  /\breqwest\b|\bTcp(?:Stream|Listener|Socket)\b|\bUdpSocket\b|\blookup_host\b|\bToSocketAddrs\b/gu;
const LETTER = /\p{L}/u;

/** Returns the 1-based line of a character position. */
function lineAt(source: string, position: number): number {
  return source.slice(0, position).split("\n").length;
}

function matches(file: string, source: string, pattern: RegExp, message: string): Problem[] {
  return [...source.matchAll(pattern)].map((match) => ({
    file,
    line: lineAt(source, match.index),
    message: `${message}: ${match[0]}`,
  }));
}

/** Any node of the Svelte syntax tree. Only the fields that the checks read are described. */
interface SyntaxNode {
  type: string;
  start: number;
  name?: string;
  data?: string;
  value?: unknown;
  operator?: string;
}

function isSyntaxNode(value: unknown): value is SyntaxNode {
  return (
    typeof value === "object" &&
    value !== null &&
    "type" in value &&
    typeof value.type === "string" &&
    "start" in value &&
    typeof value.start === "number"
  );
}

function visit(value: unknown, onNode: (node: SyntaxNode) => boolean): void {
  if (Array.isArray(value)) {
    for (const item of value) visit(item, onNode);
    return;
  }
  if (typeof value !== "object" || value === null) return;
  if (isSyntaxNode(value) && !onNode(value)) return;
  for (const child of Object.values(value)) visit(child, onNode);
}

/** Child fields of an expression that can be shown. A call or a comparison is not shown text. */
const SHOWN_PARTS: Record<string, readonly string[]> = {
  ConditionalExpression: ["consequent", "alternate"],
  LogicalExpression: ["left", "right"],
  BinaryExpression: ["left", "right"],
  TemplateLiteral: ["quasis", "expressions"],
  ExpressionTag: ["expression"],
  HtmlTag: ["expression"],
};

/** Returns the written part of a template, which the tree keeps beside its raw form. */
function templateText(value: unknown): string {
  if (typeof value !== "object" || value === null || !("raw" in value)) return "";
  return typeof value.raw === "string" ? value.raw : "";
}

/** Tells whether a value shows letters that are written in the source. */
function showsLiteralText(value: unknown): boolean {
  if (Array.isArray(value)) return value.some(showsLiteralText);
  if (!isSyntaxNode(value)) return false;
  if (value.type === "Text") return LETTER.test(value.data ?? "");
  if (value.type === "Literal") return typeof value.value === "string" && LETTER.test(value.value);
  if (value.type === "TemplateElement") return LETTER.test(templateText(value.value));
  if (value.type === "BinaryExpression" && value.operator !== "+") return false;
  const fields = new Map<string, unknown>(Object.entries(value));
  return (SHOWN_PARTS[value.type] ?? []).some((part) => showsLiteralText(fields.get(part)));
}

/** Finds native selects and texts that are not in the catalogs. */
export function checkTemplate(file: string, source: string): Problem[] {
  const problems: Problem[] = [];
  const add = (node: SyntaxNode, message: string): void => {
    problems.push({ file, line: lineAt(source, node.start), message });
  };
  visit(parse(source, { modern: true }).fragment, (node) => {
    // A style has units and names, never a text.
    if (node.type === "StyleDirective") return false;
    if (node.type === "RegularElement" && node.name === "select") add(node, "native select");
    if (["Text", "ExpressionTag", "HtmlTag"].includes(node.type) && showsLiteralText(node)) {
      add(node, "text outside the catalogs");
    }
    if (node.type !== "Attribute") return true;
    if (TEXT_ATTRIBUTES.has(node.name ?? "") && showsLiteralText(node.value)) {
      add(node, `text outside the catalogs in "${node.name ?? ""}"`);
    }
    return false;
  });
  return problems;
}

/** Applies every rule that fits a file. */
export function checkFile(file: string, source: string): Problem[] {
  const problems: Problem[] = [];
  if (!COLOR_FILES.has(file)) {
    problems.push(...matches(file, source, COLOR, "color outside the token file"));
    if (!/\.(?:ts|rs)$/u.test(file)) {
      problems.push(...matches(file, source, NAMED_COLOR, "color outside the token file"));
    }
  }
  if (/\.(?:svelte|ts)$/u.test(file)) problems.push(...matches(file, source, NATIVE_DIALOG, "native dialog"));
  if (/(?:\.rs|\/Cargo\.toml)$/u.test(file) && !NET.some((place) => file.startsWith(place))) {
    problems.push(...matches(file, source, NETWORK, `network outside ${NET[0] ?? ""}`));
  }
  if (file.startsWith("extensions/chromium/src/")) {
    problems.push(...matches(file, source, SUBMIT, "a way to send a form"));
    if (file !== ACTS) problems.push(...matches(file, source, PRESS, `press outside ${ACTS}`));
  }
  if (file.endsWith(".svelte") && !file.startsWith(DEVELOPMENT_PAGES)) {
    problems.push(...checkTemplate(file, source));
  }
  return problems;
}

/**
 * Finds files that an import can confuse where the case of a name does not count, as on Windows.
 *
 * `Side.svelte` and `side.svelte.ts` are such a pair, because an import of the second one leaves out `.ts`.
 */
export function checkNames(files: readonly string[]): Problem[] {
  const seen = new Map<string, { file: string; name: string }>();
  const problems: Problem[] = [];
  for (const file of files) {
    for (const name of new Set([file, file.replace(/\.ts$/u, "")])) {
      const other = seen.get(name.toLowerCase());
      if (other === undefined) seen.set(name.toLowerCase(), { file, name });
      else if (other.name !== name) {
        problems.push({ file, line: 1, message: `name that Windows confuses with ${other.file}` });
      }
    }
  }
  return problems;
}

function trackedFiles(): string[] {
  const output = execFileSync(
    "git",
    [
      "ls-files",
      "--cached",
      "--others",
      "--exclude-standard",
      "apps/client/src",
      "apps/client/src-tauri",
      "crates",
      "extensions",
    ],
    { encoding: "utf8" },
  );
  return output
    .split("\n")
    .filter(
      (file) =>
        /(?:\.(?:svelte|ts|css|rs)|\/Cargo\.toml)$/u.test(file) &&
        !/(?:^|\/)(?:fixtures|tests?)\//u.test(file),
    );
}

if (import.meta.main) {
  const files = trackedFiles();
  const problems = [
    ...checkNames(files),
    ...files.flatMap((file) => checkFile(file, readFileSync(file, "utf8"))),
  ];
  for (const { file, line, message } of problems) console.error(`${file}:${String(line)} ${message}`);
  if (problems.length > 0) process.exitCode = 1;
  else console.log("Repository rules: no problem");
}
