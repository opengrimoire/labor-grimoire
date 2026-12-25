<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { steps } from "./steps.svelte";

  const t = $derived(words.t.steps);

  /** A field whose text is not stored takes back its own letters, while it has some. */
  function keepsItsOwn(target: Element): boolean {
    const isField = target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
    return isField && target.dataset["ink"] === undefined && target.value !== "";
  }

  /** The keys work on the whole page. A menu, a date or a dialog on top of it keeps its own. */
  function onkeydown(event: KeyboardEvent): void {
    const { target } = event;
    if (event.defaultPrevented || !(target instanceof Element) || event.altKey) return;
    if (!event.ctrlKey && !event.metaKey) return;
    const letter = event.key.toLowerCase();
    if ((letter !== "z" && letter !== "y") || keepsItsOwn(target)) return;
    if (target.closest("[role=dialog], [role=menu], [role=combobox], dialog")) return;
    event.preventDefault();
    void (letter === "y" || event.shiftKey ? steps.redo() : steps.undo());
  }
</script>

<svelte:window {onkeydown} />

<!-- Undo and redo of the whole app, and what to say when the last step did not happen. -->
<IconButton label={t.undo} icon="undo" disabled={!steps.canUndo} onclick={() => void steps.undo()} />
<IconButton label={t.redo} icon="redo" disabled={!steps.canRedo} onclick={() => void steps.redo()} />
<div class="flex-1" role="alert">
  {#if steps.hasFailed}
    <p class="flex gap-2 px-2">
      <span class="mt-0.5 text-caution"><Icon name="caution" /></span>{t.failed}
    </p>
  {/if}
</div>
