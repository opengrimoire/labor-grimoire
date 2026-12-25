<script lang="ts">
  import { tick } from "svelte";
  import type { CvView, JobChange, JobView, NewAnswer } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Dot from "$lib/ui/Dot.svelte";
  import { move } from "$lib/ui/options";
  import JobHeader from "./JobHeader.svelte";
  import type { Links } from "./links.svelte";
  import { settle } from "./margin";
  import { linesOf, selectedPart, type Part } from "./posting";
  import RequirementNote from "./RequirementNote.svelte";
  import { reveal } from "./reveal";
  import { SHAPES, standingText } from "./standing";
  import { jobs } from "./store.svelte";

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

  /** The first words of a requirement. */
  function wordsOf(id: string): HTMLElement | undefined {
    const all = text?.querySelectorAll<HTMLElement>("[data-words]") ?? [];
    return [...all].find(({ dataset }) => dataset["words"]?.split(" ").includes(id));
  }

  /** Gives the keyboard to the note of a requirement. */
  export function focus(id: string): void {
    const notes = [...(text?.querySelectorAll<HTMLElement>("[data-note]") ?? [])];
    const note = notes.find(({ dataset }) => dataset["note"] === id);
    note?.querySelector<HTMLElement>("[aria-pressed]")?.focus({ preventScroll: true });
  }

  /** Puts each note at the height of its words. Where the notes stand under their line, their top has no effect. */
  function place(): void {
    if (!text || lines.length === 0) return;
    const notes = [...text.querySelectorAll<HTMLElement>("[data-note]")];
    const level = notes.findIndex(({ dataset }) => links.isPicked("requirement", dataset["note"] ?? ""));
    const tops = settle(
      notes.map((note) => ({
        at: wordsOf(note.dataset["note"] ?? "")?.offsetTop ?? 0,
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

  /** A line of the CV can point to words that are out of view. */
  $effect(() => {
    const [first] = links.requirements;
    const found = first === undefined ? undefined : wordsOf(first);
    if (found && area) reveal(found, area);
  });

  /** Words can belong to several requirements. Each press goes to the next one. */
  function open(ids: readonly string[]): void {
    if (getSelection()?.isCollapsed === false) return;
    const counted = ids.filter((id) => requirements.get(id)?.relevant);
    // The one that begins last is the most precise.
    const order = (counted.length > 0 ? counted : ids).toReversed();
    const now = order.findIndex((id) => links.isPicked("requirement", id));
    const next = order[now + 1];
    if (next === undefined) links.clear();
    else links.pick("requirement", next);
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

<div bind:this={area} class="@container h-full overflow-auto" data-posting>
  <div class="relative min-h-full pb-12 [--margin:0rem] @min-[38rem]:[--margin:14rem]">
    <!-- The margin has the color of the frame along the whole page. -->
    <div
      class="absolute inset-y-0 right-0 hidden w-(--margin) border-l border-rule bg-frame @min-[38rem]:block"
    ></div>
    <div class="relative mr-(--margin) max-w-prose px-8 pt-2">
      <JobHeader {job} />
      {#if conditions.length > 0 && view}
        <section aria-label={t.conditions} class="pt-4">
          <h2 class="font-semibold">{t.conditions}</h2>
          <ul>
            {#each conditions as { id, condition, text: said } (id)}
              {const answers = $derived(links.answersOf(id))}
              {#if answers && condition}
                <li>
                  <button
                    type="button"
                    aria-pressed={links.requirements.has(id)}
                    class={[
                      "-ml-2.5 flex min-h-6 w-[calc(100%+0.625rem)] items-baseline gap-2 border-l-2 py-0.5 pl-2 text-left hover:bg-hover",
                      links.requirements.has(id) ? "border-pencil" : "border-transparent",
                    ]}
                    onclick={() => {
                      links.toggle("requirement", id);
                    }}
                  >
                    <span class="inline-flex w-28 shrink-0 gap-1.5 text-note text-pencil">
                      <Dot shape={SHAPES[answers.standing]} />{standingText(t.standing, answers)}
                    </span>
                    <span class="line-clamp-2 min-w-0 flex-1 wrap-anywhere">
                      <span class="text-text-2">{t.kinds[condition]}:</span>
                      {said}
                    </span>
                  </button>
                </li>
              {/if}
            {/each}
          </ul>
        </section>
      {/if}
      <hr class="mt-4 border-rule" />
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      bind:this={text}
      {@attach measured}
      role="group"
      aria-label={t.text}
      lang={job.about.language}
      class="relative mt-4"
      {onkeydown}
    >
      {#each lines as line (line.start)}
        <p
          data-start={line.start}
          class="mr-(--margin) min-h-5 max-w-prose px-8 wrap-anywhere whitespace-pre-wrap"
        >
          {#each line.spans as { text: said, requirements: ids }, at (at)}
            {#if ids.length === 0}{said}{:else}
              {const isMarked = $derived(ids.some((id) => links.requirements.has(id)))}
              {const counts = $derived(ids.some((id) => requirements.get(id)?.relevant))}
              <!-- The keyboard reaches the same thing in its note. -->
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span
                data-words={ids.join(" ")}
                class={[
                  "cursor-pointer underline-offset-3",
                  isMarked
                    ? "bg-pencil-soft underline decoration-pencil decoration-2"
                    : counts && "underline decoration-rule-strong decoration-1 hover:decoration-pencil",
                ]}
                onclick={() => {
                  open(ids);
                }}
              >
                {said}
              </span>{/if}
          {/each}
        </p>
        {#each line.begins as id (id)}
          {const requirement = $derived(requirements.get(id))}
          {#if view && requirement && (!requirement.relevant || links.answersOf(id))}
            <div
              {@attach measured}
              data-note={id}
              lang={words.language}
              class="px-8 py-1 select-none @min-[38rem]:absolute @min-[38rem]:right-0 @min-[38rem]:w-(--margin) @min-[38rem]:px-3 @min-[38rem]:py-0"
            >
              <RequirementNote
                {requirement}
                {links}
                {view}
                change={(changes: readonly JobChange[]) => jobs.change(job.id, changes)}
                answer={(answer: NewAnswer) => jobs.answer(job.id, answer)}
              />
            </div>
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
