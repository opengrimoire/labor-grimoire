<script lang="ts">
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { GROUPS, groupsOf, type Group, type Row } from "./groups";
  import type { FilledForm } from "./messages";
  import type { Texts } from "./texts/en";

  interface Props {
    t: Texts;
    form: FilledForm;
    /** The positions of the proposals on their way to the page. */
    running: readonly unknown[];
    ongo: (position: number) => void;
    onuse: (position: number) => void;
    onkeep: (position: number) => void;
  }

  const { t, form, running, ongo, onuse, onkeep }: Props = $props();
  const id = $props.id();
  const groups = $derived(groupsOf(form));

  /** The most letters of a name in the line with all of them. */
  const LONGEST_NAME = 60;
  const wholeNameOf = ({ label, position }: Row): string => (label === "" ? t.unnamed(position + 1) : label);
  const nameOf = (row: Row): string => {
    const label = wholeNameOf(row);
    return label.length > LONGEST_NAME ? `${label.slice(0, LONGEST_NAME).trimEnd()}…` : label;
  };

  /** The filled fields need nothing, so the person opens them to check them. */
  let showsFilled = $state(false);
</script>

{#snippet line(group: Group, row: Row)}
  <li class="-mx-1.5 flex items-start gap-2">
    <button
      type="button"
      class="min-h-row min-w-0 grow rounded-control px-1.5 py-1.5 text-left hover:bg-hover"
      onclick={() => {
        ongo(row.position);
      }}
    >
      <span class="line-clamp-2 break-words">{wholeNameOf(row)}</span>
      {#if row.text !== ""}
        <span class="line-clamp-2 break-words text-note text-text-2">{row.text}</span>
      {/if}
      {#if row.reason}
        <span class="block text-note text-text-2">{t.reasons[row.reason]}</span>
      {/if}
    </button>
    {#if group === "confirm"}
      <span class="shrink-0 py-0.5">
        <Button
          aria-label={t.useFor(wholeNameOf(row))}
          pending={running.includes(row.position)}
          onclick={() => {
            onuse(row.position);
          }}
        >
          {t.use}
        </Button>
      </span>
    {:else if row.reason === "reusable"}
      <span class="shrink-0 py-0.5">
        <Button
          aria-label={t.keepFor(wholeNameOf(row))}
          pending={running.includes(row.position)}
          onclick={() => {
            onkeep(row.position);
          }}
        >
          {t.keep}
        </Button>
      </span>
    {/if}
  </li>
{/snippet}

{#each GROUPS as group (group)}
  {#if groups[group].length > 0}
    <section class="mt-3" aria-labelledby="{id}-{group}">
      <h2 id="{id}-{group}" class="text-control font-medium text-text-2">
        {#if group === "filled"}
          <button
            type="button"
            class="flex min-h-6 w-full items-center gap-1 rounded-control text-left hover:bg-hover"
            aria-expanded={showsFilled}
            onclick={() => (showsFilled = !showsFilled)}
          >
            <Icon name={showsFilled ? "down" : "right"} />
            {t.groups[group](groups[group].length)}
          </button>
        {:else}
          {t.groups[group](groups[group].length)}
        {/if}
      </h2>
      {#if group !== "filled" || showsFilled}
        <ul class="mt-1">
          {#each groups[group] as row (row.position)}{@render line(group, row)}{/each}
        </ul>
      {:else}
        <p class="mt-1 text-note break-words text-text-2">{groups[group].map(nameOf).join(" · ")}</p>
      {/if}
    </section>
  {/if}
{/each}
