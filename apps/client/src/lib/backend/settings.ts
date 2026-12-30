import { array, integer, object, oneOf, string, type Infer } from "./schema";

/** The version of the app, the address of its code and the hosts that it can ask. It reads `About` in `crates/lg-app/src/about.rs`. */
export const about = object({
  version: string,
  code: string,
  companies: array(string),
  search: array(string),
});
export type About = Infer<typeof about>;

/** Why nothing happens with a backup. They match `BackupProblem` in `crates/lg-app/src/data.rs`. */
export const BACKUP_PROBLEMS = [
  "damaged",
  "newer",
  "too_large",
  "unreadable",
  "inside",
  "not_chosen",
] as const;
export type BackupProblem = (typeof BACKUP_PROBLEMS)[number];

/** What a backup has. It reads `BackupView` in `crates/lg-app/src/data.rs`. */
export const backupView = object({ name: string, jobs: integer });
export type BackupView = Infer<typeof backupView>;

/** What is still there after everything else was deleted. They match `Left` in `crates/lg-app/src/data.rs`. */
export const LEFT = ["traces", "documents", "key", "extension"] as const;
export type Left = (typeof LEFT)[number];
export const lefts = array(oneOf(...LEFT));
