<script lang="ts">
  import { untrack } from "svelte";
  import type { Language } from "$lib/backend/profile";
  import { showDay } from "$lib/jobs/days";
  import Button from "$lib/ui/Button.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import Applications from "./Applications.svelte";
  import FilledFields from "./FilledFields.svelte";
  import type { Choice, FoundJob } from "./messages";
  import type { Popup } from "./popup-view.svelte";
  import type { Texts } from "./texts/en";

  interface Props {
    t: Texts;
    language: Language;
    popup: Popup;
    /** Loads the new version of the extension. */
    onrenew: () => void;
  }

  const { t, language, popup, onrenew }: Props = $props();
  const view = $derived(popup.view);
  const kind = $derived(view.is);
  const details = $derived(view.is === "found" ? detailsOf(view.job) : "");

  /** What the person wrote over the fields of the page. */
  let written = $state<{ title?: string; company?: string }>({});

  /** The rest of what the page says about the job, because the app gets it too. */
  function detailsOf({ place, salary, contract, posted }: FoundJob): string {
    const day = posted === "" ? "" : t.posted(showDay(posted, language));
    return [place, salary, contract, day].filter((text) => text !== "").join(" · ");
  }

  /** Puts the keyboard at the start of another view, because the button that had the focus went away with the old one. */
  function startAt(part: HTMLElement): void {
    let last = untrack(() => kind);
    $effect(() => {
      if (kind === last) return;
      last = kind;
      if (document.activeElement === document.body) part.focus();
    });
  }
</script>

{#snippet toForm(label: string)}
  <Button
    onclick={() => {
      void popup.toForm();
    }}
  >
    {label}
  </Button>
{/snippet}

<div class="p-4 outline-none" aria-live="polite" tabindex="-1" {@attach startAt}>
  {#if view.is === "looking"}
    <p class="late text-text-2">{t.working}</p>
  {:else if view.is === "old"}
    <p>{t.old}</p>
    <div class="mt-3"><Button kind="main" onclick={onrenew}>{t.renew}</Button></div>
  {:else if view.is === "closed_site"}
    <p>{t.closedSite(view.site)}</p>
    <p class="mt-2">{t.paste}</p>
  {:else if view.is === "unread"}
    <p>{t.unread}</p>
    <p class="mt-2">{t.paste}</p>
  {:else if view.is === "failed"}
    <p>{t.failures[view.why]}</p>
    {#if view.why === "too_large"}<p class="mt-2">{t.paste}</p>{/if}
  {:else if view.is === "found"}
    <form
      class="grid gap-3"
      onsubmit={(event) => {
        event.preventDefault();
        void popup.save(written.title ?? view.job.title, written.company ?? view.job.company);
      }}
    >
      <TextField
        label={t.title}
        maxlength={300}
        bind:value={() => written.title ?? view.job.title, (title) => (written.title = title)}
      />
      <TextField
        label={t.company}
        maxlength={300}
        bind:value={() => written.company ?? view.job.company, (company) => (written.company = company)}
      />
      {#if details !== ""}
        <p class="break-words text-text-2">{details}</p>
      {/if}
      {#if view.failure}
        <p>{t.failures[view.failure]}</p>
      {:else if view.willWait}
        <p>{t.willWait}</p>
      {/if}
      <div class="flex flex-wrap gap-2">
        <Button kind="main" type="submit" pending={view.isSaving}>{t.save}</Button>
        {#if view.jobs.length > 0}{@render toForm(t.toForm)}{/if}
      </div>
    </form>
  {:else if view.is === "saved"}
    <p class="text-title font-semibold break-words">{view.job.title}</p>
    <p class="mt-1">{view.isNew ? t.saved : t.known}</p>
    <div class="mt-3">{@render toForm(t.toForm)}</div>
  {:else if view.is === "waits"}
    <p>{t.waits}</p>
  {:else if view.is === "choose"}
    <div class="grid gap-3">
      {#if view.page === "too_large"}
        <p>{t.failures.too_large}</p>
        <p>{t.paste}</p>
      {:else if view.page}
        <p>{view.page === "known" ? t.here : t.unread}</p>
      {/if}
      <Applications
        {t}
        jobs={view.jobs}
        chosen={view.chosen}
        onchoose={(job: Choice) => {
          popup.choose(job);
        }}
      />
      {#if view.problem}<p>{t.problems[view.problem]}</p>{/if}
      {#if view.problem === "no_form" && view.page === "unread"}<p>{t.paste}</p>{/if}
      {#if view.site !== undefined && !view.isFilling}<p>{t.elsewhere(new URL(view.site).host)}</p>{/if}
      <p class="text-text-2">{t.sendsAtOnce}</p>
      <div class="flex flex-wrap gap-2">
        <Button
          kind="main"
          disabled={!view.chosen}
          pending={view.isFilling}
          onclick={() => {
            void popup.fill();
          }}
        >
          {view.site === undefined ? t.fill : t.allow}
        </Button>
        {#if view.page === "known" && !view.isFilling}
          <Button
            kind="quiet"
            onclick={() => {
              void popup.toAnotherJob();
            }}
          >
            {t.asAnother}
          </Button>
        {/if}
      </div>
    </div>
  {:else if view.is === "filled"}
    <p class="text-title font-semibold break-words">{view.form.job.title}</p>
    {#if view.form.job.company !== ""}
      <p class="break-words text-text-2">{view.form.job.company}</p>
    {/if}
    <FilledFields
      {t}
      form={view.form}
      running={view.running}
      ongo={(position: number) => {
        void popup.goTo(position);
      }}
      onuse={(position: number) => {
        void popup.use(position);
      }}
      onkeep={(position: number) => {
        void popup.keep(position);
      }}
    />
    {#if view.problem}<p class="mt-3">{t.problems[view.problem]}</p>{/if}
    <div class="mt-3 flex flex-wrap gap-2 border-t border-rule pt-3">
      <Button
        pending={view.running.includes("undo")}
        onclick={() => {
          void popup.undo();
        }}
      >
        {t.undo}
      </Button>
      {@render toForm(t.again)}
    </div>
  {:else}
    <p>{view.left.length === 0 ? t.undone : t.left}</p>
    {#if view.left.length > 0}
      <ul class="mt-1 list-disc pl-5">
        {#each view.left as { position, label } (position)}
          <li class="break-words">{label === "" ? t.unnamed(position + 1) : label}</li>
        {/each}
      </ul>
    {/if}
    <div class="mt-3">{@render toForm(t.again)}</div>
  {/if}
</div>
