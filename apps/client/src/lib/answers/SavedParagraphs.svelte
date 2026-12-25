<script lang="ts">
  import { tick } from "svelte";
  import { KEPT_PLACES, LANGUAGES, type KeptPlace, type Language, type Paragraph } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";
  import { library } from "./library.svelte";

  const t = $derived(words.t.jobs.letter.saved);
  const paragraphs = $derived(library.view?.paragraphs ?? []);

  let root = $state<HTMLElement>();
  /** A new paragraph, until the person saves it. */
  let draft = $state<{ readonly place: KeptPlace; text: string }>();
  /** The person writes a paragraph in one more language. */
  let added = $state.raw<{ readonly id: string; readonly language: Language }>();

  const nameOf = (id: string, language: Language): string => `paragraph-${id}-${language}`;
  const placeOf = ({ place }: Paragraph): string =>
    place === "closing" ? t.places.closing : t.places.opening;

  function shown(paragraph: Paragraph): readonly Language[] {
    return LANGUAGES.filter(
      (language) =>
        paragraph.words[language] !== undefined ||
        (added?.id === paragraph.id && added.language === language),
    );
  }

  async function write(id: string, language: Language): Promise<void> {
    added = { id, language };
    await tick();
    root?.querySelector<HTMLElement>(`[data-ink="${nameOf(id, language)}"]`)?.focus();
  }

  function itemsOf(paragraph: Paragraph): MenuItem[] {
    const { id } = paragraph;
    const others = LANGUAGES.filter((language) => !shown(paragraph).includes(language));
    return [
      ...others.map((language) => ({
        label: words.t.profile.notes.writeWords[language],
        onselect: () => void write(id, language),
      })),
      { label: t.remove, onselect: () => void library.change({ change: "remove", id }) },
    ];
  }

  async function open(place: KeptPlace): Promise<void> {
    draft = { place, text: "" };
    await tick();
    root?.querySelector<HTMLElement>("[data-draft] textarea")?.focus();
  }

  async function save(): Promise<void> {
    if (!draft || draft.text.trim() === "") return;
    const { place, text } = draft;
    const change = { change: "add_paragraph", place, language: words.language, text } as const;
    if (await library.change(change)) draft = undefined;
  }
</script>

<!-- The keys of the profile page move between its own lines. -->
<div bind:this={root} data-question>
  <ul aria-label={t.title}>
    {#each paragraphs as paragraph (paragraph.id)}
      <li class="flex items-start gap-2 pb-2 pl-2.5">
        <div class="min-w-0 flex-1">
          <p class="text-note text-text-2">{placeOf(paragraph)}</p>
          {#each shown(paragraph) as language (language)}
            <div class={language === words.language ? "" : "text-text-2"}>
              <Ink
                name={nameOf(paragraph.id, language)}
                label="{placeOf(paragraph)}, {words.t.profile.pair.languages[language]}"
                text={paragraph.words[language] ?? ""}
                placeholder={words.t.profile.notes.writeWords[language]}
                lang={language}
                removes
                turn={library.steps.turn}
                write={(text: string, step: string) =>
                  library.change({ change: "write_paragraph", id: paragraph.id, language, text }, step)}
              />
            </div>
          {/each}
        </div>
        <Menu label={words.t.jobs.options} icon="more" items={itemsOf(paragraph)} />
      </li>
    {/each}
  </ul>
  {#if draft}
    <div data-draft class="grid max-w-prose gap-2 pl-2.5">
      <TextArea label={t.places[draft.place]} lang={words.language} bind:value={draft.text} />
      <div class="flex gap-1">
        <Button disabled={draft.text.trim() === ""} onclick={() => void save()}>{t.save}</Button>
        <Button kind="quiet" onclick={() => (draft = undefined)}>{t.cancel}</Button>
      </div>
    </div>
  {:else}
    <div class="-ml-0.5 flex flex-wrap gap-x-2">
      {#each KEPT_PLACES as place (place)}
        <Button kind="quiet" onclick={() => void open(place)}>{t.add[place]}</Button>
      {/each}
    </div>
  {/if}
</div>
