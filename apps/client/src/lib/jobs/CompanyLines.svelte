<script lang="ts">
  import type { JobRow, JobView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import { showDay } from "./days";
  import JobNames from "./JobNames.svelte";
  import { stateText } from "./life";
  import { jobs } from "./store.svelte";

  const { others }: { others: JobView["others"] } = $props();
  const t = $derived(words.t.jobs);

  const stateOf = (row: JobRow): string => stateText(t.life, row);
  const sentOn = (row: JobRow): string => (row.sent === null ? "" : showDay(row.sent, words.locale));

  function open(id: string): void {
    void jobs.open(id);
  }
</script>

<!-- What the person did at this company before. It can change a decision, and it blocks nothing. -->
{#if others.alike.length > 0 || others.applied.length > 0 || others.at_once !== null}
  <section aria-label={t.company.title} class="pt-4">
    <h2 class="font-semibold">{t.company.title}</h2>
    {#if others.alike.length > 0}
      <JobNames label={t.company.alike} ids={others.alike} noteOf={stateOf} onopen={open} />
    {/if}
    {#if others.applied.length > 0}
      <JobNames label={t.company.applied} ids={others.applied} noteOf={sentOn} onopen={open} />
    {/if}
    {#if others.at_once !== null}
      <p class="text-note text-text-2">{t.company.atOnce} {others.at_once}</p>
    {/if}
  </section>
{/if}
