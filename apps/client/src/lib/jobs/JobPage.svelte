<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import StepButtons from "$lib/app/StepButtons.svelte";
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import type { JobView } from "$lib/backend";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { cv } from "./cv.svelte";
  import { Links } from "./links.svelte";
  import JobBar from "./JobBar.svelte";
  import { form } from "./form.svelte";
  import FormBar from "./FormBar.svelte";
  import FormSheet from "./FormSheet.svelte";
  import { journal } from "./journal.svelte";
  import { letter } from "./letter.svelte";
  import LetterBar from "./LetterBar.svelte";
  import LetterSheet from "./LetterSheet.svelte";
  import LifeMenu from "./LifeMenu.svelte";
  import NotesSheet from "./NotesSheet.svelte";
  import Sheet from "./Sheet.svelte";
  import Posting from "./Posting.svelte";
  import { sent } from "./sent.svelte";
  import SentBar from "./SentBar.svelte";
  import SentSheet from "./SentSheet.svelte";
  import { jobs, type PaperName, type Way } from "./store.svelte";

  interface Props {
    job: JobView;
    /** Name of the page behind the job. */
    back: string;
  }

  const { job, back }: Props = $props();
  const t = $derived(words.t.jobs);
  /** The app keeps a copy of what was sent, and nobody can change it. */
  const isSent = $derived(job.sent !== null);
  /** What the app would send now. */
  const shown = $derived(isSent ? undefined : cv.view);
  const links = new Links(() => shown);

  const PAPERS: readonly PaperName[] = ["cv", "letter", "form", "notes"];
  const SENT_PAPERS = ["cv", "letter", "form"] as const;
  /** What the person came for. */
  const first = untrack(() => jobs.paper);

  /** What stands beside the job. */
  let paper = $state<PaperName>(first ?? "cv");
  /** What a narrow window shows. A wide one shows the job and the document. */
  let side = $state<"job" | "paper">(first === undefined ? "job" : "paper");
  /** The person looked at these, so each one stays where it was behind another one. */
  let hasLetter = $state(first === "letter");
  let hasForm = $state(first === "form");
  let hasNotes = $state(first === "notes");
  let posting = $state<Posting>();
  let sentBar = $state<SentBar>();
  let root = $state<HTMLElement>();

  onMount(() => {
    // What the person pressed to come here is gone, so the keyboard goes on from the name of the job. Only the heading
    // that this width shows takes the focus.
    if (document.activeElement !== document.body) return;
    root?.querySelectorAll("h1").forEach((heading) => {
      heading.focus({ preventScroll: true });
    });
  });

  /** Goes on with the review. A text that is being written is saved first. */
  function go(way: Way): void {
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    void jobs.go(way);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented) return;
    if (event.key === "Escape") {
      links.clear();
      return;
    }
    const isArrow = event.key === "ArrowRight" || event.key === "ArrowLeft";
    if (jobs.among.length === 0 || !isArrow || !event.altKey) return;
    if (event.ctrlKey || event.shiftKey || event.metaKey) return;
    // At the ends too, because the browser would leave the page.
    event.preventDefault();
    const way = event.key === "ArrowRight" ? 1 : -1;
    if (jobs.neighbor(way) !== undefined) go(way);
  }

  function show(next: PaperName): void {
    paper = next;
    side = "paper";
    if (next === "letter") hasLetter = true;
    if (next === "form") hasForm = true;
    if (next === "notes") hasNotes = true;
  }

  onDestroy(() => {
    letter.close();
    form.close();
    journal.close();
    sent.close();
  });

  /** Shows a requirement of a line. A narrow window goes to the job for it. */
  async function onrequirement(id: string): Promise<void> {
    links.pick("requirement", id);
    side = "job";
    await tick();
    posting?.focus(id);
  }

  /** What decides all of them, besides the job. */
  const looks = $derived({
    profile: profile.view,
    design: preferences.design,
    paper: preferences.paper,
  });

  // Its CV, its letter and its answers are the ones of that day, and not what the app would make now.
  $effect(() => {
    const { id } = job;
    if (!isSent) {
      untrack(() => {
        sent.close();
      });
      return;
    }
    untrack(() => {
      letter.close();
      form.close();
      void sent.show(id);
    });
  });

  $effect(() => {
    if (!isSent) void cv.show({ job, ...looks });
  });

  // The same things decide the letter, when the person looks at it.
  $effect(() => {
    const { id } = job;
    if (hasLetter && !isSent && looks.profile) untrack(() => void letter.show(id));
  });

  $effect(() => {
    const { id } = job;
    if (hasNotes) untrack(() => void journal.show(id));
  });

  // A letter that changed is an answer too, so the questions are read each time that the person comes back to them. The
  // extension of the browser changes them as well.
  $effect(() => {
    const { id } = job;
    if (jobs.visits >= 0 && paper === "form" && !isSent && looks.profile) untrack(() => void form.show(id));
  });

  const standing = $derived(job.state);

  // The files come after the questions, because the app can have to make them. An undo can make them old.
  $effect(() => {
    if (paper === "form" && !isSent && standing !== "preparing" && form.steps.turn >= 0)
      untrack(() => void form.readFiles());
  });

  /** The questions make place for what was sent, so the keyboard goes there. */
  async function onsent(): Promise<void> {
    await tick();
    if (document.activeElement === document.body) sentBar?.focus();
  }
</script>

<svelte:window {onkeydown} />

{#snippet trouble(isThere: boolean, text: string, again: () => void)}
  <div role="alert">
    {#if isThere}
      <div class="flex flex-wrap items-center gap-2 border-t border-rule px-8 py-2">
        <span class="text-caution"><Icon name="caution" /></span>
        <p class="max-w-prose">{text}</p>
        <Button onclick={again}>{words.t.steps.again}</Button>
      </div>
    {/if}
  </div>
{/snippet}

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
  {#if side === "paper"}
    <!-- The heading of the job is behind the document in a narrow window. -->
    <h1 tabindex="-1" class="sr-only min-[75rem]:hidden">{job.about.title || job.opening}</h1>
  {/if}
  <div class="flex flex-wrap items-center gap-1 px-5 py-2">
    <Button
      kind="quiet"
      onclick={() => {
        jobs.close();
      }}
    >
      {back}
    </Button>
    {#if jobs.among.length > 0}
      <div role="group" aria-label={t.review.label} class="flex items-center gap-1">
        <IconButton
          label={t.review.previous}
          icon="left"
          disabled={jobs.neighbor(-1) === undefined}
          onclick={() => {
            go(-1);
          }}
        />
        <span class="text-text-2 tabular-nums">
          {jobs.among.indexOf(job.id) + 1}
          {t.review.of}
          {jobs.among.length}
        </span>
        <IconButton
          label={t.review.next}
          icon="right"
          disabled={jobs.neighbor(1) === undefined}
          onclick={() => {
            go(1);
          }}
        />
      </div>
    {/if}
    <StepButtons />
    <LifeMenu row={job} />
    <div role="group" aria-label={t.sides.label} class="ml-auto flex flex-wrap gap-2 min-[75rem]:hidden">
      {@render choice(t.sides.job, side === "job", () => (side = "job"))}
      {@render papers(side === "paper")}
    </div>
  </div>
  {@render trouble(cv.hasFailed && !isSent, cv.view ? t.old : t.undrawn, () => void cv.again())}
  {@render trouble(letter.isUnread, t.letter.unread, () => void letter.show(job.id))}
  {@render trouble(form.isUnread, t.form.unread, () => void form.show(job.id))}
  {@render trouble(journal.isUnread, t.notes.unread, () => void journal.show(job.id))}
  {@render trouble(sent.isUnread, t.sent.unread, () => void sent.show(job.id))}
  <!-- In a narrow window both sides are in the same place, so each one keeps where it was. -->
  <div
    class="grid min-h-0 flex-1 grid-cols-1 grid-rows-1 min-[75rem]:grid-cols-[minmax(0,1fr)_clamp(26rem,40%,42rem)]"
  >
    <div class={["col-start-1 row-start-1 min-h-0 min-w-0", side === "paper" && "max-[75rem]:invisible"]}>
      <Posting bind:this={posting} {job} {links} view={shown} />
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
      <!-- These are in the same place too. -->
      <div class="grid min-h-0 flex-1 grid-cols-1 grid-rows-1">
        {#if hasNotes}
          <div class={["col-start-1 row-start-1 min-h-0 min-w-0", paper !== "notes" && "invisible"]}>
            {#if journal.view}
              <NotesSheet {job} view={journal.view} />
            {/if}
          </div>
        {/if}
        {#if isSent}
          {#if sent.view}
            {#each SENT_PAPERS as one (one)}
              <div class={["col-start-1 row-start-1 min-h-0 min-w-0", paper !== one && "invisible"]}>
                <SentSheet view={sent.view} paper={one} language={job.about.language} />
              </div>
            {/each}
          {/if}
        {:else}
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
          {#if hasForm}
            <div class={["col-start-1 row-start-1 min-h-0 min-w-0", paper !== "form" && "invisible"]}>
              {#if form.view}
                <FormSheet
                  {job}
                  view={form.view}
                  onletter={() => {
                    show("letter");
                  }}
                />
              {/if}
            </div>
          {/if}
        {/if}
      </div>
    </div>
  </div>
  {#if job.sent !== null}
    <SentBar
      bind:this={sentBar}
      {job}
      on={job.sent}
      view={sent.view}
      onnext={() => {
        go(1);
      }}
    />
  {:else if paper === "form"}
    {#if form.view}
      <FormBar
        {job}
        view={form.view}
        onsent={() => void onsent()}
        onnext={() => {
          go(1);
        }}
      />
    {/if}
  {:else if paper === "letter"}
    {#if letter.view}<LetterBar job={job.id} view={letter.view} />{/if}
  {:else if paper === "cv" && cv.view}
    <JobBar paper={{ job: job.id, is: "cv" }} revision={cv.view.revision} />
  {/if}
</div>
