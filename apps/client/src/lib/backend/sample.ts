import type { Backend } from "./backend";
import type { Preferences } from "./types";

/** The core with invented data, for tests and screenshots in a browser. A release never has it. */
export function sampleBackend(): Backend {
  let preferences: Preferences = { theme: "system", language: null, kept: true };
  return {
    preferences: () => Promise.resolve(preferences),
    saveSetting: ({ name, value }) => {
      preferences = { ...preferences, [name]: value };
      return Promise.resolve();
    },
    showWindow: () => Promise.resolve(),
  };
}
