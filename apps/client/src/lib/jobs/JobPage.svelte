<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import StepButtons from "$lib/app/StepButtons.svelte";
  import { onMount, tick } from "svelte";
  import type { JobView } from "$lib/backend";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { cv } from "./cv.svelte";
  import { Links } from "./links.svelte";
  import JobBar from "./JobBar.svelte";
  import Sheet from "./Sheet.svelte";
  import Posting from "./Posting.svelte";
  import { jobs } from "./store.svelte";

  const { job }: { job: JobView } = $props();
  const t = $derived(words.t.jobs);
  const links = new Links(() => cv.view);

  /** The side that a narrow window shows. A wide one shows both. */
  let side = $state<"job" | "cv">("job");
  let posting = $state<Posting>();
  let root = $state<HTMLElement>();

  onMount(() => {
    // What the person pressed to come here is gone, so the keyboard goes on from the name of the job.
    if (document.activeElement === document.body) root?.querySelector("h1")?.focus({ preventScroll: true });
  });

  /** Shows a requirement of a line. A narrow window goes to the job for it. */
  async function onrequirement(id: string): Promise<void> {
    links.pick("requirement", id);
    side = "job";
    await tick();
    posting?.focus(id);
  }

  $effect(() => {
    const { design } = preferences;
    void cv.show({ job, profile: profile.view, design });
  });
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape" && !event.defaultPrevented) links.clear();
  }}
/>

{#snippet switchTo(to: "job" | "cv", label: string)}
  <button
    type="button"
    aria-pressed={side === to}
    class={[
      "min-h-control border-b-2 px-2 hover:bg-hover",
      side === to ? "border-text font-semibold" : "border-transparent text-text-2",
    ]}
    onclick={() => (side = to)}
  >
    {label}
  </button>
{/snippet}

<div bind:this={root} data-fills class="flex min-h-0 flex-1 flex-col">
  <div class="flex flex-wrap items-center gap-1 px-5 py-2">
    <Button
      kind="quiet"
      onclick={() => {
        jobs.close();
      }}
    >
      {t.all}
    </Button>
    <StepButtons />
    <div role="group" aria-label={t.sides.label} class="ml-auto flex gap-2 min-[75rem]:hidden">
      {@render switchTo("job", t.sides.job)}
      {@render switchTo("cv", t.sides.cv)}
    </div>
  </div>
  <div role="alert">
    {#if cv.hasFailed}
      <div class="flex flex-wrap items-center gap-2 border-t border-rule px-8 py-2">
        <span class="text-caution"><Icon name="caution" /></span>
        <p class="max-w-prose">{cv.view ? t.old : t.undrawn}</p>
        <Button onclick={() => void cv.again()}>{words.t.steps.again}</Button>
      </div>
    {/if}
  </div>
  <!-- In a narrow window both sides are in the same place, so each one keeps where it was. -->
  <div
    class="grid min-h-0 flex-1 grid-cols-1 grid-rows-1 min-[75rem]:grid-cols-[minmax(0,1fr)_clamp(26rem,40%,42rem)]"
  >
    <div class={["col-start-1 row-start-1 min-h-0 min-w-0", side === "cv" && "max-[75rem]:invisible"]}>
      <Posting bind:this={posting} {job} {links} view={cv.view} />
    </div>
    <div
      class={[
        "col-start-1 row-start-1 min-h-0 min-w-0 min-[75rem]:col-start-2 min-[75rem]:border-l min-[75rem]:border-rule",
        side === "job" && "max-[75rem]:invisible",
      ]}
    >
      {#if cv.view}<Sheet
          {job}
          view={cv.view}
          {links}
          onrequirement={(id: string) => void onrequirement(id)}
        />{/if}
    </div>
  </div>
  {#if cv.view}<JobBar job={job.id} view={cv.view} />{/if}
</div>
