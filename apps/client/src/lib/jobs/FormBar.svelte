<script lang="ts">
  import type { JobView, SheetView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { copyOf, shownAddress, waitingIn } from "./form";
  import { form } from "./form.svelte";
  import { jobs } from "./store.svelte";

  interface Props {
    job: JobView;
    view: SheetView;
  }

  const { job, view }: Props = $props();
  const t = $derived(words.t.jobs.form);
  const address = $derived(job.about.address);
  const waiting = $derived(waitingIn(view));

  const about = $derived.by(() => {
    const { copied } = form;
    // After a change, the clipboard has another answer than the page.
    const isNow = view.fields.some((field) => field.key === copied?.key && copyOf(field) === copied.text);
    if (copied && isNow) return copied.isThere ? t.copied : t.uncopied;
    return waiting === 0 ? "" : `${t.waiting}: ${String(waiting)}`;
  });
</script>

<div class="flex items-end gap-2 border-t border-rule bg-frame py-2 pr-6 pl-8">
  <div class="min-w-0 flex-1 self-center pr-2">
    <p role="status" class="max-w-prose text-text-2">{about}</p>
    <div role="alert">
      {#if form.unopened}
        <div class="flex items-start gap-2">
          <span class="pt-0.5 text-caution"><Icon name="caution" /></span>
          <p class="max-w-prose">{t.unopened[form.unopened]}</p>
        </div>
      {/if}
    </div>
  </div>
  {#if address !== ""}
    <Button kind={job.state === "saved" ? "plain" : "main"} onclick={() => void form.openAddress()}>
      {shownAddress(address) === address ? t.open.page : t.open.mail}
    </Button>
  {/if}
  {#if job.state === "saved"}
    <Button kind="main" onclick={() => void jobs.happen([job.id], { event: "prepare" })}>{t.prepare}</Button>
  {/if}
</div>
