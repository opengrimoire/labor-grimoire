<script lang="ts">
  import type { JobRow } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { jobs } from "./store.svelte";

  interface Props {
    /** The selected rows that are on the page. */
    rows: readonly JobRow[];
    /** The selection ends. */
    onend: () => void;
  }

  const { rows, onend }: Props = $props();
  const t = $derived(words.t.jobs.selection);
  const waiting = $derived(rows.filter(({ can }) => can.includes("prepare")).map(({ id }) => id));

  async function prepare(): Promise<void> {
    if (await jobs.happen(waiting, { event: "prepare" })) onend();
  }
</script>

<section
  aria-label={t.label}
  class="sticky bottom-0 mt-auto flex flex-wrap items-center gap-2 border-t border-rule bg-frame px-8 py-2"
>
  <p role="status" class="mr-auto text-text-2">{t.selected}: {rows.length}</p>
  <Button kind="quiet" onclick={onend}>{t.none}</Button>
  <Button kind="main" disabled={waiting.length === 0} onclick={() => void prepare()}>
    {words.t.jobs.life.prepare}
    {waiting.length}
  </Button>
</section>
