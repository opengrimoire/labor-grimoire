<script lang="ts">
  import StepButtons from "$lib/app/StepButtons.svelte";
  import type { JobView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { jobs } from "./store.svelte";

  interface Props {
    job: JobView;
  }

  const { job }: Props = $props();
  const where = $derived([job.about.company, job.about.place].filter((text) => text !== "").join(", "));
</script>

<div class="flex items-center gap-1 px-6 py-2">
  <Button
    kind="quiet"
    onclick={() => {
      jobs.close();
    }}
  >
    {words.t.jobs.all}
  </Button>
  <StepButtons />
</div>
<article class="max-w-prose px-8 pb-12">
  <header class="border-b border-rule pb-4">
    <h1 class="text-name font-semibold break-words">{job.about.title || job.opening}</h1>
    {#if where}<p class="break-words">{where}</p>{/if}
  </header>
  <p class="pt-4 break-words whitespace-pre-wrap">{job.pieces.map(({ text }) => text).join("")}</p>
</article>
