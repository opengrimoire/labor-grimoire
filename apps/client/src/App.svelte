<script lang="ts">
  import { onMount, tick } from "svelte";
  import ClosingQuestion from "$lib/app/ClosingQuestion.svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import { steps } from "$lib/app/steps.svelte";
  import type { WindowFrame } from "$lib/backend";
  import FindPage from "$lib/find/FindPage.svelte";
  import { saving } from "$lib/find/saving.svelte";
  import { help } from "$lib/help/help.svelte";
  import HelpDialog from "$lib/help/HelpDialog.svelte";
  import JobsPage from "$lib/jobs/JobsPage.svelte";
  import { jobs } from "$lib/jobs/store.svelte";
  import FileDrop from "$lib/profile/FileDrop.svelte";
  import ProfilePage from "$lib/profile/ProfilePage.svelte";
  import StartPage from "$lib/profile/StartPage.svelte";
  import { profile } from "$lib/profile/store.svelte";
  import SettingsWindow from "$lib/settings/SettingsWindow.svelte";
  import ResizeEdges from "$lib/shell/ResizeEdges.svelte";
  import { shell } from "$lib/shell/shell.svelte";
  import Shortcuts from "$lib/shell/Shortcuts.svelte";
  import TitleBar from "$lib/shell/TitleBar.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { today } from "$lib/today/store.svelte";
  import TodayPage from "$lib/today/TodayPage.svelte";
  import Notice from "$lib/ui/Notice.svelte";

  interface Props {
    /** The window of the app, which has no bar of the system. */
    frame: WindowFrame;
  }

  const { frame }: Props = $props();

  // Without a job, nothing can wait for the person, and the profile is the first thing to do.
  shell.start(jobs.rows?.length ? "today" : "profile");
  const page = $derived(shell.active.page);

  let isMaximized = $state(false);
  async function look(): Promise<void> {
    isMaximized = await frame.isMaximized();
  }

  /** Whether the page that shows also shows this job. */
  function isHere(job: string): boolean {
    if (page === "find" && jobs.opened === undefined) return saving.has(job);
    return (page === "today" || page === "find") && jobs.opened !== undefined;
  }

  // Undo goes to the page where something changed, so the person sees what it did.
  onMount(() => {
    void look();
    steps.onreturn = ({ job, applications, companies }) => {
      if (job !== null) {
        if (!isHere(job)) shell.showJob(job);
      } else if (companies) shell.open("find");
      // A step of several applications can be of any page that shows them.
      else if (applications.length === 0) shell.open("profile");
    };
    return () => {
      steps.onreturn = () => undefined;
    };
  });

  // Each change can be an answer to what waits, or make something wait.
  $effect(() => {
    today.follow(steps.changes + jobs.reports);
  });

  /** Goes to the field that takes the text or the link of a job. */
  async function addJob(): Promise<void> {
    shell.open("jobs");
    await tick();
    document.querySelector<HTMLElement>("[data-new-job]")?.focus();
  }
</script>

<svelte:window
  onfocus={() => {
    today.wake();
  }}
  onresize={() => void look()}
/>
<Shortcuts {frame} onnewjob={() => void addJob()} />

<ClosingQuestion />
{#if shell.settings}<SettingsWindow section={shell.settings} />{/if}
{#if help.request}
  {#key help.request.ask}
    <HelpDialog
      request={help.request}
      onsettings={() => {
        help.close();
        shell.settings = "help";
      }}
    />
  {/key}
{/if}
{#if preferences.help}
  <p role="status" class="sr-only">
    {help.offers.length > 0 ? words.t.help.ready(help.offers.length) : ""}
  </p>
{/if}
<FileDrop
  ondrop={() => {
    shell.settings = undefined;
    shell.open("profile");
  }}
/>

<div class="flex h-dvh flex-col bg-frame text-text">
  <TitleBar {frame} {isMaximized} />
  <main
    class="mx-gap mb-gap flex min-h-0 flex-1 flex-col overflow-hidden rounded-page border border-edge bg-surface"
  >
    <!-- It stands on every page, because it is about all that the person does now. -->
    <div role="alert" class="shrink-0">
      {#if preferences.notKept}
        <div class="border-b border-rule px-5 py-2.5">
          <Notice>{words.t.notKept[preferences.notKept]}</Notice>
        </div>
      {/if}
      {#if steps.hasFailed}
        <div class="border-b border-rule px-5 py-2.5"><Notice>{words.t.steps.failed}</Notice></div>
      {/if}
    </div>
    <div id="tab-page" role="tabpanel" aria-labelledby="tab-{shell.active.id}" class="min-h-0 flex-1">
      {#key shell.active.id}
        {#if page === "today"}
          <TodayPage />
        {:else if page === "jobs"}
          <JobsPage />
        {:else if page === "find"}
          <FindPage onpaste={() => void addJob()} />
        {:else if profile.view && !profile.hasStarted}
          <StartPage />
        {:else}
          <ProfilePage />
        {/if}
      {/key}
    </div>
  </main>
</div>
{#if !isMaximized}<ResizeEdges {frame} />{/if}
