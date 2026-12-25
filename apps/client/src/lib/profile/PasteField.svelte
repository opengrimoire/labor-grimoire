<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";
  import { intake } from "./intake.svelte";
  import IntakeResults from "./IntakeResults.svelte";

  interface Props {
    /** Height of the field in lines. A long text scrolls inside it. */
    rows: number;
  }

  const { rows }: Props = $props();
  const label = $derived(words.t.start.paste);

  /** A file that was copied in the file manager. A copy from a word processor has a text too, and that is better. */
  function onpaste(event: ClipboardEvent): void {
    const { clipboardData } = event;
    if (!clipboardData || clipboardData.files.length === 0) return;
    if (clipboardData.types.includes("text/plain")) return;
    event.preventDefault();
    void intake.bringFiles(clipboardData.files);
  }
</script>

<div class="grid gap-3">
  <TextArea
    {label}
    labelHidden
    placeholder={label}
    {rows}
    scrolls
    readonly={intake.phase.is === "reading"}
    bind:value={intake.text}
    oninput={() => {
      intake.forget();
    }}
    {onpaste}
  />
  <IntakeResults />
</div>
