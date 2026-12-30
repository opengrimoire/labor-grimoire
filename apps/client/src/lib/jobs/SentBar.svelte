<script lang="ts">
  import type { JobView, SentView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { today } from "$lib/ui/calendar";
  import DayField from "$lib/ui/DayField.svelte";
  import Notice from "$lib/ui/Notice.svelte";
  import { showDay } from "./days";
  import { shownAddress } from "./form";
  import { sent } from "./sent.svelte";
  import { jobs } from "./store.svelte";

  interface Props {
    job: JobView;
    /** The day of sending. */
    on: string;
    /** What was sent, when the app could read it. */
    view: SentView | undefined;
    /** The person goes to the next application of the review. */
    onnext: () => void;
  }

  const { job, on, view, onnext }: Props = $props();
  const t = $derived(words.t.jobs);
  const address = $derived(job.about.address);
  let bar = $state<HTMLElement>();

  /** Takes the keyboard after the person said that it was sent. */
  export function focus(): void {
    bar?.focus();
  }
</script>

<div
  bind:this={bar}
  role="group"
  aria-label={t.life.states.sent}
  tabindex="-1"
  class="flex flex-wrap min-h-tools shrink-0 items-end gap-2 border-t border-rule px-5 py-2 outline-none"
>
  <div class="flex min-w-0 flex-1 flex-wrap items-center gap-x-4 gap-y-1 self-center pr-2">
    {#if job.closed === null}
      <div class="flex items-center gap-2">
        <span aria-hidden="true" class="text-text-2">{t.sent.on}</span>
        <DayField
          label={t.sent.on}
          labelHidden
          value={on}
          until={today()}
          onselect={(day: string) => void jobs.happen([job.id], { event: "correct", on: day })}
        />
      </div>
    {:else}
      <p class="text-text-2">{t.sent.on} {showDay(on, words.locale)}</p>
    {/if}
    <div role="alert">
      {#if sent.unopened}
        <Notice>
          {sent.unopened === "folder" ? t.sent.unopened : t.form.unopened.address}
        </Notice>
      {/if}
    </div>
  </div>
  {#if address !== ""}
    <Button onclick={() => void sent.openAddress()}>
      {shownAddress(address) === address ? t.form.open.page : t.form.open.mail}
    </Button>
  {/if}
  {#if view && view.files.length > 0}
    <Button onclick={() => void sent.showFiles()}>{t.form.folder}</Button>
  {/if}
  {#if jobs.neighbor(1) !== undefined}
    <Button kind="main" onclick={onnext}>{t.review.next}</Button>
  {/if}
</div>
