<script lang="ts">
  import { FILE_KINDS, type CvText, type CvView, type FileKind } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Difference from "./Difference.svelte";
  import { files } from "./files.svelte";

  interface Props {
    /** The job of the CV. */
    job: string;
    view: CvView;
  }

  const { job, view }: Props = $props();
  const t = $derived(words.t.jobs.files);

  let kind = $state<FileKind>("pdf");
  let read = $state.raw<CvText>();
  let hasFailed = $state(false);

  async function open(asked: { job: string; view: CvView; kind: FileKind }): Promise<void> {
    const isOld = (): boolean => asked.job !== job || asked.view !== view || asked.kind !== kind;
    try {
      const text = await files.read(asked.job, asked.kind);
      if (isOld()) return;
      read = text;
      hasFailed = false;
    } catch (error) {
      console.error(error);
      if (isOld()) return;
      read = undefined;
      hasFailed = true;
    }
  }

  // Every change of the CV makes other files.
  $effect(() => {
    void open({ job, view, kind });
  });
</script>

<div class="flex h-full min-h-0 flex-col">
  <div class="flex items-center border-b border-rule px-5 py-1">
    <Select
      label={t.kind}
      labelHidden
      quiet
      options={FILE_KINDS.map((value) => ({ value, label: t.kinds[value] }))}
      value={kind}
      onselect={(chosen: FileKind) => (kind = chosen)}
    />
  </div>
  <div role="status">
    {#if hasFailed}
      <div class="flex items-start gap-2 border-b border-rule px-6 py-2">
        <span class="pt-0.5 shrink-0 text-text-2"><Icon name="caution" /></span>
        <p class="max-w-prose">{t.unmade}</p>
      </div>
    {:else if read?.difference}
      <div class="border-b border-rule px-6 py-2"><Difference difference={read.difference} of="cv" /></div>
    {/if}
  </div>
  {#if read}
    <!-- The arrows scroll it, so the keyboard has to reach it. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      role="region"
      aria-label={t.read}
      lang={view.language}
      tabindex="0"
      class="min-h-0 flex-1 overflow-auto bg-surface px-6 py-4 -outline-offset-2"
    >
      <p class="max-w-prose wrap-anywhere whitespace-pre-wrap">{read.text}</p>
    </div>
  {/if}
</div>
