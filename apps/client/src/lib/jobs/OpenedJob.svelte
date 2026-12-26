<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import JobPage from "./JobPage.svelte";
  import { jobs } from "./store.svelte";

  /** `back` is the name of the page behind the job. */
  const { back }: { back: string } = $props();
</script>

{#if jobs.isUnread}
  <div class="grid justify-items-start gap-3 p-8">
    <h1 class="sr-only">{words.t.navigation.jobs}</h1>
    <p class="flex gap-2" role="alert">
      <span class="mt-0.5 text-caution"><Icon name="caution" /></span>{words.t.jobs.unread}
    </p>
    <Button onclick={() => void jobs.load()}>{words.t.steps.again}</Button>
  </div>
{:else}
  <!-- Requirements of two jobs can have the same name, so nothing of one page may stay for the next job. -->
  {#key jobs.job?.id}
    {#if jobs.job}<JobPage job={jobs.job} {back} />{/if}
  {/key}
{/if}
