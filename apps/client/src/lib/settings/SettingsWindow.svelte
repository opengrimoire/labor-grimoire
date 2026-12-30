<script lang="ts">
  import type { Component } from "svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import { SECTIONS, shell, type Section } from "$lib/shell/shell.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Icon, { type IconName } from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { openLayer, returnFocus } from "$lib/ui/layers";
  import About from "./About.svelte";
  import Documents from "./Documents.svelte";
  import Extension from "./Extension.svelte";
  import General from "./General.svelte";
  import Help from "./Help.svelte";
  import Hosts from "./Hosts.svelte";
  import Shortcuts from "./Shortcuts.svelte";
  import YourData from "./YourData.svelte";

  interface Props {
    section: Section;
  }

  const { section }: Props = $props();
  const t = $derived(words.t.settings);

  const PARTS: Readonly<Record<Section, { readonly icon: IconName; readonly Part: Component }>> = {
    general: { icon: "look", Part: General },
    documents: { icon: "document", Part: Documents },
    extension: { icon: "extension", Part: Extension },
    help: { icon: "model", Part: Help },
    connections: { icon: "connections", Part: Hosts },
    data: { icon: "data", Part: YourData },
    shortcuts: { icon: "keyboard", Part: Shortcuts },
    about: { icon: "about", Part: About },
  };
  const { Part } = $derived(PARTS[section]);
  /** Without a place on the disk, the app cannot write the extension. */
  const sections = $derived(SECTIONS.filter((one) => one !== "extension" || preferences.notKept === null));

  function close(): void {
    shell.settings = undefined;
  }

  function show(element: HTMLDialogElement): () => void {
    const before = document.activeElement;
    element.showModal();
    const leave = openLayer({ elements: [element], closesOutside: false, close });
    return () => {
      leave();
      if (before instanceof HTMLElement) returnFocus(before);
    };
  }

  /** A press beside the window closes it. The browser reports it on the dialog. */
  function onpointerdown(event: PointerEvent & { currentTarget: HTMLDialogElement }): void {
    if (event.target !== event.currentTarget) return;
    const { left, right, top, bottom } = event.currentTarget.getBoundingClientRect();
    const { clientX: x, clientY: y } = event;
    if (x < left || x > right || y < top || y > bottom) close();
  }
</script>

<dialog
  {@attach show}
  aria-labelledby="settings-title"
  class="m-auto h-[min(80dvh,44rem)] max-h-none w-[min(56rem,calc(100vw-2rem))] max-w-none flex-col overflow-hidden rounded-float border border-rule bg-card text-text shadow-[0_0_0_200vmax_var(--color-scrim)] open:flex sm:flex-row"
  oncancel={(event) => {
    event.preventDefault();
    close();
  }}
  {onpointerdown}
>
  <nav
    aria-labelledby="settings-title"
    class="flex shrink-0 flex-col gap-0.5 overflow-auto bg-panel p-2 sm:w-56 sm:py-4"
  >
    <h2
      id="settings-title"
      class="mb-2 flex items-center gap-2.5 px-3 text-control font-semibold text-text-2 max-sm:hidden"
    >
      <Icon name="settings" />{words.t.navigation.settings}
    </h2>
    <div class="flex gap-0.5 max-sm:flex-wrap sm:flex-col">
      {#each sections as one (one)}
        <button
          type="button"
          aria-current={one === section ? "true" : undefined}
          class="flex min-h-control shrink-0 items-center gap-2.5 rounded-control px-3 text-left text-control font-medium text-text-2 transition-colors hover:bg-hover hover:text-text aria-[current=true]:bg-hover aria-[current=true]:text-text"
          onclick={() => (shell.settings = one)}
        >
          <Icon name={PARTS[one].icon} />
          <!-- A narrow window has the room for one name. -->
          <span class={["whitespace-nowrap", one !== section && "max-sm:sr-only"]}>{t.sections[one]}</span>
        </button>
      {/each}
    </div>
  </nav>
  <section class="flex min-h-0 min-w-0 flex-1 flex-col" aria-labelledby="settings-section">
    <div class="flex h-tools shrink-0 items-center justify-between pt-2 pr-3 pl-6">
      <h3 id="settings-section" class="text-title font-semibold">{t.sections[section]}</h3>
      <IconButton label={t.close} keys="Esc" icon="close" onclick={close} />
    </div>
    {#key section}
      <div class="flex min-h-0 flex-1 flex-col gap-5 overflow-auto px-5 pt-3 pb-8"><Part /></div>
    {/key}
  </section>
</dialog>
