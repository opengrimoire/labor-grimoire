<script module lang="ts">
  /** One action of a menu. */
  export interface MenuItem {
    readonly label: string;
    readonly onselect: () => void;
  }
</script>

<script lang="ts">
  import Button from "./Button.svelte";
  import Dot from "./Dot.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import IconButton from "./IconButton.svelte";
  import { FirstLetters, move } from "./options";
  import Popover from "./Popover.svelte";
  import type { DotShape } from "./shapes";

  interface Props {
    label: string;
    items: readonly MenuItem[];
    kind?: "main" | "plain" | "quiet";
    disabled?: boolean;
    /** The last action still runs. The button keeps its label, its width and the focus. */
    pending?: boolean;
    /** A small button with only this icon opens the menu, for the actions of one line. */
    icon?: IconName;
    /** The label is a state, and this is its shape. */
    shape?: DotShape;
    /** The pointer can also move the line with the button. */
    handle?: boolean;
    /** A menu in a table is only reachable from its row. */
    tabindex?: 0 | -1;
  }

  const {
    label,
    items,
    kind = "plain",
    disabled = false,
    pending = false,
    icon,
    shape,
    handle = false,
    tabindex = 0,
  }: Props = $props();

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

  function keep(element: HTMLButtonElement): void {
    button = element;
  }

  const toggle = $derived({
    disabled,
    tabindex,
    "aria-haspopup": "menu",
    "aria-expanded": open,
    onclick: () => (open = !open),
    onkeydown: (event: KeyboardEvent) => {
      if (event.key !== "ArrowDown" || open || pending) return;
      event.preventDefault();
      open = true;
    },
  } as const);

  function focusFirst(element: HTMLElement): void {
    list = element;
    entries()[0]?.focus({ preventScroll: true });
  }
</script>

{#if icon}
  <IconButton {...toggle} {label} {icon} small attach={keep} data-handle={handle ? "" : undefined} />
{:else}
  <Button {...toggle} {kind} {pending} attach={keep}>
    {#if shape}<Dot {shape} />{/if}<span class={[shape && "whitespace-nowrap"]}>{label}</span><Icon
      name="down"
    />
  </Button>
{/if}

{#if open && button}
  <Popover anchor={button} {label} takesFocus={false} onclose={() => (open = false)}>
    <div {@attach focusFirst} role="menu" aria-label={label} tabindex="-1" {onkeydown}>
      {#each items as item, at (at)}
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
