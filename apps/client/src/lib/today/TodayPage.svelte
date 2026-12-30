<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import type { JobRow, Reply, Waiting } from "$lib/backend";
  import { showDay } from "$lib/jobs/days";
  import FieldRow from "$lib/jobs/FieldRow.svelte";
  import JobNames from "$lib/jobs/JobNames.svelte";
  import LifeMenu from "$lib/jobs/LifeMenu.svelte";
  import { titleOf } from "$lib/jobs/names";
  import OpenedJob from "$lib/jobs/OpenedJob.svelte";
  import { jobs, type Opening } from "$lib/jobs/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Page from "$lib/shell/Page.svelte";
  import { shell } from "$lib/shell/shell.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Notice from "$lib/ui/Notice.svelte";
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
    if (document.activeElement !== document.body) return;
    if (row) row.focus();
    else shell.focusTitle();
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
    if (hadFocus && document.activeElement === document.body) shell.focusTitle();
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
  <section aria-label={title}>
    <div class="flex min-h-row items-center justify-between gap-4 px-5">
      <h2 class="text-control font-medium text-text-2">{title}</h2>
      {@render action?.()}
    </div>
    {@render content()}
  </section>
{/snippet}

{#snippet list(ids: readonly string[], onopen: (id: string) => void, beside?: Snippet<[JobRow]>)}
  <ul class="border-b border-rule/50">
    {#each ids as id (id)}
      {const row = $derived(jobs.row(id))}
      {#if row}
        <li class="flex flex-wrap items-center gap-x-4 border-t border-rule/50 pr-5 hover:bg-text/4">
          <button
            type="button"
            data-job={id}
            class="flex min-h-row min-w-48 flex-1 flex-wrap items-baseline gap-x-3 py-1.5 pl-5 text-left -outline-offset-2"
            onclick={() => {
              onopen(id);
            }}
            onauxclick={(event) => {
              if (event.button === 1) shell.addBehind(id);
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
  <ul class="grid max-w-[52rem] gap-3 px-2.5 pt-1">
    {#each today.questions as { id, waiting } (id)}
      <li>
        <FieldRow
          field={waiting.field}
          lang={waiting.language}
          turn={today.steps.turn}
          onreply={(reply: Reply) => today.reply(waiting, reply)}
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
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 py-1 max-md:pl-5">
      {#if row.failed}<Notice small>{words.t.jobs.form.failures[row.failed]}</Notice>{/if}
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
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 py-1 max-md:pl-5">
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
  <Page title={words.t.navigation.today} wide>
    <div bind:this={page} class="grid content-start gap-6 pt-1 pb-10">
      <div role="alert" class="px-5 empty:hidden">
        {#if today.isUnread}
          <Notice>
            {t.unread}
            {#snippet actions()}
              <Button onclick={() => void today.load()}>{words.t.steps.again}</Button>
            {/snippet}
          </Notice>
        {/if}
      </div>
      {#if view}
        {#if today.questions.length > 0}{@render part(t.questions, questions)}{/if}
        {#if view.letters.length > 0}{@render part(t.letters, letters)}{/if}
        {#if view.failed.length > 0}{@render part(t.failed, failed)}{/if}
        {#if view.ready.length > 0}{@render part(t.ready, ready, start)}{/if}
        {#if view.again.length > 0}{@render part(t.again, again)}{/if}
        {#if isEmpty && !today.isUnread}<p class="px-5 text-text-2">{t.nothing}</p>{/if}
      {/if}
    </div>
  </Page>
{/if}
