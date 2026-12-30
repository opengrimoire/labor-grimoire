<script lang="ts">
  import { flip } from "svelte/animate";
  import { words } from "$lib/texts/index.svelte";
  import { today } from "$lib/today/store.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { returnFocus } from "$lib/ui/layers";
  import MenuList, { type MenuItem } from "$lib/ui/MenuList.svelte";
  import { move } from "$lib/ui/options";
  import Popover from "$lib/ui/Popover.svelte";
  import { tooltip } from "$lib/ui/tooltip";
  import { KEYS } from "./keys";
  import { keysText, PAGE_ICONS, placeName } from "./names";
  import PlaceField from "./PlaceField.svelte";
  import { shell } from "./shell.svelte";
  import type { Place, Tab } from "./tabs";

  /** How far the pointer moves before a tab follows it, in pixels. */
  const SLACK = 5;
  /** Tabs that have a key of their own. */
  const NUMBERED = 8;

  const t = $derived(words.t.shell);
  let strip = $state<HTMLElement>();
  /** The tab that follows the pointer. */
  let drag = $state<{
    id: number;
    from: number;
    start: number;
    step: number;
    shift: number;
    moves: boolean;
  }>();
  /** The tab with an open menu, and where the person asked for it. */
  let asked = $state<{ tab: Tab; x: number; y: number }>();
  let corner = $state<HTMLElement>();

  const tabOf = (id: number): HTMLElement | null =>
    strip?.querySelector<HTMLElement>(`[data-tab="${String(id)}"]`) ?? null;

  // With many tabs, the strip scrolls to the one that is open.
  $effect(() => {
    tabOf(shell.active.id)?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }, tab: Tab, at: number): void {
    // The middle button would begin to scroll.
    if (event.button === 1) event.preventDefault();
    if (event.button !== 0 || !event.isPrimary) return;
    shell.activate(tab.id);
    const { width } = event.currentTarget.getBoundingClientRect();
    const gap = strip ? Number.parseFloat(getComputedStyle(strip).columnGap) || 0 : 0;
    drag = { id: tab.id, from: at, start: event.clientX, step: width + gap, shift: 0, moves: false };
  }

  function onpointermove(event: PointerEvent): void {
    if (!drag) return;
    const way = event.clientX - drag.start;
    if (!drag.moves && Math.abs(way) < SLACK) return;
    const to = Math.min(Math.max(drag.from + Math.round(way / drag.step), 0), shell.list.length - 1);
    shell.move(drag.id, to);
    drag = { ...drag, moves: true, shift: way - (to - drag.from) * drag.step };
  }

  /** The arrows go through the tabs, as in every list of tabs. */
  function onkeydown(event: KeyboardEvent, tab: Tab, at: number): void {
    if (event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) return;
    if (event.key === "Delete") {
      shell.close([tab.id]);
    } else {
      const same = { ArrowLeft: "ArrowUp", ArrowRight: "ArrowDown" }[event.key] ?? event.key;
      const next = move(same, at, shell.list.length);
      if (next === undefined) return;
      shell.activateAt(next);
    }
    event.preventDefault();
    tabOf(shell.active.id)?.focus();
  }

  const items = $derived.by((): readonly MenuItem[] => {
    if (!asked) return [];
    const { id, page, job, among } = asked.tab;
    const at = shell.list.findIndex((tab) => tab.id === id);
    const others = shell.list.filter((tab) => tab.id !== id).map((tab) => tab.id);
    const right = shell.list.slice(at + 1).map((tab) => tab.id);
    return [
      {
        label: t.duplicate,
        onselect: () => {
          shell.add({ page, job, among }, { after: id });
        },
      },
      {
        label: t.closeTab,
        keys: keysText(KEYS.closeTab[0]),
        begins: true,
        disabled: others.length === 0,
        onselect: () => {
          shell.close([id]);
        },
      },
      {
        label: t.closeOthers,
        disabled: others.length === 0,
        onselect: () => {
          shell.close(others);
        },
      },
      {
        label: t.closeRight,
        disabled: right.length === 0,
        onselect: () => {
          shell.close(right);
        },
      },
      {
        label: t.reopen,
        keys: keysText(KEYS.reopenTab[0]),
        disabled: !shell.canReopen,
        onselect: () => {
          shell.reopen();
        },
      },
    ];
  });

  function hint(name: string, at: number): string {
    return at < NUMBERED ? `${name} (${keysText(`Alt+${String(at + 1)}`)})` : name;
  }

  /** Leaves the field without a choice. */
  function leave(): void {
    shell.going = undefined;
    const tab = tabOf(shell.active.id);
    if (tab) returnFocus(tab);
  }

  function choose(place: Place): void {
    if (shell.going === "new") shell.add(place);
    else shell.goHere(place);
    shell.body?.focus({ preventScroll: true });
  }
</script>

<svelte:window
  {onpointermove}
  onpointerup={() => (drag = undefined)}
  onpointercancel={() => (drag = undefined)}
/>

<div class="flex h-full min-w-0 shrink items-center gap-1 pl-1.5">
  <div
    bind:this={strip}
    role="tablist"
    aria-label={t.tabs}
    class="flex h-full min-w-0 shrink [scrollbar-width:none] items-center gap-1 overflow-x-auto overflow-y-hidden"
  >
    {#each shell.list as tab, at (tab.id)}
      {const isActive = $derived(tab.id === shell.active.id)}
      {const name = $derived(placeName(tab))}
      {const isDragged = $derived(drag?.id === tab.id && drag.moves)}
      <!-- The pointer can press the whole tab. The keyboard has the button in it. -->
      <div
        animate:flip={{ duration: isDragged ? 0 : 160 }}
        role="presentation"
        class={["@container relative h-7 w-48 min-w-8 shrink", isDragged && "z-1"]}
        onpointerdown={(event) => {
          onpointerdown(event, tab, at);
        }}
        onauxclick={(event) => {
          if (event.button === 1) shell.close([tab.id]);
        }}
        oncontextmenu={(event) => {
          event.preventDefault();
          asked = { tab, x: event.clientX, y: event.clientY };
        }}
      >
        {#if isActive && shell.going === "here"}
          <PlaceField onselect={choose} onclose={leave} />
        {:else}
          <div
            style:transform={isDragged ? `translateX(${String(drag?.shift ?? 0)}px)` : undefined}
            class={[
              "group flex h-full items-center rounded-control text-control font-medium transition-colors",
              isActive ? "bg-card text-text" : "text-text/70 hover:bg-frame-hover hover:text-text",
            ]}
          >
            <button
              {@attach tooltip(hint(name, at), name)}
              type="button"
              role="tab"
              id="tab-{tab.id}"
              data-tab={tab.id}
              aria-selected={isActive}
              aria-controls="tab-page"
              tabindex={isActive ? 0 : -1}
              class="flex h-full min-w-0 flex-1 items-center gap-1.5 rounded-control pl-2.5 text-left @max-[4rem]:justify-center @max-[4rem]:gap-0 @max-[4rem]:pl-0"
              onclick={() => {
                shell.activate(tab.id);
              }}
              onkeydown={(event) => {
                onkeydown(event, tab, at);
              }}
            >
              <Icon name={tab.job === undefined ? PAGE_ICONS[tab.page] : "document"} />
              <span class="min-w-0 truncate @max-[4rem]:sr-only">{name}</span>
              {#if tab.page === "today" && tab.job === undefined && today.count > 0}
                <span class="text-text-2 tabular-nums @max-[4rem]:sr-only">{today.count}</span>
              {/if}
            </button>
            {#if shell.list.length > 1}
              <button
                type="button"
                tabindex="-1"
                aria-hidden="true"
                class={[
                  "mr-1 grid size-5 shrink-0 place-items-center rounded-small hover:bg-text/10",
                  isActive
                    ? "opacity-70 hover:opacity-100 @max-[4.5rem]:hidden"
                    : "opacity-0 group-hover:opacity-70 hover:opacity-100 @max-[6rem]:hidden",
                ]}
                onpointerdown={(event) => {
                  event.stopPropagation();
                }}
                onclick={() => {
                  shell.close([tab.id]);
                }}
              >
                <span class="scale-85"><Icon name="close" /></span>
              </button>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>
  {#if shell.going === "new"}
    <PlaceField onselect={choose} onclose={leave} />
  {:else}
    <button
      {@attach tooltip(`${t.newTab} (${keysText(KEYS.newTab[0])})`, t.newTab)}
      type="button"
      aria-label={t.newTab}
      class="grid size-7 shrink-0 place-items-center rounded-control text-text/70 transition-colors hover:bg-frame-hover hover:text-text"
      onclick={() => (shell.going = "new")}
    >
      <Icon name="plus" />
    </button>
  {/if}
</div>

{#if asked}
  <span
    bind:this={corner}
    class="pointer-events-none fixed size-0"
    style:left="{asked.x}px"
    style:top="{asked.y}px"
  ></span>
  {#if corner}
    <Popover anchor={corner} label={t.tabMenu} takesFocus={false} onclose={() => (asked = undefined)}>
      <MenuList label={t.tabMenu} {items} onclose={() => (asked = undefined)} />
    </Popover>
  {/if}
{/if}
