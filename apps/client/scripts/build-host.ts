/**
 * Builds the program that the browser starts, in the same profile as the app. The app looks for it beside itself. The
 * Tauri command runs this before it builds the app.
 */
import { execFileSync } from "node:child_process";

const isDebug = process.argv.includes("--debug") || process.env["TAURI_ENV_DEBUG"] === "true";
execFileSync("cargo", ["build", "--locked", "--package", "lg-host", ...(isDebug ? [] : ["--release"])], {
  stdio: "inherit",
});
