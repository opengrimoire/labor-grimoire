<script lang="ts">
  import { tick } from "svelte";
  import { words } from "$lib/texts/index.svelte";
  import { addMonths, dayText, firstDayOf, isSameMonth, moveDay, today, weeksOf } from "./calendar";
  import Icon from "./Icon.svelte";
  import IconButton from "./IconButton.svelte";
  import Popover from "./Popover.svelte";

  interface Props {
    label: string;
    /** A day such as "2027-01-15", or nothing. */
    value: string | null;
    onselect: (day: string) => void;
    labelHidden?: boolean;
    /** Days before this one cannot be chosen. */
    from?: string;
    /** Days after this one cannot be chosen. */
    until?: string;
  }

  const { label, value, onselect, labelHidden = false, from, until }: Props = $props();
  const id = $props.id();
  const t = $derived(words.t.calendar);
  const firstDay = $derived(firstDayOf(words.locale));

  let field = $state<HTMLButtonElement>();
  let table = $state<HTMLElement>();
  let open = $state(false);
  /** The day that the keys move, which also says the month. */
  let active = $state(today());
  const weeks = $derived(weeksOf(active, firstDay));
  const shown = $derived(
    value === null ? "" : dayText(value, words.locale, { day: "numeric", month: "long", year: "numeric" }),
  );

  /** The nearest day that can be chosen. */
  function nearest(day: string): string {
    if (from !== undefined && day < from) return from;
    return until !== undefined && day > until ? until : day;
  }
  const isPossible = (day: string): boolean => nearest(day) === day;

  async function focus(): Promise<void> {
    await tick();
    table?.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
  }

  async function show(): Promise<void> {
    active = nearest(value ?? today());
    open = true;
    await focus();
  }

  function choose(day: string): void {
    if (!isPossible(day)) return;
    open = false;
    if (day !== value) onselect(day);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const next = moveDay(event, active, firstDay);
    if (next === undefined) return;
    event.preventDefault();
    active = nearest(next);
    void focus();
  }
</script>

<div class="grid content-start gap-1">
  <span id="{id}-label" class={labelHidden ? "sr-only" : "text-control text-text-2"}>{label}</span>
  <button
    bind:this={field}
    type="button"
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-labelledby="{id}-label {id}-value"
    class="flex min-h-control items-center justify-between gap-2 rounded-control border border-rule px-2.5 text-left text-control font-medium transition-colors hover:bg-hover"
    onclick={() => {
      if (open) open = false;
      else void show();
    }}
  >
    <span id="{id}-value" class={["truncate", value === null && "text-text-2"]}>
      {value === null ? t.choose : shown}
    </span>
    <span class="text-text-2"><Icon name="down" /></span>
  </button>
</div>

{#if open && field}
  <Popover anchor={field} {label} onclose={() => (open = false)}>
    <div class="grid gap-1 p-2">
      <div class="flex items-center justify-between gap-2">
        <IconButton label={t.before} icon="left" onclick={() => (active = addMonths(active, -1))} />
        <p aria-live="polite" class="font-semibold">
          {dayText(active, words.locale, { month: "long", year: "numeric" })}
        </p>
        <IconButton label={t.after} icon="right" onclick={() => (active = addMonths(active, 1))} />
      </div>
      <!-- The days handle the keys. -->
      <table bind:this={table} role="grid" aria-label={label} {onkeydown}>
        <thead>
          <tr>
            {#each weeks[0] ?? [] as day (day)}
              <th class="text-note font-normal text-text-2">
                <span class="sr-only">{dayText(day, words.locale, { weekday: "long" })}</span>
                <span aria-hidden="true">{dayText(day, words.locale, { weekday: "narrow" })}</span>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each weeks as week (week[0])}
            <tr>
              {#each week as day (day)}
                <td class="p-0" aria-selected={day === value}>
                  <button
                    type="button"
                    tabindex={day === active ? 0 : -1}
                    aria-disabled={!isPossible(day)}
                    aria-current={day === today() ? "date" : undefined}
                    aria-label={dayText(day, words.locale, { dateStyle: "full" })}
                    class={[
                      "size-control rounded-control",
                      day === value ? "bg-primary font-semibold text-on-primary" : "hover:bg-hover",
                      day !== value && (!isPossible(day) || !isSameMonth(day, active)) && "text-text-2",
                      day === today() && "underline underline-offset-4",
                      !isPossible(day) && "cursor-default line-through",
                    ]}
                    onclick={() => {
                      choose(day);
                    }}
                  >
                    {Number(day.slice(-2))}
                  </button>
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </Popover>
{/if}
