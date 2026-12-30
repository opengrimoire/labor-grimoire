<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    /** More about the setting, in one sentence. */
    note?: string | undefined;
    /** The control. It has its own name for a screen reader. */
    children: Snippet;
  }

  const { label, note, children }: Props = $props();
</script>

<!-- One setting: its words at the start and its control at the end. -->
<div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 px-1 py-1">
  <div class="min-w-0 flex-1 basis-60">
    <p class="text-control font-medium">{label}</p>
    {#if note !== undefined}<p class="mt-0.5 max-w-prose text-note text-text-2">{note}</p>{/if}
  </div>
  {@render children()}
</div>
