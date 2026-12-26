<script lang="ts">
  import { tick } from "svelte";
  import type { RemoteRow } from "$lib/backend";
  import { showDay } from "$lib/jobs/days";
  import { countries, countryName } from "$lib/profile/countries";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Table from "$lib/ui/Table.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import PageLink from "./PageLink.svelte";
  import Refused from "./Refused.svelte";
  import SaveJob from "./SaveJob.svelte";
  import { opener } from "./saving.svelte";
  import { remote } from "./shared.svelte";
  import { problemText, REMOTE_SOURCE } from "./sources";

  const t = $derived(words.t.find);
  const { now } = $derived(remote);
  const options = $derived([{ value: "", label: t.anyCountry }, ...countries(words.locale)]);
  let table = $state<{ focusRow: (key: string) => Promise<boolean> }>();
  let end = $state<HTMLElement>();

  /** Asks for more jobs. The keyboard goes to the first new one when the button is gone. */
  async function more(): Promise<void> {
    const before = remote.jobs.length;
    await remote.more();
    await tick();
    if (document.activeElement !== document.body) return;
    const first = remote.jobs[before];
    if (!first || !(await table?.focusRow(first.address))) end?.focus();
  }

  /** From where a person can do the job, in the words of the site. */
  function openText({ countries: codes, others }: RemoteRow): string {
    if (codes.length === 0 && others === 0) return t.search.everywhere;
    const names = codes.map((code) => countryName(code, words.locale));
    if (others > 0) names.push(t.search.others(new Intl.NumberFormat(words.locale).format(others)));
    return t.search.openTo(new Intl.ListFormat(words.locale, { type: "conjunction" }).format(names));
  }
</script>

<form
  class="grid gap-2"
  onsubmit={(event) => {
    event.preventDefault();
    void remote.search();
  }}
>
  <div class="flex flex-wrap items-end gap-x-4 gap-y-3">
    <div class="w-72 max-w-full">
      <TextField label={t.search.words} type="search" maxlength={200} bind:value={remote.words} />
    </div>
    <Select
      label={t.search.country}
      {options}
      value={remote.country ?? ""}
      onselect={(code: string) => (remote.chosen = code || null)}
    />
    <Button type="submit" kind="main" pending={now.is === "asking" && remote.jobs.length === 0}>
      {t.search.button}
    </Button>
  </div>
  <p class="text-note text-text-2">{t.search.sends}</p>
</form>

<div role="status" class="empty:hidden">
  {#if now.is === "answered" && remote.jobs.length === 0}
    <p>{t.search.none}</p>
  {:else if now.is === "refused"}
    <div class="flex flex-wrap items-center gap-2">
      <span class="text-caution"><Icon name="caution" /></span>
      <p class="max-w-prose">
        {now.problem.why === "failed" ? t.search.failed : problemText(t, now.problem)}
      </p>
      <Button onclick={() => void remote.more()}>{t.search.again}</Button>
    </div>
  {/if}
</div>

{#if remote.jobs.length > 0}
  <div class="grid gap-3">
    <p class="text-text-2">
      {t.search.credit}
      <PageLink address={REMOTE_SOURCE.address} text={REMOTE_SOURCE.name} />
    </p>
    <Table
      bind:this={table}
      label={t.search.results}
      columns={[
        { id: "title", label: t.columns.title, wide: true },
        { id: "company", label: t.columns.company, shownFrom: "narrow" },
        { id: "salary", label: t.columns.salary, shownFrom: "medium" },
        { id: "day", label: t.columns.day, shownFrom: "medium" },
        { id: "source", label: t.columns.source, shownFrom: "wide" },
        { id: "actions", label: t.columns.actions, labelHidden: true },
      ]}
      rows={remote.jobs}
      keyOf={(row: RemoteRow) => row.address}
      onopen={(row: RemoteRow) => void opener.open(row.address)}
    >
      {#snippet cell(row: RemoteRow, column: string, isReachable: boolean)}
        {#if column === "title"}
          <span class="line-clamp-2 break-words">{row.title}</span>
          <span class="block text-note break-words text-text-2 @md:hidden">{row.company}</span>
          <span class="block text-note text-text-2">{openText(row)}</span>
          <span class="block text-note break-words text-text-2 @3xl:hidden">{row.salary}</span>
          <Refused address={row.address} />
        {:else if column === "company"}
          <span class="line-clamp-2 min-w-24 break-words @3xl:min-w-36">{row.company}</span>
        {:else if column === "salary"}
          <span class="line-clamp-3 min-w-28 break-words">{row.salary}</span>
        {:else if column === "day"}
          <span class="text-note whitespace-nowrap text-text-2">
            {#if row.posted !== null}{showDay(row.posted, words.locale)}{/if}
          </span>
        {:else if column === "source"}
          <PageLink address={row.address} text={REMOTE_SOURCE.name} tabindex={isReachable ? 0 : -1} />
        {:else}
          <SaveJob
            title={row.title}
            address={row.address}
            known={row.job}
            read={() => remote.read(row)}
            {isReachable}
          />
        {/if}
      {/snippet}
    </Table>
    {#if now.is === "asking" || (now.is === "answered" && !now.isLast)}
      <div>
        <Button pending={now.is === "asking"} onclick={() => void more()}>{t.more}</Button>
      </div>
    {:else if now.is === "answered"}
      <p bind:this={end} tabindex="-1" class="text-text-2">{t.search.end}</p>
    {/if}
  </div>
{/if}
