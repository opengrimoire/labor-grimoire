<script lang="ts">
  import type { Answer } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import { today } from "$lib/ui/calendar";
  import DayField from "$lib/ui/DayField.svelte";
  import Select from "$lib/ui/Select.svelte";
  import { NOTICES } from "./editor";

  interface Props {
    label: string;
    value: Answer | null;
    onanswer: (answer: Answer | null) => void;
  }

  const { label, value, onanswer }: Props = $props();
  const t = $derived(words.t.answers);
  const DAY = "day";

  /** The person chose to give a day, and did not choose it yet. */
  let wantsDay = $state(false);
  const day = $derived(value?.is === "day" ? value.day : null);
  const days = $derived(value?.is === "notice" ? value.days : undefined);
  const notices = $derived(
    days === undefined || NOTICES.some((one) => one === days) ? NOTICES : [...NOTICES, days],
  );
  const chosen = $derived(wantsDay || day !== null ? DAY : days === undefined ? "" : String(days));

  /** How long a notice is, in the words of the person. */
  function nameOf(notice: number): string {
    if (notice === 0) return t.start.now;
    if (notice === 7) return t.start.week;
    if (notice === 14) return t.start.weeks;
    if (notice === 30) return t.start.month;
    return new Intl.NumberFormat(words.locale, { style: "unit", unit: "day", unitDisplay: "long" }).format(
      notice,
    );
  }
</script>

<div class="flex flex-wrap items-end gap-2">
  <Select
    {label}
    options={[
      { value: "", label: t.none },
      ...notices.map((notice) => ({ value: String(notice), label: nameOf(notice) })),
      { value: DAY, label: t.start.day },
    ]}
    value={chosen}
    onselect={(next: string) => {
      wantsDay = next === DAY;
      if (wantsDay) return;
      onanswer(next === "" ? null : { is: "notice", days: Number(next) });
    }}
  />
  {#if chosen === DAY}
    <DayField
      label={t.start.day}
      labelHidden
      value={day}
      from={today()}
      onselect={(next: string) => {
        wantsDay = false;
        onanswer({ is: "day", day: next });
      }}
    />
  {/if}
</div>
