import { FILE_KINDS } from "./cv";
import { ofRow } from "./job";
import { array, object, oneOf, string, type Infer } from "./schema";

/** The documents of an application. They match `Kind` in `crates/lg-document/src/model.rs`. */
export const DOCUMENTS = ["cv", "letter"] as const;

/** Reads a list of `ReadyFile` in `crates/lg-app/src/prepare.rs`. */
export const readyFiles = array(
  object({ name: string, document: oneOf(...DOCUMENTS), kind: oneOf(...FILE_KINDS) }),
);

/** Reads `FilesView` in `crates/lg-app/src/prepare.rs`. */
export const filesView = object({ ...ofRow, files: readyFiles });

export type FilesView = Infer<typeof filesView>;
export type ReadyFile = FilesView["files"][number];
