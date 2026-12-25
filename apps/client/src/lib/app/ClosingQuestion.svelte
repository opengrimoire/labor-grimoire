<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Dialog from "$lib/ui/Dialog.svelte";
  import { closing } from "./closing.svelte";
  import { preferences } from "./preferences.svelte";

  const t = $derived(words.t.closing);

  function stay(): void {
    closing.stay();
  }
</script>

{#if closing.isAsked}
  <Dialog title={t.title} onclose={stay}>
    {preferences.notKept ? words.t.notKept[preferences.notKept] : t.waits}
    {#snippet actions()}
      <Button onclick={() => void closing.close()}>{t.close}</Button>
      <Button kind="main" onclick={stay}>{t.stay}</Button>
    {/snippet}
  </Dialog>
{/if}
