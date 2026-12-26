<script lang="ts">
  import { untrack } from "svelte";
  import StepButtons from "$lib/app/StepButtons.svelte";
  import { steps } from "$lib/app/steps.svelte";
  import OpenedJob from "$lib/jobs/OpenedJob.svelte";
  import { jobs } from "$lib/jobs/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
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
  let page = $state<HTMLElement>();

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
    if (jobs.opened !== undefined || last === undefined || !page) return;
    last = undefined;
    if (document.activeElement === document.body) page.querySelector("h1")?.focus();
  });

  $effect(() => () => {
    opener.hasFailed = false;
  });
</script>

{#if jobs.isUnread || jobs.opened !== undefined}
  <OpenedJob back={words.t.navigation.find} />
{:else}
  <div bind:this={page} class="grid flex-1 grid-cols-1 content-start gap-6 p-8">
    <div class="grid gap-2">
      <div class="flex items-center gap-1">
        <h1 tabindex="-1" class="mr-3 text-title font-semibold">{words.t.navigation.find}</h1>
        <StepButtons />
      </div>
      <p class="max-w-prose text-text-2">
        {t.local}
        <button
          type="button"
          class="-mx-1 rounded-control px-1 underline decoration-rule-strong underline-offset-2 hover:bg-hover"
          onclick={onpaste}
        >
          {words.t.navigation.jobs}
        </button>
      </p>
    </div>
    <div class="flex gap-4 border-b border-rule">
      {#each PARTS as one (one)}
        <button
          type="button"
          aria-pressed={part.shown === one}
          class={[
            "-mb-px min-h-control border-b-2 px-2 hover:bg-hover",
            part.shown === one ? "border-text font-semibold" : "border-transparent text-text-2",
          ]}
          onclick={() => (part.shown = one)}
        >
          {t.parts[one]}
        </button>
      {/each}
    </div>
    <div role="alert" class="empty:hidden">
      {#if opener.hasFailed}
        <p class="flex gap-2"><span class="text-caution"><Icon name="caution" /></span>{t.unopened}</p>
      {/if}
    </div>
    {#if part.shown === "remote"}
      <RemoteJobs />
    {:else if companies.isUnread}
      <div role="alert" class="flex flex-wrap items-center gap-2">
        <span class="text-caution"><Icon name="caution" /></span>
        <p>{t.notRead}</p>
        <Button onclick={() => void companies.load()}>{t.search.again}</Button>
      </div>
    {:else}
      <CompanyList />
      <Openings />
      <p class="text-note text-text-3">
        {t.credit.names}
        <PageLink address={COMPANY_SOURCE.address} text={COMPANY_SOURCE.name} />
        {t.credit.by}
        <PageLink address={COMPANY_SOURCE.licenseAddress} text={COMPANY_SOURCE.license} />
      </p>
    {/if}
  </div>
{/if}
