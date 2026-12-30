<script lang="ts">
  import { tick } from "svelte";
  import type { Language, OpeningRow } from "$lib/backend";
  import { LANGUAGES } from "$lib/backend";
  import { showDay } from "$lib/jobs/days";
  import { countryName } from "$lib/profile/countries";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Checkbox from "$lib/ui/Checkbox.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Table from "$lib/ui/Table.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import PageLink from "./PageLink.svelte";
  import Refused from "./Refused.svelte";
  import SaveJob from "./SaveJob.svelte";
  import { opener } from "./saving.svelte";
  import { companies } from "./shared.svelte";

  /** The jobs of the companies that the person follows. */
  const t = $derived(words.t.find);
  const view = $derived(companies.view);
  const chosen = $derived(companies.chosen);
  const numbers = $derived(new Intl.NumberFormat(words.locale));
  let table = $state<{ focusRow: (key: string) => Promise<boolean> }>();

  function keyOf({ board, id }: OpeningRow): string {
    return `${board} ${id}`;
  }

  /** Shows more jobs. The keyboard goes to the first new one when the button is gone. */
  async function more(): Promise<void> {
    const before = view?.openings.length ?? 0;
    await companies.more();
    await tick();
    const first = view?.openings[before];
    if (first && document.activeElement === document.body) await table?.focusRow(keyOf(first));
  }

  /** The countries that the jobs name, and the one of the filter. */
  const countries = $derived.by(() => {
    const { compare } = new Intl.Collator(words.language);
    const codes = [
      ...new Set([...(view?.countries ?? []), ...(companies.country ? [companies.country] : [])]),
    ];
    return [
      { value: "", label: t.anyCountry },
      ...codes
        .map((value) => ({ value, label: countryName(value, words.locale) }))
        .sort((one, other) => compare(one.label, other.label)),
    ];
  });

  const languages = $derived([
    { value: "" as const, label: t.anyLanguage },
    ...LANGUAGES.map((value) => ({ value, label: words.t.settings.languages[value] })),
  ]);

  function systemOf(board: string): string {
    return view?.companies.find((company) => company.board === board)?.system ?? "";
  }

  function dayText({ posted, found }: OpeningRow): string {
    return posted === null ? t.found(showDay(found, words.locale)) : showDay(posted, words.locale);
  }
</script>

{#if view && view.companies.some(({ checked }) => checked !== null)}
  <div class="grid grid-cols-1 gap-3">
    <div class="flex flex-wrap items-end gap-x-4 gap-y-3 px-5">
      <div class="w-72 max-w-full">
        <TextField
          label={t.words}
          type="search"
          maxlength={200}
          bind:value={() => chosen.words, (text) => void companies.choose({ words: text })}
        />
      </div>
      <Select
        label={t.country}
        options={countries}
        value={companies.country ?? ""}
        onselect={(code: string) => void companies.choose({ country: code || null, with_unknown: false })}
      />
      <Select
        label={t.language}
        options={languages}
        value={chosen.language ?? ""}
        onselect={(language: Language | "") => void companies.choose({ language: language || null })}
      />
      <div class="flex min-h-control items-center">
        <Checkbox
          label={t.isRemote}
          checked={chosen.is_remote}
          onselect={(is_remote: boolean) => void companies.choose({ is_remote })}
        />
      </div>
    </div>
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 px-5 text-text-2">
      <p role="status">
        {#if view.count === 0}
          {companies.isFiltered ? t.none : t.empty}
        {:else if view.openings.length < view.count}
          {t.shown(numbers.format(view.openings.length), numbers.format(view.count))}
        {:else}
          {t.jobs(numbers.format(view.count), view.count === 1)}
        {/if}
      </p>
      {#if view.unknown > 0 && !chosen.with_unknown}
        <Button kind="quiet" onclick={() => void companies.choose({ with_unknown: true })}>
          {t.unknown(numbers.format(view.unknown), view.unknown === 1)}
        </Button>
      {/if}
      {#if view.count === 0 && companies.isFiltered}
        <Button kind="quiet" onclick={() => void companies.chooseAll()}>{t.all}</Button>
      {/if}
    </div>
    {#if view.openings.length > 0}
      <Table
        bind:this={table}
        label={t.parts.companies}
        columns={[
          { id: "title", label: t.columns.title, wide: true },
          { id: "company", label: t.columns.company, shownFrom: "narrow" },
          { id: "place", label: t.columns.place, shownFrom: "medium" },
          { id: "day", label: t.columns.day, shownFrom: "medium" },
          { id: "source", label: t.columns.source, shownFrom: "wide" },
          { id: "actions", label: t.columns.actions, labelHidden: true },
        ]}
        rows={view.openings}
        {keyOf}
        onopen={(row: OpeningRow) => void opener.open(row.address)}
      >
        {#snippet cell(row: OpeningRow, column: string, isReachable: boolean)}
          {#if column === "title"}
            <span class="line-clamp-2 break-words">{row.title}</span>
            <span class="block text-note break-words text-text-2 @md:hidden">{row.company}</span>
            <span class="block text-note break-words text-text-2 @3xl:hidden">{row.place}</span>
            <span class="flex flex-wrap gap-x-3 text-note text-text-2 @5xl:hidden">
              <span class="@3xl:hidden">{dayText(row)}</span>
              <PageLink address={row.address} text={systemOf(row.board)} tabindex={isReachable ? 0 : -1} />
            </span>
            {#if row.is_new || row.is_remote || row.closes !== null}
              <span class="flex flex-wrap gap-x-3 text-note text-text-2">
                {#if row.is_new}<span class="font-semibold text-text">{t.isNew}</span>{/if}
                {#if row.is_remote}<span>{t.remote}</span>{/if}
                {#if row.closes !== null}<span>{t.closes(showDay(row.closes, words.locale))}</span>{/if}
              </span>
            {/if}
            {#if row.is_missing}<span class="block text-note text-text-2">{t.missing}</span>{/if}
            <Refused of={keyOf(row)} />
          {:else if column === "company"}
            <span class="line-clamp-2 min-w-24 break-words @3xl:min-w-36">{row.company}</span>
          {:else if column === "place"}
            <span class="line-clamp-2 min-w-24 break-words @3xl:min-w-36">{row.place}</span>
          {:else if column === "day"}
            <span class="text-note whitespace-nowrap text-text-2">{dayText(row)}</span>
          {:else if column === "source"}
            <span class="whitespace-nowrap">
              <PageLink address={row.address} text={systemOf(row.board)} tabindex={isReachable ? 0 : -1} />
            </span>
          {:else}
            <SaveJob
              title={row.title}
              of={keyOf(row)}
              known={row.job}
              read={() => companies.read(row)}
              {isReachable}
            />
          {/if}
        {/snippet}
      </Table>
      {#if view.openings.length < view.count}
        <div class="px-5"><Button onclick={() => void more()}>{t.more}</Button></div>
      {/if}
    {/if}
  </div>
{/if}
