<script lang="ts">
  import type { CvText } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    difference: NonNullable<CvText["difference"]>;
    /** The document of the file. */
    of: "cv" | "letter";
  }

  const { difference, of }: Props = $props();
  const t = $derived(words.t.jobs.files);
</script>

<!-- The first place where a file does not say what its document says. The person decides if it matters. -->
<div class="flex items-start gap-2">
  <span class="pt-0.5 shrink-0 text-text-2"><Icon name="caution" /></span>
  <div class="max-w-prose min-w-0">
    <p>{t.different[of]}</p>
    <dl class="mt-1 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 wrap-anywhere">
      <dt class="text-text-2">{t.inPaper[of]}</dt>
      <dd>{difference.expected || t.end}</dd>
      <dt class="text-text-2">{t.inFile}</dt>
      <dd>{difference.found || t.end}</dd>
    </dl>
  </div>
</div>
