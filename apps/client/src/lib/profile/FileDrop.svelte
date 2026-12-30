<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import { intake } from "./intake.svelte";

  interface Props {
    /** The person dropped files, and the app reads them now. */
    ondrop: () => void;
  }

  const { ondrop }: Props = $props();
  let isOver = $state(false);
  let sheet = $state<HTMLElement>();

  const hasFiles = ({ dataTransfer }: DragEvent): boolean => dataTransfer?.types.includes("Files") === true;

  function over(event: DragEvent): void {
    if (!hasFiles(event)) return;
    // Without this, the browser opens the file in place of the app.
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
    // A dialog blocks what is behind it, so the sheet over the page would never learn that the pointer left.
    isOver = document.querySelector("dialog[open]") === null;
  }

  function drop(event: DragEvent): void {
    isOver = false;
    if (!hasFiles(event) || !event.dataTransfer) return;
    event.preventDefault();
    void intake.bringFiles(event.dataTransfer.files);
    ondrop();
  }
</script>

<!-- There are no events of the pointer while something is dragged, so one of them says that it is over. -->
<svelte:window
  ondragenter={over}
  ondragover={over}
  ondragleave={({ target }) => {
    if (target === sheet) isOver = false;
  }}
  ondrop={drop}
  onpointermove={() => {
    isOver = false;
  }}
/>

{#if isOver}
  <div bind:this={sheet} class="fixed inset-0 z-50 grid place-items-center bg-scrim">
    <p class="floating pointer-events-none px-4 py-2">{words.t.start.drop}</p>
  </div>
{/if}
