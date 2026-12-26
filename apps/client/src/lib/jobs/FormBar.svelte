<script lang="ts">
  import { tick } from "svelte";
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
    /** The person sent it, so this bar goes away. */
    onsent: () => void;
    /** The person goes to the next application of the review. */
    onnext: () => void;
  }

  const { job, view, onsent, onnext }: Props = $props();
  const t = $derived(words.t.jobs.form);
  const address = $derived(job.about.address);
  const waiting = $derived(waitingIn(view));
  let bar = $state<HTMLElement>();

  const canSend = $derived(job.state !== "saved" && job.can.includes("send"));
  const hasNext = $derived(jobs.neighbor(1) !== undefined);
  /** What comes next. Only its button is the main one. */
  const main = $derived.by((): "prepare" | "next" | "open" | "send" | undefined => {
    if (job.state === "saved") return "prepare";
    if (!canSend && hasNext) return "next";
    if (address !== "") return "open";
    return job.state === "ready" ? "send" : undefined;
  });

  const about = $derived.by(() => {
    const { copied } = form;
    // After a change, the clipboard has another answer than the page.
    const isNow = view.fields.some((field) => field.key === copied?.key && copyOf(field) === copied.text);
    if (copied && isNow) return copied.isThere ? t.copied : t.uncopied;
    return waiting === 0 ? "" : `${t.waiting}: ${String(waiting)}`;
  });

  /** The page is where the keyboard goes next. */
  async function send(): Promise<void> {
    await jobs.happen([job.id], { event: "send", on: null });
    onsent();
  }

  /** The button goes away, so the keyboard goes on from the bar, which has what comes next. */
  async function prepare(): Promise<void> {
    await jobs.happen([job.id], { event: "prepare" });
    await tick();
    if (document.activeElement === document.body) bar?.focus({ preventScroll: true });
  }
</script>

<!-- It takes the focus when the button that had it is gone. -->
<div
  bind:this={bar}
  role="group"
  aria-label={words.t.jobs.life.states[job.state]}
  tabindex="-1"
  class="flex flex-wrap items-end gap-2 border-t border-rule bg-frame py-2 pr-6 pl-8 outline-none"
>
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
  {#if canSend}
    <Button kind={main === "send" ? "main" : "plain"} onclick={() => void send()}>
      {words.t.jobs.life.send}
    </Button>
  {/if}
  {#if address !== ""}
    <Button kind={main === "open" ? "main" : "plain"} onclick={() => void form.openAddress()}>
      {shownAddress(address) === address ? t.open.page : t.open.mail}
    </Button>
  {/if}
  {#if main === "prepare"}
    <Button kind="main" onclick={() => void prepare()}>{t.prepare}</Button>
  {:else if main === "next"}
    <Button kind="main" onclick={onnext}>{words.t.jobs.review.next}</Button>
  {/if}
</div>
