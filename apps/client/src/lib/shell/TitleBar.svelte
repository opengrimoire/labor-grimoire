<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { steps } from "$lib/app/steps.svelte";
  import type { WindowFrame } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { KEYS } from "./keys";
  import { keysText } from "./names";
  import { shell } from "./shell.svelte";
  import TabStrip from "./TabStrip.svelte";
  import WindowControls from "./WindowControls.svelte";

  interface Props {
    frame: WindowFrame;
    isMaximized: boolean;
  }

  const { frame, isMaximized }: Props = $props();
  const t = $derived(words.t.shell);

  /** Time that the wheel rests after it changed the tab, in milliseconds. */
  const WHEEL_REST = 200;
  let lastWheel = -Infinity;

  function onwheel(event: WheelEvent): void {
    const way = event.deltaY || event.deltaX;
    if (way === 0 || event.ctrlKey || event.timeStamp - lastWheel < WHEEL_REST) return;
    lastWheel = event.timeStamp;
    shell.step(way > 0 ? 1 : -1);
  }

  /** The empty part of the bar moves the window, as the bar of the system does. */
  function onmousedown(event: MouseEvent): void {
    if (event.button !== 0 || !(event.target instanceof Element)) return;
    if (event.target.closest("button, input, [role=presentation], [popover]")) return;
    event.preventDefault();
    void (event.detail === 2 ? frame.toggleMaximized() : frame.move());
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="flex h-bar w-full shrink-0 items-center bg-frame" {onwheel} {onmousedown}>
  <TabStrip />
  <div class="min-w-8 flex-1 self-stretch"></div>
  <div class="flex shrink-0 items-center gap-0.5">
    <IconButton
      framed
      label={words.t.steps.undo}
      keys={keysText(KEYS.undo[0])}
      icon="undo"
      disabled={!steps.canUndo}
      onclick={() => void steps.undo()}
    />
    <IconButton
      framed
      label={words.t.steps.redo}
      keys={keysText(KEYS.redo[0])}
      icon="redo"
      disabled={!steps.canRedo}
      onclick={() => void steps.redo()}
    />
    <IconButton
      framed
      label={preferences.isDark ? t.light : t.dark}
      keys={keysText(KEYS.theme[0])}
      icon={preferences.isDark ? "sun" : "moon"}
      onclick={() => void preferences.toggleTheme()}
    />
    <IconButton
      framed
      label={words.t.navigation.settings}
      keys={keysText(KEYS.settings[0])}
      icon="settings"
      aria-haspopup="dialog"
      aria-expanded={shell.settings !== undefined}
      onclick={() => (shell.settings = "general")}
    />
  </div>
  <WindowControls {frame} {isMaximized} />
</header>
