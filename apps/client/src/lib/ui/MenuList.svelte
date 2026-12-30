<script module lang="ts">
  import type { IconName } from "./Icon.svelte";

  /** One action of a menu. */
  export interface MenuItem {
    readonly label: string;
    readonly onselect: () => void;
    readonly icon?: IconName;
    /** The keys that do the same. */
    readonly keys?: string | undefined;
    /** It is the current choice. */
    readonly isOn?: boolean;
    readonly disabled?: boolean;
    /** A line stands before it. */
    readonly begins?: boolean;
  }
</script>

<script lang="ts">
  import Icon from "./Icon.svelte";
  import { FirstLetters, move } from "./options";

  interface Props {
    label: string;
    items: readonly MenuItem[];
    onclose: () => void;
  }

  const { label, items, onclose }: Props = $props();

  const letters = new FirstLetters();
  let list = $state<HTMLElement>();

  const entries = (): HTMLElement[] => [...(list?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];

  function onkeydown(event: KeyboardEvent): void {
    const from = entries().findIndex((entry) => entry === document.activeElement);
    if (event.key === "Tab") {
      onclose();
      return;
    }
    const labels = items.map((item) => item.label);
    const next = letters.accepts(event)
      ? letters.find(event, labels, from)
      : move(event.key, from, items.length);
    if (next === undefined) return;
    event.preventDefault();
    entries()[next]?.focus();
  }

  function focusFirst(element: HTMLElement): void {
    list = element;
    entries()[0]?.focus({ preventScroll: true });
  }
</script>

<div {@attach focusFirst} role="menu" aria-label={label} tabindex="-1" class="outline-none" {onkeydown}>
  {#each items as item, at (at)}
    {#if item.begins}<div role="separator" class="mx-2 my-1.5 h-px bg-rule"></div>{/if}
    <button
      type="button"
      role="menuitem"
      tabindex="-1"
      aria-disabled={item.disabled || undefined}
      class="floating-row hover:bg-hover focus:bg-hover aria-disabled:opacity-50"
      onclick={() => {
        if (item.disabled) return;
        onclose();
        item.onselect();
      }}
    >
      {#if item.icon}<span class="text-text-2"><Icon name={item.icon} /></span>{/if}
      <span class="min-w-0 flex-1">{item.label}</span>
      {#if item.isOn}<Icon name="check" />{/if}
      {#if item.keys !== undefined}
        <span class="ms-6 text-note whitespace-nowrap text-text-2" aria-hidden="true">{item.keys}</span>
      {/if}
    </button>
  {/each}
</div>
