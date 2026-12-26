<script lang="ts">
  import type { Language } from "$lib/backend/profile";
  import { showDay } from "$lib/jobs/days";
  import Button from "$lib/ui/Button.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import type { FoundJob } from "./messages";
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
  const details = $derived(view.is === "found" ? detailsOf(view.job) : "");

  /** What the person wrote over the fields of the page. */
  let written = $state<{ title?: string; company?: string }>({});

  /** The rest of what the page says about the job, because the app gets it too. */
  function detailsOf({ place, salary, contract, posted }: FoundJob): string {
    const day = posted === "" ? "" : t.posted(showDay(posted, language));
    return [place, salary, contract, day].filter((text) => text !== "").join(" · ");
  }
</script>

<div class="p-4" aria-live="polite">
  {#if view.is === "old"}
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
      <div><Button kind="main" type="submit" pending={view.isSaving}>{t.save}</Button></div>
    </form>
  {:else if view.is === "saved"}
    <p class="font-semibold break-words">{view.title}</p>
    <p class="mt-1">{view.isNew ? t.saved : t.known}</p>
  {:else if view.is === "waits"}
    <p>{t.waits}</p>
  {/if}
</div>
