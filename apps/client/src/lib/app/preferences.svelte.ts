import {
  CoreError,
  type Backend,
  type Language,
  type NotKept,
  type Preferences as Stored,
  type Setting,
  type Theme,
} from "$lib/backend";
import { systemLanguage, words } from "$lib/texts/index.svelte";

/** The choices of the user. They have an effect at once, and the core keeps them. */
class Preferences {
  theme = $state<Theme>("system");
  /** Why what the person does now is lost at the end, or nothing when it is kept. */
  notKept = $state<NotKept | null>(null);
  #backend: Backend | undefined;
  #saved = Promise.resolve();
  /** The reason that was there when the app opened. Nothing that happens later takes it away. */
  #sinceStart: NotKept | null = null;

  /** Reads the choices and applies them. The first start follows the language and theme of the system. */
  async load(backend: Backend): Promise<void> {
    this.#backend = backend;
    let stored: Stored | undefined;
    try {
      stored = await backend.preferences();
    } catch (error) {
      console.error(error);
    }
    this.#sinceStart = stored ? stored.not_kept : "folder";
    this.notKept = this.#sinceStart;
    this.theme = stored?.theme ?? "system";
    words.language = stored?.language ?? systemLanguage();
    this.#show();
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      this.#show();
    });
  }

  async chooseTheme(theme: Theme): Promise<void> {
    this.theme = theme;
    this.#show();
    await this.#save({ name: "theme", value: theme });
  }

  async chooseLanguage(language: Language): Promise<void> {
    words.language = language;
    this.#show();
    await this.#save({ name: "language", value: language });
  }

  /** Puts the theme and the language on the page itself, where the styles and screen readers find them. */
  #show(): void {
    const isDark =
      this.theme === "system" ? matchMedia("(prefers-color-scheme: dark)").matches : this.theme === "dark";
    document.documentElement.dataset["theme"] = isDark ? "dark" : "light";
    document.documentElement.lang = words.language;
  }

  /** Saves one choice after another, so an older one never replaces a newer one. */
  #save(setting: Setting): Promise<void> {
    this.#saved = this.#saved.then(() => this.#store(setting));
    return this.#saved;
  }

  async #store(setting: Setting): Promise<void> {
    try {
      await this.#backend?.saveSetting(setting);
    } catch (error) {
      // The choice works until the app closes, and the page says so.
      this.lost(error);
    }
  }

  /** Ends when the last choice is stored. */
  rest(): Promise<void> {
    return this.#saved;
  }

  /** The core could not store something, so what the person does now is lost at the end. */
  lost(error: unknown): void {
    console.error(error);
    const isKnown = error instanceof CoreError && error.problem.kind === "not_kept";
    this.notKept ??= isKnown ? error.problem.detail : "folder";
  }

  /** The core stored something again, for example because the disk has space now. */
  kept(): void {
    this.notKept = this.#sinceStart;
  }
}

export const preferences = new Preferences();
