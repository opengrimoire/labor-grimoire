import { titleOf } from "$lib/jobs/names";
import { jobs } from "$lib/jobs/store.svelte";
import { words } from "$lib/texts/index.svelte";
import type { IconName } from "$lib/ui/Icon.svelte";
import type { Page, Place } from "./tabs";

/** The icon of each page, in its tab and in the field that finds it. */
export const PAGE_ICONS: Readonly<Record<Page, IconName>> = {
  today: "today",
  jobs: "jobs",
  find: "find",
  profile: "profile",
};

/** The words of a tab. A job that is gone has the ones of its page. */
export function placeName({ page, job }: Place): string {
  const row = job === undefined ? undefined : jobs.row(job);
  return row ? titleOf(row) : words.t.navigation[page];
}

/** Each key of a shortcut, as the keyboard of the person says it. */
export function keyNames(keys: string): readonly string[] {
  const names: Readonly<Record<string, string>> = words.t.shell.keyNames;
  return keys.split("+").map((key) => names[key] ?? key);
}

/** The keys of a shortcut in one text. */
export function keysText(keys: string): string {
  return keyNames(keys).join("+");
}
