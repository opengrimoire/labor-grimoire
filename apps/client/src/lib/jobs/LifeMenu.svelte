<script lang="ts">
  import type { JobRow } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import { LIFE_SHAPES, remindersOf, stateText, stepsOf } from "./life";
  import { jobs } from "./store.svelte";

  interface Props {
    row: JobRow;
    /** In a table, only the menu of one row is reachable. */
    tabindex?: 0 | -1;
  }

  const { row, tabindex = 0 }: Props = $props();
  const t = $derived(words.t.jobs.life);
</script>

<Menu
  label={stateText(t, row)}
  kind="quiet"
  shape={LIFE_SHAPES[row.state]}
  {tabindex}
  items={[
    ...remindersOf(t, row).map(({ label, remind }) => ({
      label,
      onselect: () => void jobs.remind(row.id, remind),
    })),
    ...stepsOf(t, row).map(({ label, happened }) => ({
      label,
      onselect: () => void jobs.happen([row.id], happened),
    })),
  ]}
/>
