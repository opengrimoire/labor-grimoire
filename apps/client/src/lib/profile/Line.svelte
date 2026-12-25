<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Fact, Introduction } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import type { Line, Place, Sheet, WrittenPlace } from "./sheet.svelte";

  interface Props {
    sheet: Sheet;
    line: Line<Fact | Introduction>;
    /** The list of the line. */
    place: Place;
    /** The person writes the text here. Without it, the text is only shown. */
    writes?: WrittenPlace;
    placeholder?: string;
    /** What stands after the text. */
    more?: Snippet;
  }

  const { sheet, line, place, writes, placeholder = "", more }: Props = $props();
  const t = $derived(words.t.profile);

  const { id, thing } = $derived(line);
  const wording = $derived(thing ? sheet.wording(thing.words) : { language: sheet.language, text: "" });
  const fact = $derived(thing && "kind" in thing ? thing : undefined);
  const isDraft = $derived(thing?.state === "draft");

  const items = $derived.by((): MenuItem[] => [
    ...(isDraft ? [{ label: t.confirm, onselect: () => void sheet.confirmDrafts([id]) }] : []),
    ...(fact
      ? [
          { label: fact.starred ? t.unstar : t.star, onselect: () => void sheet.star(id, !fact.starred) },
          { label: t.up, onselect: () => void sheet.move(place, id, -1) },
          { label: t.down, onselect: () => void sheet.move(place, id, 1) },
        ]
      : []),
    { label: t.remove, onselect: () => void sheet.remove(id) },
  ]);

  function onkeydown(event: KeyboardEvent): void {
    if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown") || !fact) return;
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
    {#if thing}<Menu label={t.options} icon="move" handle={fact !== undefined} {items} />{/if}
  </span>
  <div
    class={[
      "flex min-w-0 flex-1 flex-wrap items-baseline gap-x-3 self-stretch border-l-2 py-0.5 pl-2",
      isDraft ? "border-pencil" : "border-transparent",
    ]}
  >
    {#if writes}
      <Ink
        name={id}
        label={placeholder}
        {placeholder}
        text={wording.text}
        turn={sheet.turn}
        marked={sheet.marks(id)}
        removes
        write={(text: string, step: string) => sheet.write(writes, id, wording.language, text, step)}
        onenter={() => void sheet.add(writes, id)}
        onerase={() => sheet.go(-1)}
        onleave={(text: string) => void sheet.leave(id, text)}
      />
    {:else}
      <span class={["wrap-anywhere", sheet.marks(id) && "bg-pencil-soft"]}>{wording.text}</span>
    {/if}
    {@render more?.()}
  </div>
  <span
    class={[
      "shrink-0 text-text-2",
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
