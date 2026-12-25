import type { Preferences, Setting } from "./types";

/** What the interface can ask of the core. The desktop app and the invented data both offer it. */
export interface Backend {
  /** Reads the choices of the user. */
  preferences(): Promise<Preferences>;
  /** Stores one choice of the user. */
  saveSetting(setting: Setting): Promise<void>;
  /** Shows the window, which starts hidden. */
  showWindow(): Promise<void>;
}
