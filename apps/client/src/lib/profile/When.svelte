<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Select from "$lib/ui/Select.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import { dateOf, months, partsOf, type Parts } from "./dates";

  interface Props {
    /** Name of the date for a screen reader. */
    label: string;
    date: string | null;
    /** Runs with each complete date, and with `null` when both parts are empty. */
    write: (date: string | null) => void;
  }

  const { label, date, write }: Props = $props();
  const t = $derived(words.t.profile.dates);

  // The parts belong to the person while the editor is open: half a year is not a date yet.
  // svelte-ignore state_referenced_locally
  let parts = $state.raw<Parts>(partsOf(date));
  let hasLeft = $state(false);
  const isBad = $derived(dateOf(parts) === undefined);

  function change(to: Parts): void {
    parts = to;
    const next = dateOf(to, date);
    if (next !== undefined && next !== date) write(next);
  }
</script>

<div role="group" aria-label={label} class="grid grid-cols-[9rem_5rem] items-start gap-2">
  <Select
    label={t.month}
    options={[
      { value: "", label: t.noMonth },
      ...months(words.locale).map((name, index) => ({ value: String(index + 1), label: name })),
    ]}
    value={parts.month}
    onselect={(month: string) => {
      change({ ...parts, month });
    }}
  />
  <TextField
    label={t.year}
    inputmode="numeric"
    maxlength={4}
    onblur={() => (hasLeft = true)}
    bind:value={
      () => parts.year,
      (year) => {
        change({ ...parts, year });
      }
    }
  />
  {#if hasLeft && isBad}<p class="col-span-2 text-note" role="alert">{t.badYear}</p>{/if}
</div>
