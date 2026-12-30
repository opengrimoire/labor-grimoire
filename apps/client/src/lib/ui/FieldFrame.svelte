<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    /** The `id` of the field. The help has the same one with `-help`. */
    id: string;
    label: string;
    labelHidden: boolean;
    note: string | undefined;
    error: string | undefined;
    children: Snippet;
  }

  const { id, label, labelHidden, note, error, children }: Props = $props();
</script>

<div class="grid content-start gap-1">
  <label for={id} class={labelHidden ? "sr-only" : "text-control text-text-2"}>{label}</label>
  {@render children()}
  {#if error !== undefined}
    <p id="{id}-help" class="flex gap-1 text-note">
      <span class="mt-px text-text-2"><Icon name="caution" /></span>{error}
    </p>
  {:else if note !== undefined}
    <p id="{id}-help" class="text-note text-text-2">{note}</p>
  {/if}
</div>
