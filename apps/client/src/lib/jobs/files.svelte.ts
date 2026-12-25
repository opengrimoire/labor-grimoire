import { CoreError, type Backend, type CvText, type CvView, type FileKind, type SavedCv } from "$lib/backend";

/** What happened with the last file that the person wanted. */
export type Outcome =
  | { readonly is: "nothing" }
  | { readonly is: "saving" }
  | { readonly is: "saved"; readonly view: CvView; readonly file: SavedCv }
  /** `unmade` is a problem with the file, and `unsaved` one with the place that the person chose. */
  | { readonly is: "unmade" | "unsaved"; readonly view: CvView };

/** How a try ended, when there is something to say. */
type End = { readonly is: "saved"; readonly file: SavedCv } | { readonly is: "unmade" | "unsaved" };

const NOTHING: Outcome = { is: "nothing" };

/** The files of a CV. It is the one owner of {@link Outcome}. */
export class FileStore {
  #outcome = $state.raw<Outcome>(NOTHING);
  #backend: Backend | undefined;

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** What to say beside this CV. After a change of the CV, the last file is not a file of it any more. */
  of(view: CvView): Outcome {
    const outcome = this.#outcome;
    return "view" in outcome && outcome.view !== view ? NOTHING : outcome;
  }

  /**
   * Asks the person for a place, and saves the CV there. To close the dialog is not a failure. What happened belongs to
   * the CV of that moment, and not to the one on the screen, which can still wait for the last change.
   *
   * @param title - The title of the dialog.
   * @param settled - Gives the CV with every change, or nothing when another job is open.
   */
  async save(
    job: string,
    kind: FileKind,
    title: string,
    settled: (job: string) => Promise<CvView | undefined>,
  ): Promise<void> {
    if (this.#outcome.is === "saving") return;
    this.#outcome = { is: "saving" };
    const end = await this.#try(job, kind, title);
    const view = await settled(job);
    this.#outcome = view && end ? { ...end, view } : NOTHING;
  }

  async #try(job: string, kind: FileKind, title: string): Promise<End | undefined> {
    try {
      const file = await this.#core().saveCv(job, kind, title);
      return file ? { is: "saved", file } : undefined;
    } catch (error) {
      console.error(error);
      const isPlace = error instanceof CoreError && error.problem.kind === "save";
      return { is: isPlace ? "unsaved" : "unmade" };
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
