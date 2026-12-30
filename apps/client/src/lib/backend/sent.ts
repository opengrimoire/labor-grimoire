import { readyFiles } from "./files";
import { array, boolean, nullable, object, string, type Infer } from "./schema";

/** Reads `SentView` in `crates/lg-app/src/sent.rs`. */
export const sentView = object({
  files: readyFiles,
  cv: nullable(string),
  letter: nullable(string),
  answers: array(object({ section: string, question: string, answer: string })),
  has_old_files: boolean,
});

export type SentView = Infer<typeof sentView>;
