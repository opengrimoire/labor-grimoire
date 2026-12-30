<script lang="ts">
  import type { Snippet } from "svelte";
  import Popover from "$lib/ui/Popover.svelte";

  interface Props {
    /** Name of the editor. */
    label: string;
    /** The date as a reader sees it, or nothing. */
    shown: string;
    /** What the button says without a date. */
    empty: string;
    open: boolean;
    onopen: (open: boolean) => void;
    /** The fields of the editor. */
    children: Snippet;
  }

  const { label, shown, empty, open, onopen, children }: Props = $props();
  let button = $state<HTMLButtonElement>();

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || !(event.target instanceof HTMLInputElement)) return;
    event.preventDefault();
    onopen(false);
  }
</script>

<button
  bind:this={button}
  type="button"
  aria-haspopup="dialog"
  aria-expanded={open}
  aria-label={shown === "" ? undefined : `${label}: ${shown}`}
  class="-mx-1 min-h-6 rounded-control px-1 text-note text-text-2 hover:bg-hover"
  onclick={() => {
    onopen(!open);
  }}
>
  {shown === "" ? empty : shown}
</button>

{#if open && button}
  <Popover
    anchor={button}
    {label}
    onclose={() => {
      onopen(false);
    }}
  >
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="grid gap-4 p-3" {onkeydown}>{@render children()}</div>
  </Popover>
{/if}
