<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import StepButtons from "$lib/app/StepButtons.svelte";
  import type { JobRow, Reply, Waiting } from "$lib/backend";
  import { showDay } from "$lib/jobs/days";
  import FieldRow from "$lib/jobs/FieldRow.svelte";
  import JobNames from "$lib/jobs/JobNames.svelte";
  import LifeMenu from "$lib/jobs/LifeMenu.svelte";
  import { titleOf } from "$lib/jobs/names";
  import OpenedJob from "$lib/jobs/OpenedJob.svelte";
  import { jobs, type Opening } from "$lib/jobs/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { today } from "./store.svelte";

  const t = $derived(words.t.today);
  const view = $derived(today.view);
  const isEmpty = $derived(today.count === 0 && today.questions.length === 0);
  let page = $state<HTMLElement>();

  // A job that opens from here covers the page, so the person comes to it again after that.
  $effect(() => {
    if (jobs.opened !== undefined) return undefined;
    untrack(() => void today.enter());
    return () => {
      today.leave();
    };
  });

  /** The job that was open last. The keyboard goes back to its row. */
  let last: string | undefined;

  $effect(() => {
    if (jobs.opened !== undefined) last = jobs.opened;
    if (jobs.opened !== undefined || last === undefined || !page) return;
    const row = page.querySelector<HTMLElement>(`[data-job="${CSS.escape(last)}"]`);
    last = undefined;
    if (document.activeElement === document.body) (row ?? page.querySelector("h1"))?.focus();
  });

  function open(id: string, opening?: Opening): void {
    void jobs.open(id, opening);
  }

  /** Goes through the applications that are ready. */
  function review(first: string | undefined): void {
    if (view && first !== undefined) open(first, { among: view.ready });
  }

  function openLetter({ targets }: Waiting): void {
    if (targets[0]) open(targets[0].job, { paper: "letter" });
  }

  /** Everything that can take a row away. */
  const content = (): unknown => view;
  let hadFocus = false;

  $effect.pre(() => {
    void content();
    hadFocus = page?.contains(document.activeElement) ?? false;
  });

  // What the person pressed can go away with its row, and then the keyboard goes to the top of the page.
  $effect(() => {
    void content();
    if (hadFocus && document.activeElement === document.body) page?.querySelector("h1")?.focus();
  });

  /** Makes the files again. */
  async function prepare(id: string): Promise<void> {
    await jobs.happen([id], { event: "prepare" });
    await today.load();
  }

  async function wroteAgain(id: string): Promise<void> {
    await jobs.remind(id, { remind: "later" });
    await today.load();
  }
</script>

{#snippet part(title: string, content: Snippet, action?: Snippet)}
  <section aria-label={title} class="grid gap-1">
    <div class="flex min-h-control items-center justify-between gap-4">
      <h2 class="text-section font-semibold">{title}</h2>
      {@render action?.()}
    </div>
    {@render content()}
  </section>
{/snippet}

{#snippet list(ids: readonly string[], onopen: (id: string) => void, beside?: Snippet<[JobRow]>)}
  <ul class="border-t border-rule">
    {#each ids as id (id)}
      {const row = $derived(jobs.row(id))}
      {#if row}
        <li class="flex flex-wrap items-center gap-x-4 border-b border-rule">
          <button
            type="button"
            data-job={id}
            class="flex min-h-row min-w-48 flex-1 flex-wrap items-baseline gap-x-3 px-2 py-1.5 text-left -outline-offset-2 hover:bg-hover"
            onclick={() => {
              onopen(id);
            }}
          >
            <span
              lang={row.about.language}
              class={["wrap-anywhere", !row.about.title && "text-text-2 italic"]}
            >
              {titleOf(row)}
            </span>
            <span class="wrap-anywhere text-text-2">{row.about.company}</span>
          </button>
          {@render beside?.(row)}
        </li>
      {/if}
    {/each}
  </ul>
{/snippet}

{#snippet questions()}
  <ul class="-mx-2.5 grid gap-3">
    {#each today.questions as { id, waiting } (id)}
      <li>
        <FieldRow
          field={waiting.field}
          lang={waiting.language}
          turn={today.steps.turn}
          onreply={(reply: Reply) => void today.reply(waiting, reply)}
          onletter={() => {
            openLetter(waiting);
          }}
        >
          {#snippet askers()}
            <div class="px-2.5">
              <JobNames
                label={t.askedBy}
                ids={waiting.targets.map(({ job }) => job)}
                onopen={(job: string) => {
                  open(job, { paper: "form" });
                }}
              />
            </div>
          {/snippet}
        </FieldRow>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet letters()}
  {@render list(view?.letters ?? [], (id) => {
    open(id, { paper: "letter" });
  })}
{/snippet}

{#snippet failed()}
  {#snippet reason(row: JobRow)}
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 pb-1.5 pl-2">
      {#if row.failed}
        <span class="flex gap-1.5 text-note text-text-2">
          <span class="text-caution"><Icon name="caution" /></span>{words.t.jobs.form.failures[row.failed]}
        </span>
      {/if}
      <Button onclick={() => void prepare(row.id)}>{words.t.jobs.life.prepareAgain}</Button>
    </div>
  {/snippet}
  {@render list(
    view?.failed ?? [],
    (id) => {
      open(id);
    },
    reason,
  )}
{/snippet}

{#snippet ready()}
  {@render list(view?.ready ?? [], review)}
{/snippet}

{#snippet again()}
  {#snippet waits(row: JobRow)}
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 py-1 pl-2">
      {#if row.sent}
        <span class="text-note text-text-2">{t.sent} {showDay(row.sent, words.locale)}</span>
      {/if}
      <Button onclick={() => void wroteAgain(row.id)}>{words.t.jobs.life.wroteAgain}</Button>
      <LifeMenu {row} />
    </div>
  {/snippet}
  {@render list(
    view?.again ?? [],
    (id) => {
      open(id);
    },
    waits,
  )}
{/snippet}

{#snippet start()}
  <Button
    kind="main"
    onclick={() => {
      review(view?.ready[0]);
    }}
  >
    {t.review}
  </Button>
{/snippet}

{#if jobs.opened !== undefined}
  <OpenedJob back={words.t.navigation.today} />
{:else}
  <div bind:this={page} class="grid w-full max-w-[52rem] content-start gap-8 p-8">
    <div class="flex items-center gap-1">
      <h1 tabindex="-1" class="mr-3 text-title font-semibold outline-none">{words.t.navigation.today}</h1>
      <StepButtons />
    </div>
    <div role="alert" class="empty:hidden">
      {#if today.isUnread}
        <div class="flex flex-wrap items-center gap-2">
          <span class="text-caution"><Icon name="caution" /></span>
          <p class="max-w-prose">{t.unread}</p>
          <Button onclick={() => void today.load()}>{words.t.steps.again}</Button>
        </div>
      {/if}
    </div>
    {#if view}
      {#if today.questions.length > 0}{@render part(t.questions, questions)}{/if}
      {#if view.letters.length > 0}{@render part(t.letters, letters)}{/if}
      {#if view.failed.length > 0}{@render part(t.failed, failed)}{/if}
      {#if view.ready.length > 0}{@render part(t.ready, ready, start)}{/if}
      {#if view.again.length > 0}{@render part(t.again, again)}{/if}
      {#if isEmpty && !today.isUnread}<p>{t.nothing}</p>{/if}
    {/if}
  </div>
{/if}
