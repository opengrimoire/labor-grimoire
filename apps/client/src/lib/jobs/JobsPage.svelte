<script lang="ts">
  import { tick, untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import StepButtons from "$lib/app/StepButtons.svelte";
  import { STATES, type JobRow } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Table, { type Order } from "$lib/ui/Table.svelte";
  import { showDay } from "./days";
  import JobPage from "./JobPage.svelte";
  import LifeMenu from "./LifeMenu.svelte";
  import PasteJob from "./PasteJob.svelte";
  import SelectionBar from "./SelectionBar.svelte";
  import { jobs } from "./store.svelte";

  const t = $derived(words.t.jobs);
  const nameOf = (row: JobRow): string => row.about.title || row.opening;
  let order = $state<Order>();
  let page = $state<HTMLElement>();
  const selected = new SvelteSet<string>();
  const chosen = $derived(jobs.rows?.filter(({ id }) => selected.has(id)) ?? []);

  // An answer in one job can change the state of others, so the list is read each time that it shows.
  $effect(() => {
    if (jobs.opened !== undefined) return;
    untrack(() => void jobs.load());
  });

  /** The job that was open last. The keyboard goes back to its row. */
  let last: string | undefined;

  $effect(() => {
    if (jobs.opened !== undefined) last = jobs.opened;
    if (jobs.opened !== undefined || last === undefined || !page) return;
    const row = page.querySelector<HTMLElement>(`[data-row="${CSS.escape(last)}"]`);
    last = undefined;
    if (document.activeElement === document.body) (row ?? page.querySelector("textarea"))?.focus();
  });

  /** Deletes a job, and leaves the keyboard on the row that takes its place. */
  async function remove(id: string): Promise<void> {
    const row = page?.querySelector(`[data-row="${CSS.escape(id)}"]`);
    const neighbor = row?.nextElementSibling ?? row?.previousElementSibling;
    if (await jobs.remove(id)) selected.delete(id);
    await tick();
    if (row?.isConnected) return;
    const next = neighbor instanceof HTMLElement ? neighbor : page?.querySelector("textarea");
    next?.focus();
  }

  /** Selects nothing. The bar goes away, so the keyboard goes back to the row where it was. */
  async function selectNothing(): Promise<void> {
    selected.clear();
    await tick();
    if (document.activeElement !== document.body) return;
    page?.querySelector<HTMLElement>('[data-row][tabindex="0"]')?.focus();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (jobs.opened === undefined && selected.size > 0) void selectNothing();
  }
</script>

<svelte:window {onkeydown} />

{#if jobs.isUnread}
  <div class="grid justify-items-start gap-3 p-8">
    <h1 class="sr-only">{words.t.navigation.jobs}</h1>
    <p class="flex gap-2" role="alert">
      <span class="mt-0.5 text-caution"><Icon name="caution" /></span>{t.unread}
    </p>
    <Button onclick={() => void jobs.load()}>{words.t.steps.again}</Button>
  </div>
{:else if jobs.opened !== undefined}
  <!-- Requirements of two jobs can have the same name, so nothing of one page may stay for the next job. -->
  {#key jobs.job?.id}
    {#if jobs.job}<JobPage job={jobs.job} />{/if}
  {/key}
{:else if jobs.rows}
  <div bind:this={page} class="grid flex-1 content-start gap-6 p-8">
    <div class="flex items-center gap-1">
      <h1 class="mr-3 text-title font-semibold">{words.t.navigation.jobs}</h1>
      <StepButtons />
    </div>
    <PasteJob />
    {#if jobs.rows.length > 0}
      <Table
        label={words.t.navigation.jobs}
        columns={[
          {
            id: "title",
            label: t.columns.title,
            wide: true,
            compare: (a: JobRow, b: JobRow) => nameOf(a).localeCompare(nameOf(b), words.language),
          },
          {
            id: "company",
            label: t.columns.company,
            shownFrom: "narrow",
            compare: (a: JobRow, b: JobRow) => a.about.company.localeCompare(b.about.company, words.language),
          },
          {
            id: "place",
            label: t.columns.place,
            shownFrom: "medium",
            compare: (a: JobRow, b: JobRow) => a.about.place.localeCompare(b.about.place, words.language),
          },
          {
            id: "state",
            label: t.columns.state,
            compare: (a: JobRow, b: JobRow) => STATES.indexOf(a.state) - STATES.indexOf(b.state),
          },
          {
            id: "added",
            label: t.columns.added,
            shownFrom: "wide",
            compare: (a: JobRow, b: JobRow) => a.added.localeCompare(b.added),
          },
          { id: "actions", label: t.columns.actions, labelHidden: true },
        ]}
        rows={jobs.rows}
        keyOf={(row: JobRow) => row.id}
        onopen={(row: JobRow) => void jobs.open(row.id)}
        selection={{
          rows: selected,
          labelOf: (row: JobRow) => `${t.selection.select} ${nameOf(row)}`,
          all: t.selection.all,
        }}
        bind:order
      >
        {#snippet cell(row: JobRow, column: string, isReachable: boolean)}
          {#if column === "title"}
            <!-- Without a title, the first words of the text tell which job it is. -->
            <span class={["line-clamp-2 break-words", !row.about.title && "text-text-2 italic"]}>
              {nameOf(row)}
            </span>
            <!-- The column of the company needs more space than this. -->
            <span class="block text-note break-words text-text-2 @md:hidden">{row.about.company}</span>
            {#if row.failed}
              <span class="flex gap-1.5 text-note text-text-2">
                <span class="text-caution"><Icon name="caution" /></span>{t.form.failures[row.failed]}
              </span>
            {/if}
          {:else if column === "state"}
            <!-- The shape stands under the label of the column. -->
            <div class="-ml-3"><LifeMenu {row} tabindex={isReachable ? 0 : -1} /></div>
          {:else if column === "company"}
            <span class="line-clamp-2 min-w-24 break-words @3xl:min-w-36 @5xl:min-w-52">
              {row.about.company}
            </span>
          {:else if column === "place"}
            <span class="line-clamp-2 min-w-24 break-words @3xl:min-w-36 @5xl:min-w-52">
              {row.about.place}
            </span>
          {:else if column === "added"}
            <span class="text-note whitespace-nowrap text-text-3">{showDay(row.added, words.language)}</span>
          {:else}
            <Menu
              label={t.options}
              icon="more"
              tabindex={isReachable ? 0 : -1}
              items={[{ label: t.remove, onselect: () => void remove(row.id) }]}
            />
          {/if}
        {/snippet}
      </Table>
    {/if}
  </div>
  {#if chosen.length > 0}<SelectionBar rows={chosen} onend={() => void selectNothing()} />{/if}
{/if}
