<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import StepButtons from "$lib/app/StepButtons.svelte";
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import type { JobView } from "$lib/backend";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { cv } from "./cv.svelte";
  import { Links } from "./links.svelte";
  import JobBar from "./JobBar.svelte";
  import { letter } from "./letter.svelte";
  import LetterBar from "./LetterBar.svelte";
  import LetterSheet from "./LetterSheet.svelte";
  import Sheet from "./Sheet.svelte";
  import Posting from "./Posting.svelte";
  import { jobs } from "./store.svelte";

  const { job }: { job: JobView } = $props();
  const t = $derived(words.t.jobs);
  const links = new Links(() => cv.view);

  type Paper = "cv" | "letter";
  const PAPERS: readonly Paper[] = ["cv", "letter"];

  /** The document beside the job. */
  let paper = $state<Paper>("cv");
  /** What a narrow window shows. A wide one shows the job and the document. */
  let side = $state<"job" | "paper">("job");
  /** The person looked at the letter, so it stays where it was behind the CV. */
  let hasLetter = $state(false);
  let posting = $state<Posting>();
  let root = $state<HTMLElement>();

  onMount(() => {
    // What the person pressed to come here is gone, so the keyboard goes on from the name of the job.
    if (document.activeElement === document.body) root?.querySelector("h1")?.focus({ preventScroll: true });
  });

  function show(next: Paper): void {
    paper = next;
    side = "paper";
    if (next === "letter") hasLetter = true;
  }

  onDestroy(() => {
    letter.close();
  });

  /** Shows a requirement of a line. A narrow window goes to the job for it. */
  async function onrequirement(id: string): Promise<void> {
    links.pick("requirement", id);
    side = "job";
    await tick();
    posting?.focus(id);
  }

  /** What decides both documents, besides the job. */
  const looks = $derived({ profile: profile.view, design: preferences.design });

  $effect(() => {
    void cv.show({ job, ...looks });
  });

  // The same things decide the letter, when the person looks at it.
  $effect(() => {
    const { id } = job;
    if (hasLetter && looks.profile) untrack(() => void letter.show(id));
  });
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape" && !event.defaultPrevented) links.clear();
  }}
/>

{#snippet choice(label: string, isShown: boolean, onselect: () => void)}
  <button
    type="button"
    aria-pressed={isShown}
    class={[
      "min-h-control border-b-2 px-2 hover:bg-hover",
      isShown ? "border-text font-semibold" : "border-transparent text-text-2",
    ]}
    onclick={onselect}
  >
    {label}
  </button>
{/snippet}

{#snippet papers(isSeen: boolean)}
  {#each PAPERS as one (one)}
    {@render choice(t.sides[one], isSeen && paper === one, () => {
      show(one);
    })}
  {/each}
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
      {@render choice(t.sides.job, side === "job", () => (side = "job"))}
      {@render papers(side === "paper")}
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
  <div role="alert">
    {#if letter.isUnread}
      <div class="flex flex-wrap items-center gap-2 border-t border-rule px-8 py-2">
        <span class="text-caution"><Icon name="caution" /></span>
        <p class="max-w-prose">{t.letter.unread}</p>
        <Button onclick={() => void letter.show(job.id)}>{words.t.steps.again}</Button>
      </div>
    {/if}
  </div>
  <!-- In a narrow window both sides are in the same place, so each one keeps where it was. -->
  <div
    class="grid min-h-0 flex-1 grid-cols-1 grid-rows-1 min-[75rem]:grid-cols-[minmax(0,1fr)_clamp(26rem,40%,42rem)]"
  >
    <div class={["col-start-1 row-start-1 min-h-0 min-w-0", side === "paper" && "max-[75rem]:invisible"]}>
      <Posting bind:this={posting} {job} {links} view={cv.view} />
    </div>
    <div
      class={[
        "col-start-1 row-start-1 flex min-h-0 min-w-0 flex-col min-[75rem]:col-start-2 min-[75rem]:border-l min-[75rem]:border-rule",
        side === "job" && "max-[75rem]:invisible",
      ]}
    >
      <div
        role="group"
        aria-label={t.sides.paper}
        class="flex gap-2 border-b border-rule bg-frame px-5 max-[75rem]:hidden"
      >
        {@render papers(true)}
      </div>
      <!-- Both documents are in the same place too. -->
      <div class="grid min-h-0 flex-1 grid-cols-1 grid-rows-1">
        <div class={["col-start-1 row-start-1 min-h-0 min-w-0", paper !== "cv" && "invisible"]}>
          {#if cv.view}
            <Sheet {job} view={cv.view} {links} onrequirement={(id: string) => void onrequirement(id)} />
          {/if}
        </div>
        {#if hasLetter}
          <div class={["col-start-1 row-start-1 min-h-0 min-w-0", paper !== "letter" && "invisible"]}>
            {#if letter.view}
              <LetterSheet job={job.id} view={letter.view} />
            {/if}
          </div>
        {/if}
      </div>
    </div>
  </div>
  {#if paper === "letter"}
    {#if letter.view}<LetterBar job={job.id} view={letter.view} />{/if}
  {:else if cv.view}
    <JobBar paper={{ job: job.id, is: "cv" }} revision={cv.view.revision} />
  {/if}
</div>
