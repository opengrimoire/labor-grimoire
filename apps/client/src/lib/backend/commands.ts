import type { Backend, Send } from "./backend";
import { cvText, cvView, savedCv } from "./cv";
import { readError } from "./errors";
import { addedJob, jobsView, jobView, moved, progress, rows } from "./job";
import { profileView, received } from "./profile";
import { nothing, nullable, type Schema } from "./schema";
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
    undo: () => ask("undo", moved),
    redo: () => ask("redo", moved),
    receive: (name, data) => ask("receive", received, { name, data }),
    jobs: () => ask("jobs", jobsView),
    job: (id) => ask("job", jobView, { id }),
    addJob: (text) => ask("add_job", addedJob, { text }),
    changeJob: (id, changes, writing) =>
      ask("change_job", jobView, { id, changes, writing: writing ?? null }),
    answer: (id, answer) => ask("answer", moved, { id, answer }),
    cv: (id) => ask("cv", cvView, { id }),
    cvText: (id, kind) => ask("cv_text", cvText, { id, kind }),
    saveCv: (id, kind, title) => ask("save_cv", nullable(savedCv), { id, kind, title }),
    happen: (ids, happened) => ask("happen", rows, { ids, happened }),
    progress: (since) => ask("progress", progress, { since }),
    removeJob: (id) => ask("remove_job", jobsView, { id }),
  };
}
