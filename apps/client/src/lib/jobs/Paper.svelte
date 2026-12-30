<script lang="ts">
  import type { CvView, Side } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import { move } from "$lib/ui/options";
  import { Drawing } from "./drawing.svelte";
  import type { Links } from "./links.svelte";
  import { reveal, uncover } from "./reveal";
  import { spotsOn, type Box } from "./spots";

  interface Props {
    view: CvView;
    links: Links;
    /** What scrolls around the pages. */
    area: HTMLElement | undefined;
    /** Moves a line to another place of its job or section. */
    onmove: (id: string, by: Side) => void;
  }

  const { view, links, area, onmove }: Props = $props();
  const drawing = new Drawing();
  let root = $state<HTMLElement>();

  $effect(() => {
    void drawing.show(view.pages);
  });

  const texts = $derived(new Map(view.lines.map(({ id, text }) => [id, text])));
  const spots = $derived(spotsOn(drawing.shown.map(({ page }) => page)));
  /** The lines that the arrows go through. */
  const order = $derived(spots.flat().flatMap(({ id, isStart }) => (isStart && texts.has(id) ? [id] : [])));

  /** Where the keyboard was. When that line goes away, the one that takes its place has the turn. */
  let last = $state.raw({ id: "", at: 0 });
  const turn = $derived(order.includes(last.id) ? last.id : order[Math.min(last.at, order.length - 1)]);

  function take(id: string): void {
    last = { id, at: order.indexOf(id) };
  }

  let pointed = $state<string>();

  const buttonOf = (id: string | undefined): HTMLElement | undefined =>
    [...(root?.querySelectorAll<HTMLElement>("button[data-line]") ?? [])].find(
      ({ dataset }) => dataset["line"] === id,
    );

  /** Gives the keyboard to the line that has the turn. */
  export function focus(): void {
    buttonOf(turn)?.focus({ preventScroll: true });
  }

  /** The last thing that came into view. After it, the person can scroll away. */
  let brought = "";

  $effect(() => {
    const { picked } = links;
    const at = order.findIndex((id) => links.lines.has(id));
    const wanted = picked && at >= 0 ? `${picked.kind} ${picked.id} ${String(at)}` : "";
    if (wanted === brought) return;
    brought = wanted;
    const button = buttonOf(order[at]);
    if (!picked || !button || !area) return;
    if (picked.kind === "line") {
      take(picked.id);
      // The person looks at the line that they press, so it moves as little as possible.
      uncover(button, area);
    } else reveal(button, area);
  });

  const content = (): unknown => spots;
  let hadFocus = false;

  $effect.pre(() => {
    void content();
    hadFocus = root?.contains(document.activeElement) ?? false;
  });

  // A line that moves to another place loses the keyboard.
  $effect(() => {
    void content();
    if (hadFocus && document.activeElement === document.body) focus();
  });

  function onkeydown(event: KeyboardEvent): void {
    if (!(event.target instanceof HTMLElement)) return;
    const id = event.target.dataset["line"];
    if (id === undefined || event.ctrlKey || event.metaKey || event.shiftKey) return;
    if (event.altKey) {
      if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
      event.preventDefault();
      onmove(id, event.key === "ArrowUp" ? "up" : "down");
      return;
    }
    const next = move(event.key, order.indexOf(id), order.length, false);
    if (next === undefined) return;
    event.preventDefault();
    buttonOf(order[next])?.focus();
  }
</script>

{#snippet mark(id: string, { left, top, width, height }: Box, isButton: boolean)}
  {const shared = $derived({
    "data-line": id,
    class: [
      "absolute cursor-pointer mix-blend-multiply",
      links.lines.has(id)
        ? "border-b-2 border-pencil bg-pencil-soft"
        : pointed === id && "border-b border-pencil",
    ],
    onclick: () => {
      take(id);
      links.toggle("line", id);
    },
    onpointerenter: () => (pointed = id),
    onpointerleave: () => (pointed = undefined),
  })}
  {#if isButton}
    <button
      type="button"
      {...shared}
      aria-pressed={links.lines.has(id)}
      aria-label={texts.get(id)}
      lang={view.language}
      tabindex={id === turn ? 0 : -1}
      style:left
      style:top
      style:width
      style:height
      onfocus={() => {
        take(id);
      }}
    ></button>
  {:else}
    <!-- The rest of a text in more than one line. Its button is the first line. -->
    <span {...shared} style:left style:top style:width style:height></span>
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div bind:this={root} class="grid gap-4" role="group" aria-label={words.t.jobs.sheet.lines} {onkeydown}>
  {#each drawing.shown as { page, image }, at (at)}
    <!-- Paper is white in both themes, because that is what the other person gets. -->
    <div
      {@attach (sheet: HTMLElement) => {
        image.className = "block size-full";
        sheet.prepend(image);
        return () => {
          image.remove();
        };
      }}
      data-page={at + 1}
      class="relative isolate bg-white shadow-float"
      style:aspect-ratio="{page.width} / {page.height}"
    >
      {#each spots[at] as { id, boxes, isStart } (id)}
        {#if texts.has(id)}
          {#each boxes as box, line (line)}{@render mark(id, box, isStart && line === 0)}{/each}
        {/if}
      {/each}
    </div>
  {/each}
</div>
