import { invoke } from "@tauri-apps/api/core";
import type { Backend } from "./backend";
import { commands } from "./commands";
import { readError } from "./errors";

/** The core inside the desktop app. */
export const tauriBackend: Backend = {
  ...commands((command, input) => invoke<unknown>(command, { ...input })),
  showWindow: async () => {
    try {
      await invoke("show_window");
    } catch (thrown) {
      throw readError(thrown);
    }
  },
};
