<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Matter, Note as Found } from "$lib/backend";
  import { help } from "$lib/help/help.svelte";
  import HelpNote from "$lib/help/HelpNote.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Note, { type NoteAction } from "$lib/ui/Note.svelte";
  import type { Open } from "./original.svelte";
  import Question from "./Question.svelte";
  import { keyOf, type Drafts, type Sheet } from "./sheet.svelte";

  interface Props {
    sheet: Sheet;
    children: Snippet;
    /** What the margin says beside this part of the page. */
    notes?: readonly Found[];
    drafts?: Drafts | undefined;
    /** What a file says about this part, and the profile does not. */
    questions?: readonly Open<Exclude<Matter, { readonly kind: "unplaced" }>>[];
    /** The entry whose two names may be the other way around. */
    unsure?: string | undefined;
    /** The facts or introductions of this part, for the proposals about them. */
    ids?: readonly string[];
  }

  const { sheet, children, notes = [], drafts, questions = [], unsure, ids = [] }: Props = $props();
  const t = $derived(words.t.profile);
  const offers = $derived(
    help.of("translate").filter(({ spot }) => spot.kind === "fact" && ids.includes(spot.id)),
  );

  function textOf(note: Found): string {
    if (note.says !== "no_words") return t.notes[note.says];
    return note.of.length === 1 ? t.notes.oneWithout[note.language] : t.notes.someWithout[note.language];
  }

  function originOf(origin: Drafts["origin"]): string {
    if (origin.from !== "file") return t.notes.draft;
    return origin.name === "" ? t.notes.pasted : `${t.notes.from} ${origin.name}`;
  }

  async function swap(entries: readonly string[]): Promise<void> {
    await sheet.original.swap(entries);
    await sheet.keepFocus();
  }

  /** The first of several entries can swap the names of all. */
  function swaps(id: string): NoteAction[] {
    const { unsure: all } = sheet;
    return [
      {
        label: sheet.original.hasTwoNames(id) ? t.notes.swap : t.notes.moveName,
        onselect: () => void swap([id]),
      },
      ...(all.length > 1 && all[0] === id
        ? [{ label: t.notes.swapAll, onselect: () => void swap(all) }]
        : []),
    ];
  }

  function actionsOf(note: Found): NoteAction[] {
    if (note.says === "no_words") {
      const { language, of } = note;
      const [first] = of;
      if (first === undefined) return [];
      return [
        { label: t.notes.writeWords[language], onselect: () => void sheet.writeMissing(first, language) },
      ];
    }
    if (note.says === "looks_like") {
      return [{ label: t.notes.removeOne, onselect: () => void sheet.remove(note.about) }];
    }
    return [{ label: t.notes.writeDates, onselect: () => (sheet.dated = note.about) }];
  }

  const pointsAtWords = (note: Found): boolean => note.says === "no_words" || note.says === "looks_like";
  const toggle = (key: string): void => {
    sheet.selected = sheet.selected === key ? undefined : key;
  };
</script>

<!-- One part of the page, with its notes beside it. In a narrow page they stand below it. -->
<div class="grid @min-[44rem]:grid-cols-[minmax(0,var(--paper))_minmax(16rem,1fr)]">
  <div data-cell class="@container/cell min-w-0 pr-4 pl-10 @min-[44rem]:pr-8 @min-[44rem]:pl-12">
    {@render children()}
  </div>
  {#if drafts || unsure !== undefined || questions.length > 0 || notes.length > 0 || offers.length > 0}
    <div class="grid content-start gap-2 pt-0.5 pr-4 pb-2 pl-10 @min-[44rem]:max-w-72 @min-[44rem]:pl-3">
      {#if drafts}
        <Note actions={[{ label: t.confirm, onselect: () => void sheet.confirmDrafts(drafts.ids) }]}>
          <span class="wrap-anywhere">
            {originOf(drafts.origin)}
          </span>
        </Note>
      {/if}
      {#if unsure !== undefined}
        <Note actions={swaps(unsure)}>
          {sheet.original.hasTwoNames(unsure) ? t.notes.swapped : t.notes.misplaced}
        </Note>
      {/if}
      {#each offers as offer (offer.place)}
        {#if offer.spot.kind === "fact"}<HelpNote {offer} lang={offer.spot.language} />{/if}
      {/each}
      {#each questions as question (question.key)}<Question {sheet} {question} />{/each}
      {#each notes as note (keyOf(note))}
        {const key = $derived(keyOf(note))}
        {#if pointsAtWords(note)}
          <Note
            actions={actionsOf(note)}
            selected={sheet.selected === key}
            onselect={() => {
              toggle(key);
            }}
          >
            {textOf(note)}
          </Note>
        {:else}
          <Note actions={actionsOf(note)}>{textOf(note)}</Note>
        {/if}
      {/each}
    </div>
  {/if}
</div>
