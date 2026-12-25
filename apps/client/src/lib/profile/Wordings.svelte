<script lang="ts">
  import type { Language, Words } from "$lib/backend";
  import { words as catalog } from "$lib/texts/index.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import type { Sheet } from "./sheet.svelte";

  interface Props {
    sheet: Sheet;
    /** The thing that has the texts. */
    id: string;
    /** Name of the field, in the first language of the page. */
    name: string;
    label: string;
    /** The texts, or nothing for a new line. */
    texts: Words | undefined;
    /** A document uses the text of the other language when there is none, for example the name of a program. */
    shared?: boolean;
    write: (language: Language, text: string, step: string) => Promise<boolean>;
    /** The person pressed Enter in the field of the first language. The others go to the next one. */
    onenter: () => void;
    onerase?: () => void;
    onleave?: (text: string) => void;
    /** The texts that can be the missing one. */
    choices?: (language: Language) => MenuItem[];
  }

  const {
    sheet,
    id,
    name,
    label,
    texts,
    shared = false,
    write,
    onenter,
    onerase,
    onleave,
    choices,
  }: Props = $props();
  const t = $derived(catalog.t.profile.pair);

  const { pair } = $derived(sheet);
  const columns = $derived(sheet.columns(texts));

  /** The place of a missing text says which one it is, or that a document uses the other one. */
  function placeholderOf(language: Language): string {
    if (!pair.isOpen || !texts) return label;
    const isShared = shared && sheet.wording(texts).text !== "";
    return (isShared ? t.shared : t.none)[language];
  }
</script>

<!-- The places stay the same when the second language appears, so the field with the focus stays too. -->
<div class={pair.isOpen ? "grid min-w-0 basis-full gap-x-6 @min-[28rem]/cell:grid-cols-2" : "contents"}>
  {#each columns as { language, text }, at (at)}
    <div class={pair.isOpen ? ["flex min-w-0 items-start gap-1", at > 0 && "text-text-2"] : "contents"}>
      <Ink
        name={pair.isOpen ? pair.field(name, language) : name}
        label={pair.isOpen ? `${label}, ${t.languages[language]}` : label}
        placeholder={placeholderOf(language)}
        lang={language}
        {text}
        turn={sheet.turn}
        marked={sheet.marks(id)}
        removes
        write={(next: string, step: string) => write(language, next, step)}
        onenter={() => {
          if (at > 0 || pair.only !== undefined) sheet.go(1);
          else onenter();
        }}
        {...onerase && { onerase }}
        {...onleave && { onleave }}
      />
      {#if pair.isOpen && text === "" && texts && choices}
        {const items = $derived(choices(language))}
        {#if items.length > 0}<Menu label={t.choose[language]} icon="down" {items} />{/if}
      {/if}
    </div>
  {/each}
</div>
