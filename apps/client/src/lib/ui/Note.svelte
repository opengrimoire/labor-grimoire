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
    actions?: readonly NoteAction[];
    /** The words that the note points to are marked now. */
    selected?: boolean;
    /** The person chose the note. Without it, the note points to nothing. */
    onselect?: () => void;
  }

  const { children, actions = [], selected = false, onselect }: Props = $props();
</script>

<!-- What the app thinks. It is the only text in pencil. -->
<div class={["border-l-2 pl-2 text-note", selected ? "border-pencil" : "border-transparent"]}>
  {#if onselect}
    <button
      type="button"
      aria-pressed={selected}
      class="block w-full rounded-control text-left text-pencil"
      onclick={onselect}
    >
      {@render children()}
    </button>
  {:else}
    <p class="text-pencil">{@render children()}</p>
  {/if}
  {#if actions.length > 0}
    <div class="-ml-1 flex flex-wrap gap-x-2">
      {#each actions as action (action.label)}
        <button
          type="button"
          class="min-h-6 rounded-control px-1 underline decoration-rule-strong underline-offset-2 hover:bg-hover"
          onclick={action.onselect}
        >
          {action.label}
        </button>
      {/each}
    </div>
  {/if}
</div>
