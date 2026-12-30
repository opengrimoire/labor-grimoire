<script lang="ts">
  import { steps } from "$lib/app/steps.svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import type { WindowFrame } from "$lib/backend";
  import { shortcutOf, type Shortcut } from "./keys";
  import { shell } from "./shell.svelte";

  interface Props {
    frame: WindowFrame;
    /** Goes to the field that takes a new job. */
    onnewjob: () => void;
  }

  const { frame, onnewjob }: Props = $props();

  /** A field whose text is not stored takes back its own letters, while it has some. */
  function keepsItsOwn(target: Element): boolean {
    const isField = target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
    return isField && target.dataset["ink"] === undefined && target.value !== "";
  }

  function search(): void {
    const field = shell.body?.querySelector<HTMLInputElement>("[data-search]");
    field?.focus();
    field?.select();
  }

  /** A menu, a date or a dialog on top of the page keeps its own keys. */
  function isOnTop(target: Element): boolean {
    return target.closest("[role=dialog], [role=menu], dialog") !== null;
  }

  const SHELL: Readonly<Record<Exclude<Shortcut, "undo" | "redo" | "tabAt">, () => void>> = {
    settings: () => (shell.settings = shell.settings === undefined ? "general" : undefined),
    shortcuts: () => (shell.settings = shell.settings === "shortcuts" ? undefined : "shortcuts"),
    theme: () => void preferences.toggleTheme(),
    newTab: () => (shell.going = "new"),
    goTo: () => (shell.going = "here"),
    closeTab: () => {
      shell.close();
    },
    reopenTab: () => {
      shell.reopen();
    },
    nextTab: () => {
      shell.step(1);
    },
    previousTab: () => {
      shell.step(-1);
    },
    lastTab: () => {
      shell.activateAt(-1);
    },
    newJob: () => {
      onnewjob();
    },
    search,
    closeWindow: () => void frame.close(),
  };

  /** These keys also work while a dialog is open. */
  const ALWAYS: readonly Shortcut[] = ["theme", "closeWindow"];

  function onkeydown(event: KeyboardEvent): void {
    const { target } = event;
    if (event.defaultPrevented || event.isComposing || !(target instanceof Element)) return;
    const shortcut = shortcutOf(event);
    if (!shortcut) return;
    const { name, at = 0 } = shortcut;
    if (name === "undo" || name === "redo") {
      if (keepsItsOwn(target) || isOnTop(target) || target.closest("[role=combobox]")) return;
      event.preventDefault();
      void steps[name]();
      return;
    }
    event.preventDefault();
    const isSettings = name === "settings" || name === "shortcuts";
    const dialogs = document.querySelectorAll("dialog[open]").length;
    // Only the settings can be open for the keys that open and close them.
    const isFree = isSettings ? dialogs <= (shell.settings === undefined ? 0 : 1) : dialogs === 0;
    if (!isFree && !ALWAYS.includes(name)) return;
    if (name === "tabAt") shell.activateAt(at);
    else SHELL[name]();
  }
</script>

<svelte:window {onkeydown} />
