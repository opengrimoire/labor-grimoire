<script module lang="ts">
  export type { MenuItem } from "./MenuList.svelte";
</script>

<script lang="ts">
  import Button from "./Button.svelte";
  import Dot from "./Dot.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import IconButton from "./IconButton.svelte";
  import MenuList, { type MenuItem } from "./MenuList.svelte";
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

  let button = $state<HTMLButtonElement>();
  let open = $state(false);

  function close(): void {
    open = false;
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
  <Popover anchor={button} {label} takesFocus={false} onclose={close}>
    <MenuList {label} {items} onclose={close} />
  </Popover>
{/if}
