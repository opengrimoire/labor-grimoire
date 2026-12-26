<script lang="ts">
  import Button from "$lib/ui/Button.svelte";
  import type { Reach } from "./popup-line";
  import type { Texts } from "./texts/en";

  interface Props {
    t: Texts;
    /** Whether the app answers. */
    reached: Promise<Reach>;
    /** Whether the app wrote a newer extension. */
    old: Promise<boolean>;
    onrenew: () => void;
  }

  const { t, reached, old, onrenew }: Props = $props();
</script>

<div class="flex flex-col items-start gap-3 p-4" aria-live="polite">
  {#await Promise.all([reached, old]) then [app, isOld]}
    {#if isOld}
      <p>{t.old}</p>
      <Button kind="main" onclick={onrenew}>{t.renew}</Button>
    {:else}
      <p>{app.is === "open" ? t.open : t.failures[app.why]}</p>
    {/if}
  {/await}
</div>
