<script module lang="ts">
  /** One page of the app in the navigation. */
  export interface Entry<P extends string> {
    readonly page: P;
    readonly label: string;
    /** How many things wait on the page. Zero is not shown. */
    readonly count?: number;
    /** It stands at the bottom, apart from the others. */
    readonly last?: boolean;
  }
</script>

<script lang="ts" generics="P extends string">
  import { tick, type Snippet } from "svelte";
  import IconButton from "./IconButton.svelte";
  import { returnFocus } from "./layers";
  import Popover from "./Popover.svelte";

  interface Props {
    /** Name of the navigation, and of the button that opens it. */
    label: string;
    menuLabel: string;
    entries: readonly Entry<P>[];
    current: P;
    onopen: (page: P) => void;
    children: Snippet;
  }

  const { label, menuLabel, entries, current, onopen, children }: Props = $props();

  /** Width that the navigation needs beside a page. It is in `rem`, so larger text changes the layout earlier. */
  const WIDE = matchMedia("(min-width: 56.25rem)");

  let isWide = $state(WIDE.matches);
  let main = $state<HTMLElement>();
  let button = $state<HTMLButtonElement>();
  let isOpen = $state(false);

  $effect(() => {
    const follow = (): void => {
      isWide = WIDE.matches;
      // The menu would open again by itself when the window gets narrow later.
      isOpen = false;
    };
    WIDE.addEventListener("change", follow);
    return () => {
      WIDE.removeEventListener("change", follow);
    };
  });

  async function open(page: P): Promise<void> {
    isOpen = false;
    onopen(page);
    await tick();
    // The element that opened the page may be gone.
    if (main) returnFocus(main);
  }
</script>

{#snippet links(shown: readonly Entry<P>[])}
  {#each shown as entry (entry.page)}
    <button
      type="button"
      aria-current={entry.page === current ? "page" : undefined}
      class={[
        "flex min-h-control w-full items-center gap-2 border-l-2 px-4 text-left -outline-offset-2 hover:bg-hover",
        entry.page === current ? "border-text font-semibold" : "border-transparent",
      ]}
      onclick={() => void open(entry.page)}
    >
      <span>{entry.label}</span>
      {#if entry.count}<span class="ml-auto font-normal text-text-2 tabular-nums">{entry.count}</span>{/if}
    </button>
  {/each}
{/snippet}

{#snippet navigation()}
  <nav aria-label={label} class="flex h-full w-40 flex-col py-3">
    {@render links(entries.filter(({ last }) => last !== true))}
    <div class="mt-auto pt-6">{@render links(entries.filter(({ last }) => last === true))}</div>
  </nav>
{/snippet}

<div class="flex h-dvh overflow-hidden bg-frame">
  {#if isWide}<div class="shrink-0 overflow-y-auto">{@render navigation()}</div>{/if}
  <div class="flex min-w-0 flex-1 flex-col">
    {#if !isWide}
      <header class="px-3 py-1">
        <IconButton
          label={menuLabel}
          icon="menu"
          aria-expanded={isOpen}
          attach={(element) => {
            button = element;
          }}
          onclick={() => (isOpen = !isOpen)}
        />
      </header>
      {#if isOpen && button}
        <Popover anchor={button} label={menuLabel} onclose={() => (isOpen = false)}>
          {@render navigation()}
        </Popover>
      {/if}
    {/if}
    <main bind:this={main} tabindex="-1" class="min-h-0 flex-1 overflow-auto bg-surface outline-none">
      {@render children()}
    </main>
  </div>
</div>
