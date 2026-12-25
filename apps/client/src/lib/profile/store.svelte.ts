import { preferences } from "$lib/app/preferences.svelte";
import { steps as shared, Steps } from "$lib/app/steps.svelte";
import { CoreError, type Backend, type Change, type Profile, type ProfileView } from "$lib/backend";

/** Tells what to ask for, from the profile as it is when the step has its turn. An empty list asks for nothing. */
export type Wish = (profile: Profile) => readonly Change[];

/** Whether the person has written nothing and brought no file. Preferences such as the languages do not count. */
function isEmpty({ profile, reviews }: ProfileView["dossier"]): boolean {
  const { person, introductions, entries, facts } = profile;
  const { links, ...details } = person;
  const lists = [reviews, links, introductions, entries, facts];
  return lists.every(({ length }) => length === 0) && Object.values(details).every((text) => !text);
}

/** The profile on the screen. The core owns it, and this is its last answer. */
export class ProfileStore {
  view = $state.raw<ProfileView>();
  /** The person has a profile, or chose to write one. It stays so until the app closes, also after an undo. */
  hasStarted = $state(false);
  readonly steps: Steps;
  #backend: Backend | undefined;

  constructor(steps = new Steps()) {
    this.steps = steps;
    steps.follow(({ view }) => {
      this.#show(view);
    });
  }

  /** Reads the profile. After a failure the page can ask for it again. */
  async load(backend: Backend | undefined = this.#backend): Promise<void> {
    if (!backend) return;
    this.#backend = backend;
    try {
      const view = await backend.profile();
      this.steps.start(backend, view);
      this.#show(view);
    } catch (error) {
      console.error(error);
    }
  }

  /** Asks for a change, as in {@link Steps.change}. */
  change(wish: Wish, writing?: string): Promise<boolean> {
    return this.steps.change(async () => {
      const { backend, view } = this.#ready();
      const changes = wish(view.dossier.profile);
      return changes.length === 0 ? undefined : this.#show(await backend.change(changes, writing));
    }, writing);
  }

  /** The person writes the profile without a file. */
  start(): void {
    this.hasStarted = true;
  }

  /**
   * Reads a file, or a pasted text, into the profile. Gives whether something in it was new.
   *
   * @param data - The bytes as Base64.
   * @throws {CoreError} The core cannot read or store it. The profile is then as before.
   */
  async receive(name: string, data: string): Promise<boolean> {
    const { backend } = this.#ready();
    let review: string | null;
    try {
      // It takes some seconds, and the person can write meanwhile, so it does not stand in the way of the steps.
      ({ review } = await backend.receive(name, data));
    } catch (error) {
      if (error instanceof CoreError && error.problem.kind === "not_kept") preferences.lost(error);
      throw error;
    }
    if (review === null) return false;
    // The answer can be older than the text that the person wrote meanwhile, so the page asks again in its turn.
    await this.steps.read(async () => this.#show(await backend.profile()));
    this.steps.stored();
    return true;
  }

  #ready(): { readonly backend: Backend; readonly view: ProfileView } {
    if (!this.#backend || !this.view) throw new Error("the profile is not there yet");
    return { backend: this.#backend, view: this.view };
  }

  #show(view: ProfileView): ProfileView {
    this.view = view;
    if (!isEmpty(view.dossier)) this.hasStarted = true;
    return view;
  }
}

export const profile = new ProfileStore(shared);
