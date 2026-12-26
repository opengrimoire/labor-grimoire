<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { saving } from "./saving.svelte";
  import { problemText } from "./sources";

  /** The page of a job that perhaps could not be saved. */
  const { address }: { address: string } = $props();
  const state = $derived(saving.of(address));
</script>

<span role="status" class="block empty:hidden">
  {#if state?.is === "refused"}
    <span class="flex max-w-prose gap-1.5 text-note text-text-2">
      <span class="text-caution"><Icon name="caution" /></span>{problemText(words.t.find, state.problem)}
    </span>
  {/if}
</span>
