import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Backend } from "./backend";
import { commands } from "./commands";
import { readError } from "./errors";

/** Asks something of the window, which gives no answer. */
async function tell(command: string): Promise<void> {
  try {
    await invoke(command);
  } catch (thrown) {
    throw readError(thrown);
  }
}

/** The core inside the desktop app. */
export const tauriBackend: Backend = {
  ...commands((command, input) => invoke<unknown>(command, { ...input })),
  window: {
    minimize: () => getCurrentWindow().minimize(),
    toggleMaximized: () => getCurrentWindow().toggleMaximize(),
    isMaximized: () => getCurrentWindow().isMaximized(),
    move: () => getCurrentWindow().startDragging(),
    resize: (edge) => getCurrentWindow().startResizeDragging(edge),
    close: () => getCurrentWindow().close(),
  },
  showWindow: () => tell("show_window"),
  closing: () => tell("closing"),
  stayOpen: () => tell("stay_open"),
  closeWindow: () => tell("close_window"),
};
