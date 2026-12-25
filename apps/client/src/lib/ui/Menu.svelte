<script module lang="ts">
  /** One action of a menu. */
  export interface MenuItem {
    readonly label: string;
    readonly onselect: () => void;
  }
</script>

<script lang="ts">
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";
  import { FirstLetters, move } from "./options";
  import Popover from "./Popover.svelte";

  interface Props {
    label: string;
    items: readonly MenuItem[];
    kind?: "main" | "plain" | "quiet";
    disabled?: boolean;
  }

  const { label, items, kind = "plain", disabled = false }: Props = $props();

  const letters = new FirstLetters();
  let button = $state<HTMLButtonElement>();
  let list = $state<HTMLElement>();
  let open = $state(false);

  const entries = (): HTMLElement[] => [...(list?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];

  function onkeydown(event: KeyboardEvent): void {
    const from = entries().findIndex((entry) => entry === document.activeElement);
    if (event.key === "Tab") {
      open = false;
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

<Button
  attach={(element) => {
    button = element;
  }}
  {kind}
  {disabled}
  aria-haspopup="menu"
  aria-expanded={open}
  onclick={() => (open = !open)}
  onkeydown={(event) => {
    if (event.key !== "ArrowDown" || open) return;
    event.preventDefault();
    open = true;
  }}
>
  {label}<Icon name="down" />
</Button>

{#if open && button}
  <Popover anchor={button} {label} takesFocus={false} onclose={() => (open = false)}>
    <div {@attach focusFirst} role="menu" aria-label={label} tabindex="-1" {onkeydown}>
      {#each items as item (item.label)}
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          class="block min-h-row w-full rounded-control px-3 py-1 text-left -outline-offset-2 hover:bg-hover focus:bg-hover"
          onclick={() => {
            open = false;
            item.onselect();
          }}
        >
          {item.label}
        </button>
      {/each}
    </div>
  </Popover>
{/if}
