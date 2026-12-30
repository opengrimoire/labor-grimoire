<script lang="ts">
  import Page from "$lib/shell/Page.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Notice from "$lib/ui/Notice.svelte";
  import JobPage from "./JobPage.svelte";
  import { jobs } from "./store.svelte";

  /** `back` is the name of the page behind the job. */
  const { back }: { back: string } = $props();
</script>

{#if jobs.isUnread}
  <Page title={words.t.navigation.jobs}>
    <div role="alert">
      <Notice>
        {words.t.jobs.unread}
        {#snippet actions()}
          <Button onclick={() => void jobs.load()}>{words.t.steps.again}</Button>
        {/snippet}
      </Notice>
    </div>
  </Page>
{:else}
  <!-- Requirements of two jobs can have the same name, so nothing of one page may stay for the next job. -->
  {#key jobs.job?.id}
    {#if jobs.job}<JobPage job={jobs.job} {back} />{/if}
  {/key}
{/if}
