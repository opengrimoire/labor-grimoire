import { CoreError, FILE_BYTES, type FileProblem } from "$lib/backend";
import { profile, type ProfileStore } from "./store.svelte";

/** Why a file changed nothing. `known` is no failure: the profile already had everything. */
export type Outcome = FileProblem | "known" | "too_many" | "not_saved" | "unread";

/** What happened to a file that changed nothing. A pasted text has no name. */
export interface Result {
  readonly name: string;
  readonly outcome: Outcome;
}

/** What the app does with the files now. */
export type Phase =
  | { readonly is: "waiting" }
  | { readonly is: "reading"; readonly name: string }
  | { readonly is: "ended"; readonly results: readonly Result[] };

/** One file, or a pasted text. */
interface Source {
  readonly name: string;
  readonly data: Blob;
  /** The pasted text, which leaves its field when the profile has it. */
  readonly text?: string;
}

const WAITING: Phase = { is: "waiting" };

/** The bytes as Base64. It fails for something that is not a file, such as a folder. */
function toBase64(data: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const { result } = reader;
      // The result is "data:<type>;base64,<bytes>", and an empty file has no bytes.
      if (typeof result === "string") resolve(data.size === 0 ? "" : result.slice(result.indexOf(",") + 1));
      else reject(new Error("the browser gave no text"));
    };
    reader.onerror = () => {
      reject(reader.error ?? new Error("the browser cannot read the file"));
    };
    reader.readAsDataURL(data);
  });
}

function outcomeOf(error: unknown): Outcome {
  if (!(error instanceof CoreError)) return "unread";
  const { problem } = error;
  if (problem.kind === "file") return problem.detail;
  if (problem.kind === "too_many" || problem.kind === "too_long") return problem.kind;
  return problem.kind === "not_kept" ? "not_saved" : "unread";
}

/** Brings files and pasted texts into the profile, one after another. It works on every page of the app. */
export class Intake {
  phase = $state.raw<Phase>(WAITING);
  /** The text that the person pasted. It stays until the app read it. */
  text = $state("");
  /** The field for one more CV is open. */
  isOpen = $state(false);
  readonly #store: ProfileStore;
  readonly #waiting: Source[] = [];

  constructor(store: ProfileStore) {
    this.#store = store;
  }

  /** Reads files after the ones that already wait. */
  async bring(sources: readonly Source[]): Promise<void> {
    this.#waiting.push(...sources);
    if (this.phase.is === "reading") return;
    const results: Result[] = [];
    let isNew = false;
    for (let source = this.#waiting.shift(); source; source = this.#waiting.shift()) {
      const { name } = source;
      this.phase = { is: "reading", name };
      const outcome = await this.#read(source);
      if (outcome !== "new") {
        results.push({ name, outcome });
        continue;
      }
      isNew = true;
      if (source.text === this.text) this.text = "";
    }
    this.phase = results.length === 0 ? WAITING : { is: "ended", results };
    if (isNew && results.length === 0) this.isOpen = false;
  }

  bringFiles(files: Iterable<File>): Promise<void> {
    return this.bring([...files].map((data) => ({ name: data.name, data })));
  }

  /** Reads the pasted text. */
  bringText(): Promise<void> {
    const { text } = this;
    return this.bring([{ name: "", data: new Blob([text]), text }]);
  }

  open(): void {
    this.isOpen = true;
    this.forget();
  }

  close(): void {
    this.isOpen = false;
    this.forget();
  }

  /** The person has seen the results. */
  forget(): void {
    if (this.phase.is === "ended") this.phase = WAITING;
  }

  async #read({ name, data }: Source): Promise<Outcome | "new"> {
    if (data.size > FILE_BYTES) return "too_large";
    try {
      return (await this.#store.receive(name, await toBase64(data))) ? "new" : "known";
    } catch (error) {
      console.error(error);
      return outcomeOf(error);
    }
  }
}

export const intake = new Intake(profile);
