<script lang="ts">
  import { CoreError } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { jobs } from "./store.svelte";

  const t = $derived(words.t.jobs);
  let isSaving = $state(false);
  /** The name of the last file. */
  let saved = $state<string>();
  let problem = $state<"unsaved" | "unread">();
  const trouble = $derived(problem && { unsaved: t.files.unsaved, unread: t.unread }[problem]);

  /** Saves all jobs, also those that the list hides now. To close the dialog is not a failure. */
  async function save(): Promise<void> {
    if (isSaving) return;
    isSaving = true;
    saved = problem = undefined;
    try {
      saved = (await jobs.saveTable(words.language, t.saveTable)) ?? undefined;
    } catch (error) {
      console.error(error);
      problem = error instanceof CoreError && error.problem.kind === "save" ? "unsaved" : "unread";
    } finally {
      isSaving = false;
    }
  }
</script>

<!-- A button that saves the list of jobs for a spreadsheet, with what happened beside it. -->
<div class="flex min-w-0 flex-1 items-center justify-end gap-2">
  <p role="status" class="wrap-anywhere text-text-2">
    {#if saved}{t.files.saved} {saved}{/if}
  </p>
  <div role="alert">
    {#if trouble}
      <div class="flex items-start gap-2">
        <span class="pt-0.5 text-caution"><Icon name="caution" /></span>
        <p class="max-w-prose">{trouble}</p>
      </div>
    {/if}
  </div>
  <Button kind="quiet" pending={isSaving} onclick={() => void save()}>{t.saveTable}</Button>
</div>
