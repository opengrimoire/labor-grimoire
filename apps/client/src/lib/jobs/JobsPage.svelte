<script lang="ts">
  import { tick, untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { STATES, type JobRow } from "$lib/backend";
  import Page from "$lib/shell/Page.svelte";
  import { shell } from "$lib/shell/shell.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Dot from "$lib/ui/Dot.svelte";
  import Notice from "$lib/ui/Notice.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Table, { type Order } from "$lib/ui/Table.svelte";
  import SearchField from "$lib/ui/SearchField.svelte";
  import { showDay } from "./days";
  import { find, findable } from "./find";
  import { LIFE_SHAPES, stateText } from "./life";
  import LifeMenu from "./LifeMenu.svelte";
  import { titleOf } from "./names";
  import OpenedJob from "./OpenedJob.svelte";
  import PasteJob from "./PasteJob.svelte";
  import SaveTable from "./SaveTable.svelte";
  import SelectionBar from "./SelectionBar.svelte";
  import { jobs } from "./store.svelte";

  const t = $derived(words.t.jobs);
  const letters = $derived(new Intl.Collator(words.language));
  let order = $state<Order>();
  let page = $state<HTMLElement>();
  let table = $state<{ focusRow: (key: string) => Promise<boolean>; restart: () => void }>();
  /** Words that the shown jobs have. */
  let typed = $state("");
  const all = $derived(findable(jobs.rows ?? [], (row) => stateText(t.life, row)));
  const found = $derived(find(all, typed));
  const selected = new SvelteSet<string>();
  /** Selected jobs that the table shows, so a button never changes a job that is out of sight. */
  const chosen = $derived(found.filter(({ id }) => selected.has(id)));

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
    const id = last;
    last = undefined;
    void focusRow(id);
  });

  /** Puts the keyboard on the row of a job, when it is nowhere. */
  async function focusRow(id: string): Promise<void> {
    await tick();
    if (document.activeElement !== document.body) return;
    if (await table?.focusRow(id)) return;
    page?.querySelector("textarea")?.focus();
  }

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
    if (jobs.opened === undefined && chosen.length > 0) void selectNothing();
  }
</script>

<svelte:window {onkeydown} />

{#snippet tools()}
  {#if jobs.rows && jobs.rows.length > 0}
    <SaveTable />
    <div class="w-64 max-w-full" oninput={() => table?.restart()}>
      <SearchField label={t.find} clearLabel={words.t.shell.shortcuts.clear} bind:value={typed} />
    </div>
  {/if}
{/snippet}

{#snippet foot()}
  {#if chosen.length > 0}<SelectionBar rows={chosen} onend={() => void selectNothing()} />{/if}
{/snippet}

{#if jobs.isUnread || jobs.opened !== undefined}
  <OpenedJob back={t.all} />
{:else if jobs.rows}
  <Page title={words.t.navigation.jobs} wide {tools} {foot}>
    <div bind:this={page}>
      <div class="grid gap-3 px-5 pt-1 pb-4">
        <PasteJob />
        <p role="status" class="text-text-2 empty:hidden">
          {#if jobs.rows.length > 0 && found.length === 0}{t.notFound}{/if}
        </p>
      </div>
      {#if found.length > 0}
        <Table
          bind:this={table}
          label={words.t.navigation.jobs}
          columns={[
            {
              id: "title",
              label: t.columns.title,
              wide: true,
              compare: (a: JobRow, b: JobRow) => letters.compare(titleOf(a), titleOf(b)),
            },
            {
              id: "company",
              label: t.columns.company,
              shownFrom: "narrow",
              compare: (a: JobRow, b: JobRow) => letters.compare(a.about.company, b.about.company),
            },
            {
              id: "place",
              label: t.columns.place,
              shownFrom: "medium",
              compare: (a: JobRow, b: JobRow) => letters.compare(a.about.place, b.about.place),
            },
            {
              id: "state",
              label: t.columns.state,
              shownFrom: "small",
              compare: (a: JobRow, b: JobRow) => STATES.indexOf(a.state) - STATES.indexOf(b.state),
            },
            {
              id: "next",
              label: t.columns.next,
              shownFrom: "medium",
              // A job without a day is after all the others.
              compare: (a: JobRow, b: JobRow) => (a.next ?? "~").localeCompare(b.next ?? "~"),
            },
            {
              id: "added",
              label: t.columns.added,
              shownFrom: "wide",
              compare: (a: JobRow, b: JobRow) => a.added.localeCompare(b.added),
            },
            { id: "actions", label: t.columns.actions, labelHidden: true },
          ]}
          rows={found}
          keyOf={(row: JobRow) => row.id}
          onopen={(row: JobRow) => void jobs.open(row.id)}
          onaside={(row: JobRow) => {
            shell.addBehind(row.id);
          }}
          selection={{
            rows: selected,
            labelOf: (row: JobRow) => `${t.selection.select} ${titleOf(row)}`,
            all: t.selection.all,
          }}
          bind:order
        >
          {#snippet cell(row: JobRow, column: string, isReachable: boolean)}
            {#if column === "title"}
              <!-- Without a title, the first words of the text tell which job it is. -->
              <span class={["line-clamp-2 break-words", !row.about.title && "text-text-2 italic"]}>
                {titleOf(row)}
              </span>
              <!-- The column of the company needs more space than this. -->
              <span class="block text-note break-words text-text-2 @md:hidden">{row.about.company}</span>
              <!-- With large text in a small window, the state has no column. Its menu is on the page of the job. -->
              <span class="flex items-center gap-1.5 text-note text-text-2 @xs:hidden">
                <Dot shape={LIFE_SHAPES[row.state]} />{stateText(t.life, row)}
              </span>
              {#if row.failed}
                <Notice small>{t.form.failures[row.failed]}</Notice>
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
            {:else if column === "next"}
              <span class="text-note whitespace-nowrap text-text-2">
                {#if row.next}{showDay(row.next, words.locale)}{/if}
              </span>
            {:else if column === "added"}
              <span class="text-note whitespace-nowrap text-text-2">{showDay(row.added, words.locale)}</span>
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
  </Page>
{/if}
