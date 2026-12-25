<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { intake } from "./intake.svelte";

  const t = $derived(words.t.start);
  const isReading = $derived(intake.phase.is === "reading");
  let input = $state<HTMLInputElement>();

  /** Files that can have a CV. The core looks at the content, and never trusts the name. */
  const TYPES = ".pdf,.docx,.json,.zip,.txt,.md";

  function choose(): void {
    if (!input?.files) return;
    void intake.bringFiles(input.files);
    // The same file can be chosen again after the person changed it.
    input.value = "";
  }
</script>

<input bind:this={input} type="file" accept={TYPES} multiple hidden onchange={choose} />
<Button pending={isReading} onclick={() => input?.click()}>{t.choose}</Button>
<Button
  kind="main"
  disabled={intake.text.trim() === ""}
  pending={isReading}
  onclick={() => void intake.bringText()}
>
  {t.read}
</Button>
