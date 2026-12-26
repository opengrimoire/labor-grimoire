<script lang="ts">
  import { tick } from "svelte";
  import type { CompanyRow } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import { opener } from "./saving.svelte";
  import { companies } from "./shared.svelte";

  const t = $derived(words.t.find);
  const numbers = $derived(new Intl.NumberFormat(words.locale));
  const days = $derived(new Intl.DateTimeFormat(words.locale, { dateStyle: "medium" }));
  const rows = $derived(companies.view?.companies ?? []);
  let typed = $state("");
  let place = $state<HTMLElement>();

  function countText({ jobs, new: fresh }: CompanyRow): string {
    if (jobs === 0) return t.empty;
    const all = t.jobs(numbers.format(jobs), jobs === 1);
    return fresh === 0 ? all : `${all}, ${t.fresh(numbers.format(fresh))}`;
  }

  /** What the app knows of the jobs of a company. A list that was never read has no count. */
  function stateText(row: CompanyRow): string {
    if (companies.reading.includes(row.board)) return t.reading;
    if (row.checked !== null) return countText(row);
    return row.trouble === null ? t.unread : "";
  }

  /** A site that did not answer leaves the jobs of an older list, so its day is there too. */
  function troubleText({ trouble, checked }: CompanyRow): string {
    if (trouble === null) return "";
    const why = t.troubles[trouble];
    return checked === null ? why : `${why} ${t.since(days.format(new Date(checked)))}`;
  }

  /** Follows a company. The field is free for the next one. */
  async function follow(board: string): Promise<void> {
    const before = typed;
    const isFollowed = await companies.follow(board);
    // The person may already write the next one.
    if (!isFollowed || typed !== before) return;
    typed = "";
    await companies.search("");
    place?.querySelector("input")?.focus();
  }

  async function unfollow(board: string): Promise<void> {
    await companies.unfollow(board);
    await tick();
    if (document.activeElement === document.body) place?.querySelector("input")?.focus();
  }
</script>

<div bind:this={place} class="grid max-w-prose gap-4">
  <div class="grid gap-2">
    <TextField
      label={t.company}
      type="search"
      maxlength={2000}
      bind:value={
        () => typed,
        (text) => {
          typed = text;
          void companies.search(text);
        }
      }
    />
    {#if companies.offers.length > 0}
      <ul aria-label={t.offers} class="divide-y divide-rule border-y border-rule">
        {#each companies.offers as { board, name, system } (board)}
          <li class="flex min-h-row items-center gap-3 px-2 py-1">
            <span class="min-w-0 flex-1 wrap-anywhere">
              {name} <span class="ml-1 text-note text-text-3">{system}</span>
            </span>
            {#if companies.isFollowed(board)}
              <span class="text-note text-text-2">{t.following}</span>
            {:else}
              <Button aria-label="{t.follow} {name}, {system}" onclick={() => void follow(board)}>
                {t.follow}
              </Button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <p role="status" class="text-text-2 empty:hidden">
      {#if companies.hasNoOffers}{t.noOffers}{/if}
    </p>
    <div role="alert">
      {#if companies.isFull}
        <p class="flex gap-2"><span class="text-caution"><Icon name="caution" /></span>{t.tooMany}</p>
      {/if}
    </div>
  </div>
  {#if rows.length > 0}
    <ul aria-label={t.companies} class="divide-y divide-rule border-y border-rule">
      {#each rows as row (row.board)}
        {const isChosen = $derived(companies.chosen.board === row.board)}
        {const isReading = $derived(companies.reading.includes(row.board))}
        <li class="flex items-center gap-1">
          <button
            type="button"
            aria-pressed={isChosen}
            class="flex min-h-row min-w-0 flex-1 flex-wrap items-baseline gap-x-3 px-2 py-1.5 text-left -outline-offset-2 hover:bg-hover"
            onclick={() => void companies.choose({ board: isChosen ? null : row.board })}
          >
            <span class={["wrap-anywhere", isChosen && "font-semibold"]}>
              {#if isChosen}<span class="mr-1 inline-block align-[-0.125em]">
                  <Icon name="check" />
                </span>{/if}{row.name}
            </span>
            <span class="text-note text-text-2">{stateText(row)}</span>
            {#if row.trouble !== null && !isReading}
              <span class="flex w-full gap-1.5 text-note text-text-2">
                <span class="text-caution"><Icon name="caution" /></span>{troubleText(row)}
              </span>
            {/if}
          </button>
          <Menu
            label={t.options(row.name)}
            icon="more"
            items={[
              { label: t.check, onselect: () => void companies.check(row.board) },
              { label: t.page, onselect: () => void opener.open(row.address) },
              { label: t.unfollow, onselect: () => void unfollow(row.board) },
            ]}
          />
        </li>
      {/each}
    </ul>
  {/if}
</div>
