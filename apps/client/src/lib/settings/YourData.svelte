<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Dialog from "$lib/ui/Dialog.svelte";
  import Note from "$lib/ui/Note.svelte";
  import { everything } from "./everything.svelte";

  const t = $derived(words.t.settings.data);
  const now = $derived(everything.state);

  function leave(): void {
    void everything.leave();
  }
</script>

<section class="mt-10 max-w-prose" aria-labelledby="data-title">
  <h2 id="data-title" class="mb-2 text-section font-semibold">{t.title}</h2>
  <p class="text-text-2">{t.about}</p>
  <div class="mt-4 flex flex-wrap gap-2">
    <!-- Without a place on the disk, there is nothing to save and nothing to put back. -->
    {#if preferences.notKept === null}
      <Button pending={now.is === "saving"} onclick={() => void everything.save(t.save)}>{t.save}</Button>
      <Button kind="quiet" pending={now.is === "choosing"} onclick={() => void everything.choose(t.restore)}>
        {t.restore}
      </Button>
    {/if}
    <Button
      kind="quiet"
      onclick={() => {
        everything.ask();
      }}
    >
      {t.delete}
    </Button>
  </div>
  <p role="status" class="mt-3 wrap-anywhere text-text-2">
    {#if now.is === "saved"}{t.saved(now.name)}{/if}
  </p>
  <div role="alert">
    {#if now.is === "failed"}
      <Note>{t.failed[now.work]} {t.problems[now.why]}</Note>
    {/if}
  </div>
</section>

{#if now.is === "chosen"}
  <Dialog title={t.question} onclose={leave}>
    <p>{t.found(now.backup.name, now.backup.jobs)}</p>
    <p class="mt-2">{t.replaces}</p>
    {#snippet actions()}
      <Button kind="quiet" onclick={leave}>{t.cancel}</Button>
      <Button kind="main" pending={now.isPending} onclick={() => void everything.restore()}>
        {t.replace}
      </Button>
    {/snippet}
  </Dialog>
{:else if now.is === "asked"}
  <Dialog title={t.deleteQuestion} onclose={leave}>
    <p>{t.deletes}</p>
    <p class="mt-2">{t.stays}</p>
    {#snippet actions()}
      <Button kind="quiet" onclick={leave}>{t.cancel}</Button>
      <Button kind="main" pending={now.isPending} onclick={() => void everything.deleteEverything()}>
        {t.delete}
      </Button>
    {/snippet}
  </Dialog>
{:else if now.is === "left"}
  <Dialog title={t.left} onclose={leave}>
    <ul class="grid gap-2">
      {#each now.parts as part (part)}<li>{t.parts[part]}</li>{/each}
    </ul>
    {#snippet actions()}
      <Button kind="main" onclick={leave}>{t.goOn}</Button>
    {/snippet}
  </Dialog>
{/if}
