<script lang="ts">
  import type { HelpMark, Language, NewTruth } from "$lib/backend";
  import AnswerField from "$lib/jobs/AnswerField.svelte";
  import { AnswerDraft } from "$lib/jobs/drafts.svelte";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Note, { type NoteAction } from "$lib/ui/Note.svelte";
  import { wordsGone } from "./diff";
  import { entriesOf, entryOf, wordsOf } from "./evidence";
  import { help, type Offer } from "./help.svelte";

  interface Props {
    offer: Offer;
    /** Language of the proposed text. */
    lang: Language;
    /** What the proposal is about is marked on the page now. */
    selected?: boolean;
    onselect?: () => void;
  }

  const { offer, lang, selected = false, onselect }: Props = $props();
  const t = $derived(words.t.help);
  const { spot } = $derived(offer);
  /** The person can change a text that the app will write. The words of a posting stay as they are. */
  const isWritten = $derived(spot.kind === "fact" || spot.kind === "letter" || spot.kind === "answer");
  /** A consent or the private life of a person does not become a fact, so the person can only remove it. */
  const personal = $derived(offer.marks.filter(({ kind }) => kind === "personal"));
  const others = $derived(offer.marks.filter(({ kind }) => kind !== "personal"));
  const known = $derived(profile.view?.dossier.profile);

  /** The marked words, each one once. */
  function wordsAt(marks: readonly HelpMark[]): string[] {
    return [...new Set(marks.map(({ start, end }) => offer.text.slice(start, end).trim()))];
  }
  /** A line of the profile shows its own words already. */
  const cited = $derived(
    known && spot.kind !== "fact" ? offer.facts.map((id) => wordsOf(known, id, lang)).filter(Boolean) : [],
  );

  function affirm(): void {
    const draft = new AnswerDraft(null);
    draft.text = offer.text;
    // A sentence is seldom a skill, so a job stands there first. The person can choose another place.
    const entry = known
      ? ((spot.kind === "fact" ? entryOf(known, spot.id) : undefined) ?? entriesOf(known, lang)[0]?.id)
      : undefined;
    if (entry !== undefined) draft.where = `entry:${entry}`;
    offer.truth = draft;
  }

  const actions = $derived.by((): NoteAction[] => {
    if (offer.truth) return [];
    const leave = {
      label: t.leave,
      onselect: () => {
        help.leave([offer]);
      },
    };
    if (personal.length > 0) return [leave];
    return offer.marks.length > 0
      ? [{ label: t.isTrue, onselect: affirm }, leave]
      : [{ label: t.use, onselect: () => void help.use(offer) }, leave];
  });
</script>

{#snippet details()}
  <div class="grid grid-cols-1 gap-1 py-1">
    {#if offer.before !== ""}
      <p class="wrap-anywhere text-text-2" {lang}>
        <span class="sr-only">
          {t.before}:
        </span>{#each wordsGone(offer.before, offer.text) as part, at (at)}{#if part.isMarked}<del>
              {part.text}
            </del>{:else}{part.text}{/if}{/each}
      </p>
    {/if}
    {#if isWritten}
      <div class="text-base">
        <Ink
          label={t.proposed}
          text={offer.text}
          {lang}
          spots={offer.marks}
          multiline={spot.kind === "answer"}
          write={(text: string) => help.write(offer, text)}
        />
      </div>
    {:else if spot.kind === "requirement"}
      <p class="text-base wrap-anywhere" {lang}>{offer.text}</p>
    {:else if spot.kind === "cv"}
      <dl class="flex flex-wrap gap-x-4">
        {#each ["entries", "facts", "unplaced"] as const as name (name)}
          <div class="flex gap-1">
            <dt class="text-text-2">{t.counts[name]}</dt>
            <dd class="tabular-nums">{spot[name]}</dd>
          </div>
        {/each}
      </dl>
    {/if}
    {#each [{ label: t.unknown, marks: others }, { label: t.onlyYou, marks: personal }] as group (group.label)}
      {#if group.marks.length > 0}
        <p class="wrap-anywhere text-pencil">
          {group.label}
          {#each wordsAt(group.marks) as one, at (one)}{at > 0 ? ", " : ""}<q>{one}</q>{/each}
        </p>
      {/if}
    {/each}
    {#if cited.length > 0}
      <div class="text-text-2">
        <p>{t.from}</p>
        <ul class="list-disc pl-4">
          {#each cited as one, at (at)}<li class="wrap-anywhere" {lang}>{one}</li>{/each}
        </ul>
      </div>
    {/if}
    {#if offer.truth}
      <AnswerField
        draft={offer.truth}
        things={known ? entriesOf(known, lang) : []}
        language={lang}
        onadd={(truth: NewTruth) => help.affirm(offer, truth)}
        onclose={() => {
          offer.truth = undefined;
        }}
      />
    {/if}
    <p role="alert" class="empty:hidden">{offer.trouble ? t.problems[offer.trouble] : ""}</p>
  </div>
{/snippet}

<div data-offer={spot.kind}>
  <Note {selected} {details} {actions} {...onselect && { onselect }}>
    {#if spot.kind === "requirement"}
      {t.requirement[spot.required ? "required" : "wanted"]}
    {:else}
      {spot.kind === "cv" ? t.cv : t.proposal}
    {/if}
  </Note>
</div>
