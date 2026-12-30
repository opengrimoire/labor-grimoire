<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import type { CvView, JobChange, JobView, NewAnswer } from "$lib/backend";
  import { help, type Offer } from "$lib/help/help.svelte";
  import HelpNote from "$lib/help/HelpNote.svelte";
  import { shell } from "$lib/shell/shell.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Dot from "$lib/ui/Dot.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Note from "$lib/ui/Note.svelte";
  import { move } from "$lib/ui/options";
  import CompanyLines from "./CompanyLines.svelte";
  import JobHeader from "./JobHeader.svelte";
  import type { Links } from "./links.svelte";
  import { settle } from "./margin";
  import { linesOf, nameOf, selectedPart, type Mark, type Part } from "./posting";
  import RequirementNote from "./RequirementNote.svelte";
  import { reveal } from "./reveal";
  import { SHAPES, standingText } from "./standing";
  import { jobs } from "./store.svelte";
  import { isOfScams, reasonOf } from "./warnings";

  interface Props {
    job: JobView;
    links: Links;
    view: CvView | undefined;
  }

  const { job, links, view }: Props = $props();
  const t = $derived(words.t.jobs);
  /** Space between two notes, in pixels. */
  const GAP = 6;

  let area = $state<HTMLElement>();
  let text = $state<HTMLElement>();

  const lines = $derived(linesOf(job.pieces));
  const requirements = $derived(new Map(job.requirements.map((one) => [one.id, one])));
  const conditions = $derived(job.requirements.filter((one) => one.condition !== null && one.relevant));

  const scams = $derived(
    job.warnings.flatMap(({ sign, text: said }) => (isOfScams(sign) ? [{ sign, said }] : [])),
  );
  const offers = $derived(help.of("requirements", job.id));

  /** The proposals whose words begin in a line. */
  function offersIn(at: number): readonly Offer[] {
    const [start, end] = [lines[at]?.start ?? 0, lines[at + 1]?.start ?? Infinity];
    return offers.filter(
      ({ spot }) => spot.kind === "requirement" && spot.start >= start && spot.start < end,
    );
  }

  /** The first words with a mark, by the name of the mark. */
  function wordsOf(name: string): HTMLElement | undefined {
    const all = text?.querySelectorAll<HTMLElement>("[data-words]") ?? [];
    return [...all].find(({ dataset }) => dataset["words"]?.split(" ").includes(name));
  }

  /** The height where a note begins: the one of its words, or of their line while the words have no mark. */
  function topOf({ dataset }: HTMLElement): number {
    const found = wordsOf(dataset["note"] ?? "");
    return (
      (found ?? text?.querySelector<HTMLElement>(`[data-start="${dataset["line"] ?? ""}"]`))?.offsetTop ?? 0
    );
  }

  /** Gives the keyboard to the note of a requirement. */
  export function focus(id: string): void {
    const notes = [...(text?.querySelectorAll<HTMLElement>("[data-note]") ?? [])];
    const note = notes.find(({ dataset }) => dataset["note"] === nameOf({ kind: "requirement", id }));
    note?.querySelector<HTMLElement>("[aria-pressed]")?.focus({ preventScroll: true });
  }

  /** Puts each note at the height of its words. Where the notes stand under their line, their top has no effect. */
  function place(): void {
    if (!text || lines.length === 0) return;
    const notes = [...text.querySelectorAll<HTMLElement>("[data-note]")];
    const { picked } = links;
    const chosen =
      picked && picked.kind !== "line" ? nameOf({ kind: picked.kind, id: picked.id }) : undefined;
    const level = notes.findIndex(({ dataset }) => dataset["note"] === chosen);
    const tops = settle(
      notes.map((note) => ({
        at: topOf(note),
        height: note.offsetHeight,
      })),
      GAP,
      level < 0 ? undefined : level,
    );
    let end = 0;
    for (const [index, note] of notes.entries()) {
      const top = tops[index] ?? 0;
      note.style.top = `${String(top)}px`;
      if (getComputedStyle(note).position === "absolute") end = top + note.offsetHeight;
    }
    text.style.minHeight = `${String(end)}px`;
  }

  const sizes = new ResizeObserver(place);

  function measured(element: HTMLElement): () => void {
    sizes.observe(element);
    return () => {
      sizes.unobserve(element);
      // The others take its space.
      place();
    };
  }

  $effect(() => {
    place();
  });

  /** A line of the CV or the start of the page can point to words that are out of view. */
  $effect(() => {
    const [requirement] = links.requirements;
    const first: Mark | undefined =
      links.picked?.kind === "warning"
        ? { kind: "warning", id: links.picked.id }
        : requirement === undefined
          ? undefined
          : { kind: "requirement", id: requirement };
    const found = first && wordsOf(nameOf(first));
    if (found && area) reveal(found, area);
  });

  /** Whether a mark still says something, because the person did not put it aside. */
  const counts = ({ kind, id }: Mark): boolean =>
    kind === "warning" || requirements.get(id)?.relevant === true;

  /** Words can have several marks. Each press goes to the next one. */
  function open(marks: readonly Mark[]): void {
    if (getSelection()?.isCollapsed === false) return;
    const counted = marks.filter(counts);
    // The one that begins last is the most precise.
    const order = (counted.length > 0 ? counted : marks).toReversed();
    const now = order.findIndex(({ kind, id }) => links.isPicked(kind, id));
    const next = order[now + 1];
    if (next === undefined) links.clear();
    else links.pick(next.kind, next.id);
  }

  /** The selected words, with the place of the button that makes them a requirement. */
  let part = $state.raw<Part & { readonly top: number; readonly left: number }>();

  function readSelection(): void {
    const selection = getSelection();
    part = undefined;
    if (!text || !selection || selection.isCollapsed || selection.rangeCount === 0) return;
    const range = selection.getRangeAt(0);
    const found = selectedPart(range, text);
    const origin = text.getBoundingClientRect();
    // Three presses select to the start of whatever stands after the line, so only what has a width counts.
    const last = [...range.getClientRects()].findLast(
      ({ width, top, bottom }) => width > 0 && top >= origin.top && bottom <= origin.bottom,
    );
    if (!found || !last) return;
    part = { ...found, top: last.bottom - origin.top + 4, left: Math.max(last.left - origin.left, 0) };
  }

  async function mark({ start, end }: Part): Promise<void> {
    const id = crypto.randomUUID();
    getSelection()?.removeAllRanges();
    if (!(await jobs.change(job.id, [{ change: "add_requirement", id, start, end }]))) return;
    await tick();
    // Words that had a mark already keep its name.
    if (requirements.has(id)) links.pick("requirement", id);
  }

  /** The arrows move between the notes. */
  function onkeydown(event: KeyboardEvent): void {
    if (!(event.target instanceof HTMLElement) || !event.target.matches("[data-note] [aria-pressed]")) return;
    const notes = [...(text?.querySelectorAll<HTMLElement>("[data-note] [aria-pressed]") ?? [])];
    const next = move(event.key, notes.indexOf(event.target), notes.length, false);
    if (next === undefined) return;
    event.preventDefault();
    notes[next]?.focus();
  }
</script>

<svelte:document
  onpointerup={readSelection}
  onkeyup={readSelection}
  onselectionchange={() => {
    if (getSelection()?.isCollapsed !== false) part = undefined;
  }}
/>

{#snippet row(mark: Mark, lead: Snippet, label: string, said: string)}
  <li>
    <button
      type="button"
      aria-pressed={links.has(mark)}
      class={[
        "-ml-2.5 flex min-h-6 w-[calc(100%+0.625rem)] items-baseline gap-2 border-l-2 py-0.5 pl-2 text-left hover:bg-hover",
        links.has(mark) ? "border-pencil" : "border-transparent",
      ]}
      onclick={() => {
        links.toggle(mark.kind, mark.id);
      }}
    >
      {@render lead()}
      <span class="line-clamp-2 min-w-0 flex-1 wrap-anywhere">
        <span class="text-text-2">{label}:</span>
        {said}
      </span>
    </button>
  </li>
{/snippet}

{#snippet beside(name: string, line: number, content: Snippet)}
  <div
    {@attach measured}
    data-note={name}
    data-line={line}
    lang={words.language}
    class="px-5 py-1 select-none @min-[38rem]:absolute @min-[38rem]:right-0 @min-[38rem]:w-(--margin) @min-[38rem]:px-3 @min-[38rem]:py-0"
  >
    {@render content()}
  </div>
{/snippet}

<div bind:this={area} {@attach shell.scrolls} class="@container h-full overflow-auto" data-posting>
  <div class="relative min-h-full pb-12 [--margin:0rem] @min-[38rem]:[--margin:14rem]">
    <!-- A line stands beside the margin along the whole page. -->
    <div
      class="absolute inset-y-0 right-0 hidden w-(--margin) border-l border-rule/50 @min-[38rem]:block"
    ></div>
    <div class="relative mr-(--margin) max-w-prose px-5 pt-2">
      <JobHeader {job} />
      <CompanyLines others={job.others} />
      {#if scams.length > 0}
        <section aria-label={t.warnings.title} class="pt-4">
          <h2 class="text-control font-medium text-text-2">{t.warnings.title}</h2>
          <ul>
            {#each scams as { sign, said } (sign)}
              {#snippet lead()}
                <span class="self-center shrink-0 text-text-2"><Icon name="caution" /></span>
              {/snippet}
              {@render row({ kind: "warning", id: sign }, lead, t.warnings.signs[sign], said)}
            {/each}
          </ul>
        </section>
      {/if}
      {#if conditions.length > 0 && view}
        <section aria-label={t.conditions} class="pt-4">
          <h2 class="text-control font-medium text-text-2">{t.conditions}</h2>
          <ul>
            {#each conditions as { id, condition, text: said } (id)}
              {const answers = $derived(links.answersOf(id))}
              {#if answers && condition}
                {#snippet lead()}
                  <span class="inline-flex w-28 shrink-0 gap-1.5 text-note text-pencil">
                    <Dot shape={SHAPES[answers.standing]} />{standingText(t.standing, answers)}
                  </span>
                {/snippet}
                {@render row({ kind: "requirement", id }, lead, t.kinds[condition], said)}
              {/if}
            {/each}
          </ul>
        </section>
      {/if}
      {#if preferences.help && view}
        <div class="-ml-3 pt-3">
          <Button
            kind="quiet"
            onclick={() => void help.ask({ task: "requirements", job: job.id }, words.language)}
          >
            {words.t.help.ask.requirements}
          </Button>
        </div>
      {/if}
      <hr class="mt-4 border-rule/50" />
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      bind:this={text}
      {@attach measured}
      role="group"
      aria-label={t.text}
      data-text
      lang={job.about.language}
      class="relative mt-4"
      {onkeydown}
    >
      {#each lines as line, row (line.start)}
        <p
          data-start={line.start}
          class="mr-(--margin) min-h-5 max-w-prose px-5 wrap-anywhere whitespace-pre-wrap"
        >
          {#each line.spans as { text: said, marks }, at (at)}
            {#if marks.length === 0}{said}{:else}
              {const isMarked = $derived(marks.some((mark) => links.has(mark)))}
              <!-- The keyboard reaches the same thing in its note. -->
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span
                data-words={marks.map(nameOf).join(" ")}
                class={[
                  "cursor-pointer underline-offset-3",
                  isMarked
                    ? "bg-pencil-soft underline decoration-pencil decoration-2"
                    : marks.some(counts) &&
                      "underline decoration-rule-strong decoration-1 hover:decoration-pencil",
                ]}
                onclick={() => {
                  open(marks);
                }}
              >
                {said}
              </span>{/if}
          {/each}
        </p>
        {#each offersIn(row) as offer (offer.place)}
          {#snippet content()}
            <HelpNote {offer} lang={job.about.language} />
          {/snippet}
          {@render beside(offer.place, line.start, content)}
        {/each}
        {#each line.begins as mark (nameOf(mark))}
          {const requirement = $derived(mark.kind === "requirement" ? requirements.get(mark.id) : undefined)}
          {const warning = $derived(
            mark.kind === "warning" ? job.warnings.find(({ sign }) => sign === mark.id) : undefined,
          )}
          {#if warning}
            {#snippet content()}
              <Note
                selected={links.has(mark)}
                onselect={() => {
                  links.toggle(mark.kind, mark.id);
                }}
              >
                {reasonOf(t.warnings, warning.sign, job.region)}
                <span class="sr-only">{warning.text}</span>
              </Note>
            {/snippet}
            {@render beside(nameOf(mark), line.start, content)}
          {:else if view && requirement}
            {#snippet content()}
              <RequirementNote
                {requirement}
                {links}
                {view}
                change={(changes: readonly JobChange[]) => jobs.change(job.id, changes)}
                answer={(answer: NewAnswer) => jobs.answer(job.id, answer)}
              />
            {/snippet}
            {@render beside(nameOf(mark), line.start, content)}
          {/if}
        {/each}
      {/each}
      {#if part}
        {const chosen = $derived(part)}
        <div
          class="absolute z-10 floating p-1"
          style:top="{chosen.top}px"
          style:left="min({chosen.left}px, 100% - 14rem)"
        >
          <Button
            kind="quiet"
            onpointerdown={(event) => {
              // The words stay selected while the button is pressed.
              event.preventDefault();
            }}
            onclick={() => void mark(chosen)}
          >
            {t.mark}
          </Button>
        </div>
      {/if}
    </div>
  </div>
</div>
