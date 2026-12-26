<script lang="ts">
  import type { Snippet } from "svelte";
  import { FILE_KINDS } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Difference from "./Difference.svelte";
  import { files, type Paper } from "./files.svelte";
  import { jobs } from "./store.svelte";

  interface Props {
    paper: Paper;
    /** The document as it is now, or nothing while it cannot be a file. */
    revision: string | null;
    /** What to say when nothing happened with a file. */
    about?: string;
    actions?: Snippet;
  }

  const { paper, revision, about = "", actions }: Props = $props();
  const t = $derived(words.t.jobs.files);
  const outcome = $derived(files.of(paper, revision));
</script>

<div class="flex items-end gap-2 border-t border-rule bg-frame pr-6 pl-8 py-2">
  <div class="min-w-0 flex-1 self-center pr-2">
    <div role="status">
      {#if outcome.is === "saved"}
        <p class="wrap-anywhere">{t.saved} {outcome.file.name}</p>
        {#if outcome.file.difference}
          <Difference difference={outcome.file.difference} of={paper.is} />
        {/if}
      {:else if outcome.is === "nothing" && about !== ""}
        <p class="max-w-prose text-text-2">{about}</p>
      {/if}
    </div>
    <div role="alert">
      {#if outcome.is === "unmade" || outcome.is === "unsaved" || outcome.is === "behind"}
        <div class="flex items-start gap-2">
          <span class="pt-0.5 text-caution"><Icon name="caution" /></span>
          <p class="max-w-prose">{t[outcome.is]}</p>
        </div>
      {/if}
    </div>
  </div>
  {@render actions?.()}
  <Menu
    label={t.save[paper.is]}
    kind="main"
    disabled={revision === null}
    pending={outcome.is === "saving"}
    items={FILE_KINDS.map((kind) => ({
      label: t.kinds[kind],
      onselect: () => void files.save(paper, kind, t.save[paper.is], () => jobs.steps.rest()),
    }))}
  />
</div>
