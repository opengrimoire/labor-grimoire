import type { Backend } from "./backend";

export type { Backend } from "./backend";
export { CoreError } from "./errors";
export type * from "./types";
export { LANGUAGES, THEMES } from "./types";

/** Loads the core of this build. The build tool removes the branch that it does not need. */
export async function loadBackend(): Promise<Backend> {
  if (import.meta.env.MODE === "sample") return (await import("./sample")).sampleBackend();
  return (await import("./tauri")).tauriBackend;
}
