<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Fact, Introduction, Language } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import type { Line, Place, Sheet, WrittenPlace } from "./sheet.svelte";
  import Wordings from "./Wordings.svelte";

  interface Props {
    sheet: Sheet;
    line: Line<Fact | Introduction>;
    /** The list of the line. */
    place: Place;
    /** The person writes the text here. Without it, the text is only shown, except beside its other language. */
    writes?: WrittenPlace;
    placeholder?: string;
    /** What stands after the text. */
    more?: Snippet;
  }

  const { sheet, line, place, writes, placeholder = "", more }: Props = $props();
  const t = $derived(words.t.profile);

  const { pair } = $derived(sheet);
  const { id, thing } = $derived(line);
  const fact = $derived(thing && "kind" in thing ? thing : undefined);
  const isDraft = $derived(thing?.state === "draft");
  /** With only a part of the lines on the page, nobody can see where a line goes. */
  const canMove = $derived(fact !== undefined && pair.only === undefined);
  /** Names that a document uses as they are. */
  const isName = $derived(["skill", "language", "certificate", "license"].includes(place.kind));

  const items = $derived.by((): MenuItem[] => [
    ...(isDraft ? [{ label: t.confirm, onselect: () => void sheet.confirmDrafts([id]) }] : []),
    ...(fact
      ? [{ label: fact.starred ? t.unstar : t.star, onselect: () => void sheet.star(id, !fact.starred) }]
      : []),
    ...(canMove
      ? [
          { label: t.up, onselect: () => void sheet.move(place, id, -1) },
          { label: t.down, onselect: () => void sheet.move(place, id, 1) },
        ]
      : []),
    { label: t.remove, onselect: () => void sheet.remove(id) },
  ]);

  const choices = (language: Language): MenuItem[] =>
    sheet.matches(place, id, language).map((other) => ({
      label: other.words[language] ?? "",
      onselect: () => void sheet.join(id, other.id, pair.field(id, language)),
    }));

  function onkeydown(event: KeyboardEvent): void {
    if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown") || !canMove) return;
    event.preventDefault();
    void sheet.move(place, id, event.key === "ArrowUp" ? -1 : 1);
  }
</script>

<!-- The controls appear beside the line that has the pointer or the focus. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div data-of={id} class="group/line -ml-7 flex items-start" {onkeydown}>
  <span
    class="flex w-7 shrink-0 justify-center opacity-0 group-focus-within/line:opacity-100 group-hover/line:opacity-100 has-aria-expanded:opacity-100 pointer-coarse:opacity-100"
  >
    {#if thing}<Menu label={t.options} icon="move" handle={canMove} {items} />{/if}
  </span>
  <div
    class={[
      "flex min-w-0 flex-1 flex-wrap items-baseline gap-x-3 self-stretch border-l-2 py-0.5 pl-2",
      isDraft ? "border-pencil" : "border-transparent",
    ]}
  >
    {#if writes || pair.isOpen}
      <Wordings
        {sheet}
        {id}
        name={id}
        label={placeholder}
        texts={thing?.words}
        shared={isName}
        write={(language: Language, text: string, step: string) =>
          sheet.write(place, id, language, text, step)}
        onenter={() => {
          if (writes) void sheet.add(writes, id);
          else sheet.go(1);
        }}
        onerase={() => sheet.go(-1)}
        onleave={(text: string) => void sheet.leave(id, text)}
        {choices}
      />
    {:else if thing}
      <span class={["wrap-anywhere", sheet.marks(id) && "bg-pencil-soft"]}>
        {sheet.wording(thing.words).text}
      </span>
    {/if}
    {@render more?.()}
  </div>
  <span
    class={[
      "shrink-0 text-text-2",
      // The columns of the two languages end at the same place in every line.
      pair.isOpen && "min-w-6",
      fact?.starred !== true &&
        "opacity-0 group-focus-within/line:opacity-100 group-hover/line:opacity-100 pointer-coarse:opacity-100",
    ]}
  >
    {#if fact}
      <IconButton
        label={fact.starred ? t.unstar : t.star}
        icon="star"
        small
        filled={fact.starred}
        aria-pressed={fact.starred}
        tabindex={-1}
        onclick={() => void sheet.star(id, !fact.starred)}
      />
    {/if}
  </span>
</div>
