<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Note as Found } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Note, { type NoteAction } from "$lib/ui/Note.svelte";
  import { keyOf, type Drafts, type Sheet } from "./sheet.svelte";

  interface Props {
    sheet: Sheet;
    children: Snippet;
    /** What the margin says beside this part of the page. */
    notes?: readonly Found[];
    drafts?: Drafts | undefined;
  }

  const { sheet, children, notes = [], drafts }: Props = $props();
  const t = $derived(words.t.profile);

  function textOf(note: Found): string {
    if (note.says !== "no_words") return t.notes[note.says];
    return note.of.length === 1 ? t.notes.oneWithout[note.language] : t.notes.someWithout[note.language];
  }

  function actionsOf(note: Found): NoteAction[] {
    if (note.says === "no_words") return [];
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
<div class="grid @min-[44rem]:grid-cols-[minmax(0,46rem)_minmax(16rem,1fr)]">
  <div data-cell class="min-w-0 pr-4 pl-10 @min-[44rem]:pr-8 @min-[44rem]:pl-12">{@render children()}</div>
  {#if drafts || notes.length > 0}
    <div class="grid max-w-72 content-start gap-2 pt-0.5 pr-4 pb-2 pl-10 @min-[44rem]:pl-3">
      {#if drafts}
        <Note actions={[{ label: t.confirm, onselect: () => void sheet.confirmDrafts(drafts.ids) }]}>
          <span class="wrap-anywhere">
            {drafts.origin.from === "file" ? `${t.notes.from} ${drafts.origin.name}` : t.notes.draft}
          </span>
        </Note>
      {/if}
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
