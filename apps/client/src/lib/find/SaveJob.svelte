<script lang="ts">
  import type { LinkedJob } from "$lib/backend";
  import { jobs } from "$lib/jobs/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { saving } from "./saving.svelte";

  interface Props {
    title: string;
    /** The page of the job. */
    address: string;
    /** The saved job, when the core knows one. */
    known: string | null;
    /** Reads the job from its site. */
    read: () => Promise<LinkedJob>;
    /** Whether the tab key reaches the row. */
    isReachable: boolean;
  }

  const { title, address, known, read, isReachable }: Props = $props();
  const t = $derived(words.t.find);
  const saved = $derived(saving.jobOf(address, known));
  const isSaving = $derived(saving.of(address)?.is === "saving");
</script>

<!-- One button for both, so the keyboard stays on it when the job is saved. -->
<Button
  kind={saved === undefined ? "plain" : "quiet"}
  tabindex={isReachable ? 0 : -1}
  pending={isSaving}
  aria-label={saved === undefined ? t.saveJob(title) : t.openJob(title)}
  onclick={() => {
    if (saved === undefined) void saving.save(address, read);
    else void jobs.open(saved);
  }}
>
  {saved === undefined ? t.save : t.open}
</Button>
