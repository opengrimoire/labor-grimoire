/**
 * Builds the program that the browser starts, in the same profile as the app. The app looks for it beside itself. The
 * Tauri command runs this before it builds the app.
 *
 * With `--package` it also gives the program to the packages, with the name that Tauri wants for a program of a system.
 */
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import path from "node:path";

const NAME = "labor-host";
/** The place that `tauri.package.json` names, which is not in Git. */
const FOLDER = path.join(import.meta.dirname, "../src-tauri/build");
/** What cargo tells about all that it builds can be long. */
const LONGEST_ANSWER = 64 * 1024 * 1024;

const isDebug = process.argv.includes("--debug") || process.env["TAURI_ENV_DEBUG"] === "true";
const isForPackage = process.argv.includes("--package");
const answer = execFileSync(
  "cargo",
  ["build", "--locked", "--package", "lg-host", "--message-format=json-render-diagnostics"].concat(
    isDebug ? [] : ["--release"],
  ),
  { stdio: ["ignore", "pipe", "inherit"], encoding: "utf8", maxBuffer: LONGEST_ANSWER },
);

/** The path of the program, from one line of the answer of cargo. */
function programOf(line: string): string | undefined {
  const message: unknown = line.startsWith("{") ? JSON.parse(line) : undefined;
  if (typeof message !== "object" || message === null || !("executable" in message)) return undefined;
  const program = message.executable;
  return typeof program === "string" && path.parse(program).name === NAME ? program : undefined;
}

if (isForPackage) {
  const program = answer
    .split("\n")
    .map(programOf)
    .find((found) => found !== undefined);
  if (program === undefined) throw new Error(`cargo did not say where ${NAME} is`);
  const system = execFileSync("rustc", ["--print", "host-tuple"], { encoding: "utf8" }).trim();
  mkdirSync(FOLDER, { recursive: true });
  copyFileSync(program, path.join(FOLDER, `${NAME}-${system}${path.extname(program)}`));
}
