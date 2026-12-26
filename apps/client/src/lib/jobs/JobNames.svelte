<script lang="ts">
  import type { JobRow } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import { nameOf } from "./names";
  import { jobs } from "./store.svelte";

  interface Props {
    /** What the jobs have in common. */
    label: string;
    ids: readonly string[];
    /** Something about each job, after its name. */
    noteOf?: (row: JobRow) => string;
    onopen: (id: string) => void;
  }

  const { label, ids, noteOf, onopen }: Props = $props();

  /** Names that fit in one or two lines. The others are in a menu. */
  const SHOWN = 3;

  // The list can be older than the ids for a moment.
  const rows = $derived(ids.flatMap((id) => jobs.row(id) ?? []));
  const others = $derived(rows.slice(SHOWN));
</script>

<div class="flex flex-wrap items-baseline gap-x-3 text-note text-text-2">
  <span>{label}</span>
  {#each rows.slice(0, SHOWN) as row (row.id)}
    <span>
      <button
        type="button"
        lang={row.about.language}
        class="-mx-1 rounded-control px-1 text-left wrap-anywhere underline decoration-rule-strong underline-offset-2 hover:bg-hover"
        onclick={() => {
          onopen(row.id);
        }}
      >
        {nameOf(row)}
      </button>
      {#if noteOf}<span class="ml-1.5 text-text-3">{noteOf(row)}</span>{/if}
    </span>
  {/each}
  {#if others.length > 0}
    <Menu
      label="{String(others.length)} {words.t.jobs.more}"
      kind="quiet"
      items={others.map((row) => ({
        label: nameOf(row),
        onselect: () => {
          onopen(row.id);
        },
      }))}
    />
  {/if}
</div>
