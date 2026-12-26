<script lang="ts">
  import { onMount } from "svelte";
  import ClosingQuestion from "$lib/app/ClosingQuestion.svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import { steps } from "$lib/app/steps.svelte";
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
  import SettingsPage from "$lib/settings/SettingsPage.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { today } from "$lib/today/store.svelte";
  import TodayPage from "$lib/today/TodayPage.svelte";
  import Frame from "$lib/ui/Frame.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  type Page = "today" | "jobs" | "find" | "profile" | "settings";
  // Without a job, nothing can wait for the person, and the profile is the first thing to do.
  let page = $state<Page>(jobs.rows?.length ? "today" : "profile");

  /** Whether the page that shows also shows this job. */
  function isHere(job: string): boolean {
    if (page === "find" && jobs.opened === undefined) return saving.has(job);
    return (page === "today" || page === "find") && jobs.opened !== undefined;
  }

  // Undo goes to the page where something changed, so the person sees what it did.
  onMount(() => {
    steps.onreturn = ({ job, applications, companies }) => {
      if (job !== null) {
        if (!isHere(job)) page = "jobs";
      } else if (companies) page = "find";
      // A step of several applications can be of any page that shows them.
      else if (applications.length === 0) page = "profile";
    };
    return () => {
      steps.onreturn = () => undefined;
    };
  });

  // Each change can be an answer to what waits, or make something wait.
  $effect(() => {
    today.follow(steps.changes + jobs.reports);
  });

  /** Opens a page. The ones that can show a job are always their lists. */
  function open(chosen: Page): void {
    if (chosen === "today" || chosen === "jobs" || chosen === "find") jobs.close();
    page = chosen;
  }
</script>

<svelte:window
  onfocus={() => {
    today.wake();
  }}
/>

<ClosingQuestion />
{#if help.request}
  {#key help.request.ask}
    <HelpDialog
      request={help.request}
      onsettings={() => {
        help.close();
        page = "settings";
      }}
    />
  {/key}
{/if}
{#if preferences.help}
  <p role="status" class="sr-only">
    {help.offers.length > 0 ? words.t.help.ready(help.offers.length) : ""}
  </p>
{/if}
<FileDrop ondrop={() => (page = "profile")} />

<Frame
  label={words.t.navigation.label}
  menuLabel={words.t.navigation.menu}
  entries={[
    { page: "today", label: words.t.navigation.today, count: today.count },
    { page: "jobs", label: words.t.navigation.jobs },
    { page: "find", label: words.t.navigation.find },
    { page: "profile", label: words.t.navigation.profile },
    { page: "settings", label: words.t.navigation.settings, last: true },
  ]}
  current={page}
  onopen={open}
>
  <!-- A page with its own scroll areas takes the height of the window, and not more. -->
  <div class="flex min-h-full flex-col has-data-fills:h-full">
    <!-- It stands on every page, because it is about all that the person does now. -->
    <div role="alert">
      {#if preferences.notKept}
        <p class="flex gap-2 border-b border-rule px-8 py-3">
          <span class="mt-0.5 text-caution"><Icon name="caution" /></span>
          <span class="max-w-prose">{words.t.notKept[preferences.notKept]}</span>
        </p>
      {/if}
    </div>
    {#if page === "today"}
      <TodayPage />
    {:else if page === "jobs"}
      <JobsPage />
    {:else if page === "find"}
      <FindPage
        onpaste={() => {
          open("jobs");
        }}
      />
    {:else if page === "profile" && profile.view && !profile.hasStarted}
      <StartPage />
    {:else if page === "profile"}
      <ProfilePage />
    {:else}
      <SettingsPage />
    {/if}
  </div>
</Frame>
