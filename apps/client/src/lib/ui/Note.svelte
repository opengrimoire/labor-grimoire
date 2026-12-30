<script module lang="ts">
  /** Something that the person can do with a note. */
  export interface NoteAction {
    readonly label: string;
    readonly onselect: () => void;
  }
</script>

<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    children: Snippet;
    /** More about it, between the words and the actions. */
    details?: Snippet;
    actions?: readonly NoteAction[];
    /** The words that the note points to are marked now. */
    selected?: boolean;
    /** The person chose the note. Without it, the note points to nothing. */
    onselect?: () => void;
  }

  const { children, details, actions = [], selected = false, onselect }: Props = $props();
  const id = $props.id();
</script>

<!-- What the app thinks. It is the only text in pencil. -->
<div
  class={[
    "flex flex-wrap items-baseline gap-x-2 border-l-2 pl-2 text-note",
    selected ? "border-pencil" : "border-transparent",
  ]}
>
  {#if onselect}
    <button
      type="button"
      {id}
      aria-pressed={selected}
      class="block rounded-control text-left text-pencil"
      onclick={onselect}
    >
      {@render children()}
    </button>
  {:else}
    <p {id} class="text-pencil">{@render children()}</p>
  {/if}
  {#if details}<div class="w-full empty:hidden">{@render details()}</div>{/if}
  {#if actions.length > 0}
    <div class="-ml-1.5 flex flex-wrap gap-x-0.5">
      {#each actions as action (action.label)}
        <button
          type="button"
          aria-describedby={id}
          class="min-h-6 rounded-control px-1.5 font-medium text-text-2 transition-colors hover:bg-hover hover:text-text"
          onclick={action.onselect}
        >
          {action.label}
        </button>
      {/each}
    </div>
  {/if}
</div>
