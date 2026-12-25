import type { Backend } from "./backend";
import { NOT_KEPT, type Preferences } from "./types";

/**
 * The core with invented data, for tests and screenshots in a browser. A release never has it.
 *
 * `?not_kept=full` in the address starts it as an app that cannot use its data.
 */
export function sampleBackend(): Backend {
  const asked = new URLSearchParams(location.search).get("not_kept");
  let preferences: Preferences = {
    theme: "system",
    language: null,
    not_kept: NOT_KEPT.find((reason) => reason === asked) ?? null,
  };
  return {
    preferences: () => Promise.resolve(preferences),
    saveSetting: ({ name, value }) => {
      preferences = { ...preferences, [name]: value };
      return Promise.resolve();
    },
    showWindow: () => Promise.resolve(),
  };
}
