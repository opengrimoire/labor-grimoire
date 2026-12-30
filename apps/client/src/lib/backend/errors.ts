import { HELP_PROBLEMS } from "./help";
import { serverProblem } from "./server";
import { BACKUP_PROBLEMS } from "./settings";
import { object, oneOf, SchemaError, string, variant, type Infer } from "./schema";
import { NOT_KEPT } from "./types";

/** Why a file cannot be read. They match `ImportError` in `crates/lg-import/src/lib.rs`. */
export const FILE_PROBLEMS = [
  "too_large",
  "too_long",
  "unsupported",
  "damaged",
  "locked",
  "no_text",
] as const;
export type FileProblem = (typeof FILE_PROBLEMS)[number];

/** Why a text cannot be saved as a job. They match `PostingError` in `crates/lg-jobs/src/job.rs`. */
export const POSTING_PROBLEMS = ["empty", "too_long"] as const;
export type PostingProblem = (typeof POSTING_PROBLEMS)[number];

/** Why a link gives no job. It matches `LinkProblem` in `crates/lg-app/src/link.rs`. */
const linkProblem = variant("why", {
  address: object({ why: oneOf("address") }),
  forbidden: object({ why: oneOf("forbidden"), site: string }),
  gone: object({ why: oneOf("gone") }),
  unreadable: object({ why: oneOf("unreadable") }),
  busy: object({ why: oneOf("busy") }),
  unreachable: object({ why: oneOf("unreachable") }),
});
export type LinkProblem = Infer<typeof linkProblem>;

/** The largest file that the core reads, in bytes. It matches `FILE_BYTES` in `crates/lg-import/src/lib.rs`. */
export const FILE_BYTES = 20 * 1024 * 1024;

/**
 * Reads what a command threw. The kinds match `Failure` in `crates/lg-app/src/failure.rs` and `CommandError` in
 * `src-tauri/src/commands.rs`.
 */
const problem = variant("kind", {
  not_kept: object({ kind: oneOf("not_kept"), detail: oneOf(...NOT_KEPT) }),
  too_long: object({ kind: oneOf("too_long") }),
  too_many: object({ kind: oneOf("too_many") }),
  refused: object({ kind: oneOf("refused"), detail: string }),
  file: object({ kind: oneOf("file"), detail: oneOf(...FILE_PROBLEMS) }),
  reader: object({ kind: oneOf("reader"), detail: string }),
  posting: object({ kind: oneOf("posting"), detail: oneOf(...POSTING_PROBLEMS) }),
  link: object({ kind: oneOf("link"), detail: linkProblem }),
  help: object({ kind: oneOf("help"), detail: oneOf(...HELP_PROBLEMS) }),
  server: object({ kind: oneOf("server"), detail: serverProblem }),
  backup: object({ kind: oneOf("backup"), detail: oneOf(...BACKUP_PROBLEMS) }),
  document: object({ kind: oneOf("document") }),
  save: object({ kind: oneOf("save") }),
  no_job: object({ kind: oneOf("no_job") }),
  no_company: object({ kind: oneOf("no_company") }),
  too_many_companies: object({ kind: oneOf("too_many_companies") }),
  open: object({ kind: oneOf("open") }),
  window: object({ kind: oneOf("window"), detail: string }),
});
export type Problem = Infer<typeof problem>;

/** What a problem says in the log of a developer. */
function described(problem: Problem): string {
  if (!("detail" in problem)) return problem.kind;
  const { detail } = problem;
  if (typeof detail === "string") return `${problem.kind}: ${detail}`;
  const site = "site" in detail ? `, ${detail.site}` : "";
  return `${problem.kind}: ${detail.why}${site}`;
}

/** A command of the core failed. The problem tells what the interface can say about it. */
export class CoreError extends Error {
  override readonly name = "CoreError";

  constructor(readonly problem: Problem) {
    super(described(problem));
  }
}

/** Reads what a command threw. Something that no command throws stays as it is. */
export function readError(thrown: unknown): unknown {
  try {
    return new CoreError(problem(thrown, "error"));
  } catch (error) {
    if (error instanceof SchemaError) return thrown;
    throw error;
  }
}
