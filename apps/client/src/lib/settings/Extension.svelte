<script lang="ts">
  import { untrack } from "svelte";
  import { copy } from "$lib/app/copy";
  import type { Browser, BrowserState } from "$lib/backend";
  import { showDay } from "$lib/jobs/days";
  import { jobs } from "$lib/jobs/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Dot from "$lib/ui/Dot.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import type { DotShape } from "$lib/ui/shapes";
  import { extension } from "./browsers.svelte";

  const t = $derived(words.t.settings.extension);

  /** Names of products, which no language changes. */
  const NAMES: Record<Browser, string> = {
    chrome: "Google Chrome",
    chromium: "Chromium",
    brave: "Brave",
    edge: "Microsoft Edge",
  };
  /** Where each browser has its extensions. A page cannot open these addresses, so the person copies them. */
  const ADDRESSES: Record<Browser, string> = {
    chrome: "chrome://extensions",
    chromium: "chrome://extensions",
    brave: "brave://extensions",
    edge: "edge://extensions",
  };
  const SHAPES: Record<BrowserState["is"], DotShape> = {
    apart: "ended",
    found: "empty",
    failed: "empty",
    ready: "half",
    seen: "done",
  };

  /** The last text that the person copied, and whether it is on the clipboard. */
  let last = $state.raw<{ readonly text: string; readonly isCopied: boolean }>();

  const folder = $derived(extension.view?.folder ?? null);
  const browsers = $derived(extension.view?.browsers ?? []);
  /** The person wants the steps for a browser that already spoke, for example after they removed the extension there. */
  let isAgain = $state(false);
  const waiting = $derived(
    browsers.filter(({ state }) => state.is === "ready" || (isAgain && state.is === "seen")),
  );
  /** Something is left that the app can do by itself. */
  const canConnect = $derived(
    folder === null || browsers.some(({ state }) => state.is === "found" || state.is === "failed"),
  );

  // The extension can speak for the first time while the person looks at the page.
  $effect(() => {
    if (jobs.visits >= 0) untrack(() => void extension.look());
  });

  function about(state: BrowserState): string {
    return state.is === "seen" ? t.seen(showDay(state.on, words.locale)) : t.states[state.is];
  }
</script>

<!-- A browser can be new since the person left the window. -->
<svelte:window onfocus={() => void extension.look()} />

{#snippet copied(text: string, name: string)}
  <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
    <code class="min-w-0 font-sans break-all select-all">{text}</code>
    <Button
      kind="quiet"
      aria-label={name}
      onclick={async () => {
        last = { text, isCopied: await copy(text) };
      }}
    >
      {last?.text === text && last.isCopied ? t.copied : t.copy}
    </Button>
  </div>
{/snippet}

{#if extension.view}
  <section class="mt-10 max-w-prose" aria-labelledby="extension-title">
    <h2 id="extension-title" class="mb-2 text-section font-semibold">{t.title}</h2>
    <p class="text-text-2">{t.about}</p>

    {#if browsers.length === 0}
      <p class="mt-4">{t.none}</p>
    {:else}
      <ul class="mt-4 border-t border-rule">
        {#each browsers as { browser, state } (browser)}
          <li class="flex flex-wrap items-baseline gap-x-2 border-b border-rule py-2">
            <Dot shape={SHAPES[state.is]} />
            <span class="w-36">{NAMES[browser]}</span>
            <span class="min-w-0 flex-1 basis-56 text-text-2">{about(state)}</span>
          </li>
        {/each}
      </ul>
    {/if}

    {#if folder !== null && waiting.length > 0}
      <ol class="mt-4 grid list-decimal gap-3 pl-5">
        <li>
          {t.steps.open}
          {#each new Set(waiting.map(({ browser }) => ADDRESSES[browser])) as address (address)}
            {@render copied(address, t.copyAddress(address))}
          {/each}
        </li>
        <li>{t.steps.mode}</li>
        <li>
          {t.steps.load}
          {@render copied(folder, t.copyFolder)}
        </li>
      </ol>
    {/if}

    <div class="mt-4 flex flex-wrap gap-2">
      {#if canConnect && browsers.length > 0}
        <Button pending={extension.doing === "connecting"} onclick={() => void extension.connect()}>
          {folder === null ? t.add : t.connect}
        </Button>
      {/if}
      {#if folder !== null && waiting.length > 0}
        <Button onclick={() => void extension.show()}>{t.show}</Button>
      {:else if browsers.some(({ state }) => state.is === "seen")}
        <Button kind="quiet" onclick={() => (isAgain = true)}>{t.again}</Button>
      {/if}
    </div>
  </section>
{/if}

<div role="status" class="max-w-prose">
  {#if last && !last.isCopied}<p class="mt-2">{t.uncopied}</p>{/if}
  {#if extension.doing !== "nothing" && extension.doing !== "connecting"}
    <p class="mt-2 flex gap-2">
      <span class="mt-0.5 text-caution"><Icon name="caution" /></span>
      {t.problems[extension.doing]}
    </p>
  {/if}
</div>
