<script lang="ts" generics="T extends string">
  import Icon from "./Icon.svelte";
  import { FirstLetters, move, type Option } from "./options";
  import Popover from "./Popover.svelte";

  interface Props {
    label: string;
    options: readonly Option<T>[];
    value: T;
    onselect: (value: T) => void;
    labelHidden?: boolean;
    disabled?: boolean;
    /** Without a border, for a choice inside a row or a line of text. */
    quiet?: boolean;
  }

  const {
    label,
    options,
    value,
    onselect,
    labelHidden = false,
    disabled = false,
    quiet = false,
  }: Props = $props();

  const id = $props.id();
  const letters = new FirstLetters();
  let field = $state<HTMLButtonElement>();
  let open = $state(false);
  let active = $state(0);

  const chosen = $derived(options.findIndex((option) => option.value === value));

  function show(): void {
    active = Math.max(chosen, 0);
    open = true;
  }

  function choose(index: number): void {
    open = false;
    const option = options[index];
    if (option && option.value !== value) onselect(option.value);
  }

  function onkeydown(event: KeyboardEvent): void {
    const { key } = event;
    if (letters.accepts(event)) {
      const labels = options.map((option) => option.label);
      const found = letters.find(event, labels, open ? active : chosen);
      if (!open) show();
      active = found ?? active;
    } else if (!open) {
      if (!["ArrowDown", "ArrowUp", "Enter", " "].includes(key)) return;
      show();
    } else if (key === "Enter" || key === " ") {
      choose(active);
    } else if (key === "Escape") {
      // Only the list closes, not the editor or the dialog that holds the field.
      open = false;
    } else if (key === "Tab") {
      open = false;
      return;
    } else {
      const next = move(key, active, options.length);
      if (next === undefined) return;
      active = next;
    }
    // A table around the field does not see the keys of the list.
    event.stopPropagation();
    event.preventDefault();
  }

  /** Keeps the active option in view. */
  function follow(element: HTMLElement): void {
    if (element.dataset["active"] === "true") element.scrollIntoView({ block: "nearest" });
  }
</script>

<div class="grid content-start gap-1">
  <span id="{id}-label" class={labelHidden ? "sr-only" : "text-text-2"}>{label}</span>
  <button
    bind:this={field}
    type="button"
    role="combobox"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={open ? `${id}-list` : undefined}
    aria-labelledby="{id}-label {id}-value"
    aria-activedescendant={open ? `${id}-${String(active)}` : undefined}
    {disabled}
    class={[
      "flex items-center justify-between gap-2 rounded-control text-left enabled:hover:bg-hover disabled:text-text-3",
      quiet ? "min-h-6 px-1" : "min-h-control border border-rule-strong px-2 disabled:border-rule",
    ]}
    onclick={() => {
      if (open) open = false;
      else show();
    }}
    {onkeydown}
  >
    <span id="{id}-value" class="truncate">{options[chosen]?.short ?? options[chosen]?.label ?? ""}</span>
    <span class="text-text-2"><Icon name="down" /></span>
  </button>
</div>

{#if open && field}
  <Popover anchor={field} {label} takesFocus={false} onclose={() => (open = false)}>
    <ul
      id="{id}-list"
      role="listbox"
      aria-labelledby="{id}-label"
      class="min-w-[calc(var(--anchor-width)-10px)]"
    >
      {#each options as option, index (option.value)}
        <!-- The field keeps the focus and handles the keys. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          {@attach follow}
          id="{id}-{index}"
          role="option"
          aria-selected={index === chosen}
          data-active={index === active}
          class="flex min-h-row cursor-pointer items-center gap-2 rounded-control py-1 pr-3 pl-1 data-[active=true]:bg-hover"
          onpointermove={() => (active = index)}
          onpointerdown={(event) => {
            event.preventDefault();
          }}
          onclick={() => {
            choose(index);
          }}
        >
          <span class="w-4 shrink-0">
            {#if index === chosen}<Icon name="check" />{/if}
          </span>
          {option.label}
        </li>
      {/each}
    </ul>
  </Popover>
{/if}
