import type { Change, ProfileView } from "./profile";
import type { Preferences, Setting } from "./types";

/** What the interface can ask of the core. The desktop app and the page in a browser both offer it. */
export interface Backend {
  /** Reads the choices of the user. */
  preferences(): Promise<Preferences>;
  /** Stores one choice of the user. */
  saveSetting(setting: Setting): Promise<void>;
  /** Reads the profile. */
  profile(): Promise<ProfileView>;
  /**
   * Changes the profile. All changes happen or none, and they are one step of undo.
   *
   * @param writing - Name of the field where the person writes. Changes with the same name, one after the other, are
   * one step together.
   */
  change(changes: readonly Change[], writing?: string): Promise<ProfileView>;
  /** Goes back one step. */
  undo(): Promise<ProfileView>;
  /** Repeats the last step that was undone. */
  redo(): Promise<ProfileView>;
  /** Shows the window, which starts hidden. */
  showWindow(): Promise<void>;
}

/** Sends a command to a core, and gives its answer or throws its error. */
export type Send = (command: string, input: Readonly<Record<string, unknown>>) => Promise<unknown>;
