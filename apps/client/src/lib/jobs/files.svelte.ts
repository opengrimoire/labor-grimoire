import { CoreError, type Backend, type CvText, type CvView, type FileKind, type SavedCv } from "$lib/backend";

/** What happened with the last file that the person wanted. */
export type Outcome =
  | { readonly is: "nothing" }
  | { readonly is: "saving" }
  | { readonly is: "saved"; readonly job: string; readonly file: SavedCv }
  /** `unmade` is a problem with the file, and `unsaved` one with the place that the person chose. */
  | { readonly is: "unmade" | "unsaved"; readonly job: string };

const NOTHING: Outcome = { is: "nothing" };

/** The files of a CV. It is the one owner of {@link Outcome}. */
export class FileStore {
  #outcome = $state.raw<Outcome>(NOTHING);
  #backend: Backend | undefined;

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /**
   * What to say beside the CV of a job. After a change of the CV, a saved file is not a file of it any more. A failure
   * stays until the next try.
   */
  of(job: string, view: CvView): Outcome {
    const outcome = this.#outcome;
    if ("job" in outcome && outcome.job !== job) return NOTHING;
    return outcome.is === "saved" && outcome.file.revision !== view.revision ? NOTHING : outcome;
  }

  /**
   * Asks the person for a place, and saves the CV there. To close the dialog is not a failure.
   *
   * @param title - The title of the dialog.
   * @param rest - Ends when every change until now is in the core, so the file has them too.
   */
  async save(job: string, kind: FileKind, title: string, rest: () => Promise<unknown>): Promise<void> {
    if (this.#outcome.is === "saving") return;
    this.#outcome = { is: "saving" };
    await rest();
    this.#outcome = await this.#try(job, kind, title);
  }

  async #try(job: string, kind: FileKind, title: string): Promise<Outcome> {
    try {
      const file = await this.#core().saveCv(job, kind, title);
      return file ? { is: "saved", job, file } : NOTHING;
    } catch (error) {
      console.error(error);
      const isPlace = error instanceof CoreError && error.problem.kind === "save";
      return { is: isPlace ? "unsaved" : "unmade", job };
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
