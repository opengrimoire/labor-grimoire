<script lang="ts">
  import { FILE_KINDS, type CvView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Difference from "./Difference.svelte";
  import { files } from "./files.svelte";
  import { jobs } from "./store.svelte";

  interface Props {
    /** The job of the CV. */
    job: string;
    view: CvView;
  }

  const { job, view }: Props = $props();
  const t = $derived(words.t.jobs.files);
  const outcome = $derived(files.of(job, view));
</script>

<div class="flex items-end gap-4 border-t border-rule bg-frame pr-6 pl-8 py-2">
  <div class="min-w-0 flex-1 self-center">
    <div role="status">
      {#if outcome.is === "saved"}
        <p class="wrap-anywhere">{t.saved} {outcome.file.name}</p>
        {#if outcome.file.difference}<Difference difference={outcome.file.difference} />{/if}
      {/if}
    </div>
    <div role="alert">
      {#if outcome.is === "unmade" || outcome.is === "unsaved"}
        <div class="flex items-start gap-2">
          <span class="pt-0.5 text-caution"><Icon name="caution" /></span>
          <p class="max-w-prose">{t[outcome.is]}</p>
        </div>
      {/if}
    </div>
  </div>
  <Menu
    label={t.save}
    kind="main"
    pending={outcome.is === "saving"}
    items={FILE_KINDS.map((kind) => ({
      label: t.kinds[kind],
      onselect: () => void files.save(job, kind, t.save, () => jobs.steps.rest()),
    }))}
  />
</div>
