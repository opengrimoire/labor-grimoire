import {
  CoreError,
  type Backend,
  type Design,
  type Language,
  type NotKept,
  type Paper,
  type Preferences as Stored,
  type Setting,
  type Theme,
} from "$lib/backend";
import { words } from "$lib/texts/index.svelte";
import { systemLanguage } from "$lib/texts/language";

/** The days before the app reminds, until the core says its own. */
const USUAL_DAYS = 7;

/** The choices of the user. They have an effect at once, and the core keeps them. */
class Preferences {
  theme = $state<Theme>("system");
  /** The dark colors show now, by choice or because the system has them. */
  isDark = $state(false);
  /** How the documents look. */
  design = $state<Design>("sans");
  /** The page of the documents. Nothing means the usual one of the country of the person. */
  paper = $state<Paper | null>(null);
  /** How many days after a sending the app reminds. */
  interval = $state(USUAL_DAYS);
  /** The person lets the app offer the help of an AI. */
  help = $state(false);
  /** Why the profile is not stored. */
  #profileLost = $state<NotKept | null>(null);
  /** Why a choice is not stored. */
  #choiceLost = $state<NotKept | null>(null);
  /** The reason that was there when the app opened. Nothing that happens later takes it away. */
  #sinceStart = $state<NotKept | null>(null);
  #backend: Backend | undefined;
  #saved = Promise.resolve();
  /** Choices that are not stored yet, with the newest last. */
  #unsaved: readonly Setting[] = [];

  /** Why what the person does now is lost at the end, or nothing when it is kept. */
  get notKept(): NotKept | null {
    return this.#sinceStart ?? this.#profileLost ?? this.#choiceLost;
  }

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
    this.theme = stored?.theme ?? "system";
    this.design = stored?.design ?? "sans";
    this.paper = stored?.paper ?? null;
    this.interval = stored?.interval ?? USUAL_DAYS;
    this.help = stored?.help ?? false;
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

  /** Changes between light and dark, from what shows now. */
  toggleTheme(): Promise<void> {
    return this.chooseTheme(this.isDark ? "light" : "dark");
  }

  async chooseLanguage(language: Language): Promise<void> {
    words.language = language;
    this.#show();
    await this.#save({ name: "language", value: language });
  }

  /** The core draws with the design that it has, so the page changes after the core knows it. */
  async chooseDesign(design: Design): Promise<void> {
    await this.#save({ name: "design", value: design });
    this.design = design;
  }

  /** As with the design, the core draws with it. */
  async choosePaper(paper: Paper | null): Promise<void> {
    await this.#save({ name: "paper", value: paper });
    this.paper = paper;
  }

  /** The core has the next dates, so the page changes after the core knows it. */
  async chooseInterval(days: number): Promise<void> {
    await this.#save({ name: "interval", value: days });
    this.interval = days;
  }

  /** The core refuses a request while the help is off, so the page changes after the core knows it. */
  async chooseHelp(isOn: boolean): Promise<void> {
    await this.#save({ name: "help", value: isOn });
    this.help = isOn;
  }

  /** Puts the theme and the language on the page itself, where the styles and screen readers find them. */
  #show(): void {
    const root = document.documentElement;
    this.isDark =
      this.theme === "system" ? matchMedia("(prefers-color-scheme: dark)").matches : this.theme === "dark";
    const theme = this.isDark ? "dark" : "light";
    if (root.dataset["theme"] !== theme) {
      // Everything changes at once. Without this, each part fades at its own speed.
      root.dataset["changesTheme"] = "";
      root.dataset["theme"] = theme;
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          delete root.dataset["changesTheme"];
        });
      });
    }
    root.lang = words.language;
  }

  /** Saves one choice after another, so an older one never replaces a newer one. */
  #save(setting: Setting): Promise<void> {
    this.#unsaved = [...this.#unsaved.filter(({ name }) => name !== setting.name), setting];
    return this.#store();
  }

  /** Stores what is not stored yet, after what is on its way. */
  #store(): Promise<void> {
    this.#saved = this.#saved.then(async () => {
      try {
        for (const setting of this.#unsaved) {
          await this.#backend?.saveSetting(setting);
          this.#unsaved = this.#unsaved.filter((one) => one !== setting);
        }
        this.#choiceLost = null;
      } catch (error) {
        // The choice works until the app closes, and the page says so.
        console.error(error);
        this.#choiceLost = reasonOf(error);
      }
    });
    return this.#saved;
  }

  /** Ends when nothing waits. Gives whether every choice is stored. */
  async rest(): Promise<boolean> {
    if (this.#unsaved.length > 0) await this.#store();
    await this.#saved;
    return this.#unsaved.length === 0;
  }

  /** The core could not store the profile, so what the person writes now is lost at the end. */
  lost(error: CoreError): void {
    this.#profileLost = reasonOf(error);
  }

  /** The profile is stored again, for example because the disk has space now. */
  kept(): void {
    this.#profileLost = null;
    if (this.#choiceLost !== null) void this.#store();
  }
}

function reasonOf(error: unknown): NotKept {
  return error instanceof CoreError && error.problem.kind === "not_kept" ? error.problem.detail : "folder";
}

export const preferences = new Preferences();
