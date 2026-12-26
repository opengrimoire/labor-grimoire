import { CoreError, type Backend, type CvText, type FileKind, type SavedCv } from "$lib/backend";

/** One document of an application. */
export interface Paper {
  readonly job: string;
  readonly is: "cv" | "letter";
}

/** What happened with the last file that the person wanted. */
export type Outcome =
  | { readonly is: "nothing" }
  | { readonly is: "saving" }
  | { readonly is: "saved"; readonly paper: Paper; readonly file: SavedCv }
  /**
   * `unmade` is a problem with the file, and `unsaved` one with the place that the person chose. With `behind`, the last
   * changes are only on the page, so the file would not have them.
   */
  | { readonly is: "unmade" | "unsaved" | "behind"; readonly paper: Paper };

const NOTHING: Outcome = { is: "nothing" };

/** The files of the documents. It is the one owner of {@link Outcome}. */
export class FileStore {
  #outcome = $state.raw<Outcome>(NOTHING);
  #backend: Backend | undefined;

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /**
   * What to say beside a document. After a change of it, a saved file is not a file of it any more. A failure stays
   * until the next try.
   *
   * @param revision - The document as it is now, or nothing when it cannot be a file.
   */
  of(paper: Paper, revision: string | null): Outcome {
    const outcome = this.#outcome;
    if ("paper" in outcome && (outcome.paper.job !== paper.job || outcome.paper.is !== paper.is))
      return NOTHING;
    return outcome.is === "saved" && outcome.file.revision !== revision ? NOTHING : outcome;
  }

  /**
   * Asks the person for a place, and saves the document there. To close the dialog is not a failure.
   *
   * @param title - The title of the dialog.
   * @param rest - Ends with whether every change until now is in the core, so the file has them too.
   */
  async save(paper: Paper, kind: FileKind, title: string, rest: () => Promise<boolean>): Promise<void> {
    if (this.#outcome.is === "saving") return;
    this.#outcome = { is: "saving" };
    this.#outcome = (await rest()) ? await this.#try(paper, kind, title) : { is: "behind", paper };
  }

  async #try(paper: Paper, kind: FileKind, title: string): Promise<Outcome> {
    try {
      const core = this.#core();
      const file = await (paper.is === "cv"
        ? core.saveCv(paper.job, kind, title)
        : core.saveLetter(paper.job, kind, title));
      return file ? { is: "saved", paper, file } : NOTHING;
    } catch (error) {
      console.error(error);
      const isPlace = error instanceof CoreError && error.problem.kind === "save";
      return { is: isPlace ? "unsaved" : "unmade", paper };
    }
  }

  /** Reads the CV of a job as a machine does. */
  read(job: string, kind: FileKind): Promise<CvText> {
    return this.#core().cvText(job, kind);
  }

  #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }
}

export const files = new FileStore();
