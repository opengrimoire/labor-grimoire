import type { Backend, Send } from "./backend";
import { readError } from "./errors";
import { profileView, received } from "./profile";
import { nothing, type Schema } from "./schema";
import { preferences } from "./types";

/** The commands that every core has, wherever it runs. Each answer is checked before the interface uses it. */
export function commands(send: Send): Omit<Backend, "showWindow" | "closing" | "stayOpen" | "closeWindow"> {
  async function ask<T>(
    command: string,
    schema: Schema<T>,
    input: Readonly<Record<string, unknown>> = {},
  ): Promise<T> {
    let answer: unknown;
    try {
      answer = await send(command, input);
    } catch (thrown) {
      throw readError(thrown);
    }
    return schema(answer, command);
  }
  return {
    preferences: () => ask("preferences", preferences),
    saveSetting: (setting) => ask("save_setting", nothing, { setting }),
    profile: () => ask("profile", profileView),
    change: (changes, writing) => ask("change", profileView, { changes, writing: writing ?? null }),
    undo: () => ask("undo", profileView),
    redo: () => ask("redo", profileView),
    receive: (name, data) => ask("receive", received, { name, data }),
  };
}
