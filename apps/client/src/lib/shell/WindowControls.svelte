<script lang="ts">
  import type { WindowFrame } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { tooltip } from "$lib/ui/tooltip";
  import { KEYS } from "./keys";
  import { keysText } from "./names";

  interface Props {
    frame: WindowFrame;
    /** The window fills the screen. */
    isMaximized: boolean;
  }

  const { frame, isMaximized }: Props = $props();
  const t = $derived(words.t.shell);

  const buttons = $derived([
    { icon: "minus", label: t.minimize, act: () => frame.minimize() },
    {
      icon: isMaximized ? "restore" : "square",
      label: isMaximized ? t.restore : t.maximize,
      act: () => frame.toggleMaximized(),
    },
    { icon: "close", label: t.close, keys: KEYS.closeWindow[0], act: () => frame.close() },
  ] as const);
</script>

<div class="flex shrink-0 items-center gap-0.5 pr-1.5">
  {#each buttons as button (button.icon === "restore" ? "square" : button.icon)}
    <button
      type="button"
      aria-label={button.label}
      class={[
        "grid size-7 place-items-center rounded-control text-text/70 transition-colors",
        button.icon === "close"
          ? "hover:bg-danger hover:text-on-danger"
          : "hover:bg-frame-hover hover:text-text",
      ]}
      {@attach tooltip(
        "keys" in button ? `${button.label} (${keysText(button.keys)})` : button.label,
        button.label,
      )}
      onclick={() => void button.act()}
    >
      <Icon name={button.icon} />
    </button>
  {/each}
</div>
