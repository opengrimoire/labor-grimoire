import type { Backend } from "./backend";

export type { Backend } from "./backend";
export { CoreError, FILE_BYTES } from "./errors";
export type { FileProblem, LinkProblem, PostingProblem, Problem } from "./errors";
export type * from "./cv";
export type * from "./extension";
export type * from "./files";
export type * from "./find";
export type * from "./forms";
export type * from "./help";
export type * from "./server";
export { DIALECTS } from "./server";
export type * from "./job";
export type * from "./journal";
export type * from "./letter";
export type * from "./profile";
export type * from "./sent";
export type * from "./settings";
export type * from "./types";
export type * from "./window";
export { DETAILS, ENTRY_KINDS, LANGUAGES, LEVELS } from "./profile";
export { FILE_KINDS } from "./cv";
export { BASES, PERIODS } from "./forms";
export { CONDITIONS, JOB_FIELDS, LENGTHS, OUTCOMES, SCAM_SIGNS, STATES, WEIGHTS } from "./job";
export { CONTACT_FIELDS } from "./journal";
export { KEPT_PLACES } from "./letter";
export { DESIGNS, PAPERS, THEMES } from "./types";

/** Loads the core of this build. The build tool removes the branch that it does not need. */
export async function loadBackend(): Promise<Backend> {
  if (import.meta.env.MODE === "sample") return (await import("./sample")).sampleBackend();
  return (await import("./tauri")).tauriBackend;
}
