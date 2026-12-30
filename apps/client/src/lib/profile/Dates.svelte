<script lang="ts">
  import type { Entry } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Select from "$lib/ui/Select.svelte";
  import DateButton from "./DateButton.svelte";
  import { showDate, showPeriod } from "./dates";
  import type { Sheet } from "./sheet.svelte";
  import When from "./When.svelte";

  const { sheet, entry }: { sheet: Sheet; entry: Entry } = $props();
  const t = $derived(words.t.profile.dates);

  /** How something ends. Nobody has to know it. */
  const ENDS = ["unknown", "current", "on"] as const;
  type Ends = (typeof ENDS)[number];

  const stored = $derived<Ends>(entry.end === null ? "unknown" : entry.end === "current" ? "current" : "on");
  /** The person says that it ended, and has not written when. */
  let hasEnded = $state(false);
  const ends = $derived(stored === "unknown" && hasEnded ? "on" : stored);

  /** One date says enough about a study, a course or a project. */
  const shown = $derived(
    entry.start === null &&
      stored === "on" &&
      entry.end !== null &&
      !["job", "volunteer"].includes(entry.kind)
      ? showDate(entry.end, words.locale)
      : showPeriod(entry.start, entry.end, words.locale, t.present),
  );

  function choose(next: Ends): void {
    hasEnded = next === "on";
    if (next !== "on") void sheet.writeDates(entry.id, { end: next === "current" ? "current" : null });
  }
</script>

<DateButton
  label={t.label}
  {shown}
  empty={t.add}
  open={sheet.dated === entry.id}
  onopen={(open) => {
    sheet.dated = open ? entry.id : undefined;
    hasEnded = false;
  }}
>
  <div class="grid gap-1">
    <p class="font-semibold" aria-hidden="true">{t.start}</p>
    <When label={t.start} date={entry.start} write={(start) => void sheet.writeDates(entry.id, { start })} />
  </div>
  <div class="grid gap-2">
    <Select
      label={t.end}
      options={ENDS.map((value) => ({ value, label: t.ends[value] }))}
      value={ends}
      onselect={choose}
    />
    {#if ends === "on"}
      <When
        label={t.end}
        date={entry.end === "current" ? null : entry.end}
        write={(end) => {
          hasEnded = true;
          void sheet.writeDates(entry.id, { end });
        }}
      />
    {/if}
  </div>
</DateButton>
