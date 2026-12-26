<script lang="ts">
  import { tick } from "svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import type { LetterChange, LetterFact, LetterPart, LetterView } from "$lib/backend";
  import { help } from "$lib/help/help.svelte";
  import HelpNote from "$lib/help/HelpNote.svelte";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Note from "$lib/ui/Note.svelte";
  import { actionsOf, signsWithName, type PartAction } from "./letter";
  import { letter } from "./letter.svelte";
  import Offers from "./Offers.svelte";

  interface Props {
    /** The job of the letter. */
    job: string;
    view: LetterView;
  }

  const { job, view }: Props = $props();
  const t = $derived(words.t.jobs.letter);

  let page = $state<HTMLElement>();
  const name = $derived(profile.view?.dossier.profile.person.name ?? "");
  const offers = $derived(help.of("letter", job));

  /** The facts stand under the line that introduces them. */
  const above = $derived(view.parts.filter(({ place }) => !isBelowFacts(place)));
  const below = $derived(view.parts.filter(({ place }) => isBelowFacts(place)));

  function isBelowFacts(place: LetterPart["place"]): boolean {
    return place === "why" || place === "closing" || place === "farewell";
  }

  const write = (place: LetterPart["place"], text: string, step: string): Promise<boolean> =>
    letter.change(job, { change: "write", place, text }, step);

  /** What the person pressed can go away with the change, and then the keyboard goes on in the page. */
  async function change(next: LetterChange): Promise<void> {
    await letter.change(job, next);
    await tick();
    if (document.activeElement === document.body) page?.focus({ preventScroll: true });
  }

  const CHANGES: Record<PartAction, "keep" | "reset"> = { keep: "keep", usual: "reset", remove: "reset" };

  function next(place: LetterPart["place"]): void {
    const at = view.parts.findIndex((part) => part.place === place);
    const after = view.parts[at + 1];
    if (after) page?.querySelector<HTMLElement>(`[data-ink="${after.place}"]`)?.focus();
  }

  function troubleOf({ trouble }: LetterPart | LetterFact): string {
    if (trouble === null) return "";
    return trouble === "signs" ? t.signs : t.foreign[view.language];
  }
</script>

{#snippet parts(all: readonly LetterPart[])}
  {#each all as part (part.place)}
    {const actions = $derived(actionsOf(part))}
    {const trouble = $derived(troubleOf(part))}
    {const offer = $derived(offers.find(({ spot }) => spot.kind === "letter" && spot.place === part.place))}
    <div class="flex items-start gap-1 pb-3">
      <div class="min-w-0 flex-1">
        <Ink
          name={part.place}
          label={t.parts[part.place]}
          text={part.text}
          placeholder={t.hints[part.place]}
          lang={part.language}
          turn={letter.steps.turn}
          write={(text: string, step: string) => write(part.place, text, step)}
          onenter={() => {
            next(part.place);
          }}
        />
        {#if part.place === "why" && part.text === ""}<Note>{t.onlyYou}</Note>{/if}
        {#if trouble !== ""}<Note>{trouble}</Note>{/if}
        {#if offer}<HelpNote {offer} lang={view.language} />{/if}
        {#if part.place === "farewell" && signsWithName(view, name)}<p class="wrap-anywhere">{name}</p>{/if}
      </div>
      <!-- The place stays when there is nothing to do, so the text does not move while the person writes. -->
      <div class="h-5 w-6 shrink-0 pointer-coarse:w-control">
        {#if actions.length > 0}
          <Menu
            label="{t.options}, {t.parts[part.place]}"
            icon="more"
            items={actions.map((action) => ({
              label: t.actions[action],
              onselect: () => void change({ change: CHANGES[action], place: part.place }),
            }))}
          />
        {/if}
      </div>
    </div>
  {/each}
{/snippet}

<div class="flex h-full min-h-0 flex-col bg-frame">
  <div
    class="flex min-h-control flex-wrap items-center gap-x-2 border-b border-rule px-6 py-1 max-[75rem]:pl-8"
  >
    <p class="min-w-0 flex-1">{t.form[view.form]}</p>
    {#if preferences.help}
      <Button kind="quiet" onclick={() => void help.ask({ task: "letter", job }, words.language)}>
        {words.t.help.ask.letter}
      </Button>
    {/if}
    {#if view.is_begun}
      <Button kind="quiet" onclick={() => void change({ change: "discard" })}>{t.discard}</Button>
    {/if}
  </div>
  <div class="min-h-0 flex-1 overflow-auto p-6">
    <div class="mx-auto max-w-[50rem]">
      <div
        bind:this={page}
        role="group"
        aria-label={t.label}
        tabindex="-1"
        data-letter
        class="border border-rule bg-surface pt-8 pr-4 pb-6 pl-8 -outline-offset-2"
      >
        {@render parts(above)}
        {#if view.facts.length > 0}
          <ul aria-label={t.facts} class="pb-3">
            {#each view.facts as fact (fact.id)}
              {const trouble = $derived(troubleOf(fact))}
              <li class="flex items-start gap-1">
                <div class="min-w-0 flex-1 pl-4">
                  <p
                    lang={fact.language}
                    class="wrap-anywhere before:-ml-4 before:inline-block before:w-4 before:content-['•']"
                  >
                    {fact.text}
                  </p>
                  {#if trouble !== ""}<Note>{trouble}</Note>{/if}
                </div>
                <IconButton
                  label="{t.dropFact}: {fact.text}"
                  icon="close"
                  small
                  onclick={() => void change({ change: "drop_fact", id: fact.id })}
                />
              </li>
            {/each}
          </ul>
        {/if}
        {@render parts(below)}
      </div>
      <p class="pt-2 text-text-2">{t.words}: {view.words}. {t.length}</p>
      <Offers
        label={t.moreFacts}
        offers={view.more_facts.map(({ id, text, language }) => ({ id, text, lang: language, about: "" }))}
        action={t.add}
        ontake={(id: string) => void change({ change: "add_fact", id })}
      />
      <Offers
        label={t.paragraphs}
        offers={view.paragraphs.map(({ id, place, text }) => ({
          id,
          text,
          lang: view.language,
          about: t.parts[place],
        }))}
        action={t.take}
        ontake={(id: string) => void change({ change: "take", id })}
      />
    </div>
  </div>
</div>
