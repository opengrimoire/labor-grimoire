<script lang="ts">
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { MOST_CHOICES, type Choice } from "./messages";
  import type { Texts } from "./texts/en";

  interface Props {
    t: Texts;
    jobs: readonly Choice[];
    chosen: Choice | undefined;
    onchoose: (job: Choice) => void;
  }

  const { t, jobs, chosen, onchoose }: Props = $props();
  const id = $props.id();

  /** The person wants another application than the one of this page. */
  let isOpen = $state(false);
</script>

{#snippet name(job: Choice)}
  <span class="min-w-0">
    <span class="block font-semibold break-words">{job.title}</span>
    {#if job.company !== ""}<span class="block break-words text-text-2">{job.company}</span>{/if}
  </span>
{/snippet}

{#if chosen && !isOpen}
  <div class="flex items-start justify-between gap-2">
    {@render name(chosen)}
    {#if jobs.length > 1}
      <span class="shrink-0"><Button kind="quiet" onclick={() => (isOpen = true)}>{t.another}</Button></span>
    {/if}
  </div>
{:else}
  <fieldset class="min-w-0">
    <legend class="text-control text-text-2">{t.application}</legend>
    <!-- A list that floats would end at the edge of the popup. -->
    <div class="mt-1 max-h-56 overflow-y-auto rounded-control border border-rule p-1">
      {#each jobs as job (job.id)}
        <label
          class="relative flex min-h-row cursor-pointer items-start gap-2 rounded-small px-1.5 py-1.5 hover:bg-hover has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-rule-strong"
        >
          <input
            type="radio"
            name="{id}-job"
            class="absolute inset-0 m-0 cursor-pointer opacity-0"
            checked={job.id === chosen?.id}
            onchange={() => {
              isOpen = true;
              onchoose(job);
            }}
          />
          <span class="mt-0.5 w-4 shrink-0">
            {#if job.id === chosen?.id}<Icon name="check" />{/if}
          </span>
          {@render name(job)}
        </label>
      {/each}
    </div>
    {#if jobs.length >= MOST_CHOICES}
      <p class="mt-1 text-note text-text-2">{t.mostChoices(MOST_CHOICES)}</p>
    {/if}
  </fieldset>
{/if}
