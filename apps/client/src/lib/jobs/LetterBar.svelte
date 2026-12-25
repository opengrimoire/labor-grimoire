<script lang="ts">
  import { copy } from "$lib/app/copy";
  import type { LetterView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import JobBar from "./JobBar.svelte";
  import { missingOf } from "./letter";

  interface Props {
    /** The job of the letter. */
    job: string;
    view: LetterView;
  }

  const { job, view }: Props = $props();
  const t = $derived(words.t.jobs.letter);

  /** The text that the person copied, and whether it is on the clipboard. */
  let last = $state.raw<{ readonly text: string; readonly isCopied: boolean }>();
  const missing = $derived(missingOf(view));
  const about = $derived.by(() => {
    if (missing) return t.missing[missing];
    if (last?.text !== view.ready?.text) return "";
    return last?.isCopied ? t.copied : t.uncopied;
  });
</script>

<JobBar paper={{ job, is: "letter" }} revision={view.ready?.revision ?? null} {about}>
  {#snippet actions()}
    <Button
      disabled={view.ready === null}
      onclick={async () => {
        if (view.ready) last = { text: view.ready.text, isCopied: await copy(view.ready.text) };
      }}
    >
      {t.copy}
    </Button>
  {/snippet}
</JobBar>
