<script lang="ts">
  import { tick, untrack } from "svelte";
  import { steps } from "$lib/app/steps.svelte";
  import OpenedJob from "$lib/jobs/OpenedJob.svelte";
  import { jobs } from "$lib/jobs/store.svelte";
  import Page from "$lib/shell/Page.svelte";
  import { shell } from "$lib/shell/shell.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Notice from "$lib/ui/Notice.svelte";
  import Parts from "$lib/ui/Parts.svelte";
  import CompanyList from "./CompanyList.svelte";
  import Openings from "./Openings.svelte";
  import PageLink from "./PageLink.svelte";
  import RemoteJobs from "./RemoteJobs.svelte";
  import { opener } from "./saving.svelte";
  import { companies, part } from "./shared.svelte";
  import { COMPANY_SOURCE } from "./sources";

  /** Leads to the page where the person pastes a job. */
  const { onpaste }: { onpaste: () => void } = $props();
  const PARTS = ["companies", "remote"] as const;
  const t = $derived(words.t.find);

  /** A step, and each list that the app reads in the background, can change what is here. */
  const changes = $derived(steps.changes + jobs.companies);

  $effect(() => {
    // Below 0 there is nothing. The page reads the number, so each new one starts this again. The core remembers that
    // the person saw the jobs that it gives, so it is asked only when they show.
    if (jobs.opened !== undefined || part.shown !== "companies" || changes < 0) return;
    untrack(() => void companies.load());
  });

  /** The saved job that was open last. The keyboard goes back to its row. */
  let last: string | undefined;

  $effect(() => {
    if (jobs.opened !== undefined) last = jobs.opened;
    if (jobs.opened !== undefined || last === undefined) return;
    last = undefined;
    if (document.activeElement === document.body)
      void tick().then(() => {
        shell.focusTitle();
      });
  });

  $effect(() => () => {
    opener.hasFailed = false;
  });
</script>

{#snippet start()}
  <Parts
    label={words.t.navigation.find}
    parts={PARTS.map((value) => ({ value, label: t.parts[value] }))}
    value={part.shown}
    onselect={(one: (typeof PARTS)[number]) => (part.shown = one)}
  />
{/snippet}

{#if jobs.isUnread || jobs.opened !== undefined}
  <OpenedJob back={words.t.navigation.find} />
{:else}
  <Page title={words.t.navigation.find} {start} wide>
    <div class="grid grid-cols-1 content-start gap-5 pt-1 pb-10">
      <div role="alert" class="px-5 empty:hidden">
        {#if opener.hasFailed}<Notice>{t.unopened}</Notice>{/if}
      </div>
      {#if part.shown === "remote"}
        <RemoteJobs />
      {:else if companies.isUnread}
        <div role="alert" class="px-5">
          <Notice>
            {t.notRead}
            {#snippet actions()}
              <Button onclick={() => void companies.load()}>{t.search.again}</Button>
            {/snippet}
          </Notice>
        </div>
      {:else}
        <CompanyList />
        <Openings />
      {/if}
      <div class="grid gap-1 px-5 text-note text-text-2">
        <p>
          {t.local}
          <button
            type="button"
            class="-mx-1 rounded-control px-1 underline decoration-rule-strong underline-offset-2 hover:bg-hover hover:text-text"
            onclick={onpaste}
          >
            {words.t.navigation.jobs}
          </button>
        </p>
        {#if part.shown === "companies" && !companies.isUnread}
          <p>
            {t.credit.names}
            <PageLink address={COMPANY_SOURCE.address} text={COMPANY_SOURCE.name} />
            {t.credit.by}
            <PageLink address={COMPANY_SOURCE.licenseAddress} text={COMPANY_SOURCE.license} />
          </p>
        {/if}
      </div>
    </div>
  </Page>
{/if}
