<script lang="ts">
  import type { Snippet } from "svelte";
  import type { IconName } from "$lib/ui/Icon.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { shell } from "./shell.svelte";

  interface Props {
    title: string;
    icon?: IconName;
    /** Beside the title, for example the parts of the page. */
    start?: Snippet;
    /** Search and actions, at the end of the row. */
    tools?: Snippet;
    /** Under the part that scrolls. */
    foot?: Snippet;
    /** The content has its own margins, or a table that goes to both sides. */
    wide?: boolean;
    /** The content has its own parts that scroll. */
    fills?: boolean;
    children: Snippet;
  }

  const { title, icon, start, tools, foot, wide = false, fills = false, children }: Props = $props();
</script>

<!-- One page in a tab: a row of tools without a line under it, and what scrolls. -->
<div class="flex h-full min-h-0 flex-col">
  <div class="flex min-h-tools shrink-0 flex-wrap items-center gap-x-3 gap-y-1 px-3 py-1">
    <h1 tabindex="-1" class="flex min-w-0 items-center gap-2 pl-2 text-title font-semibold outline-none">
      {#if icon}<span class="text-text-2"><Icon name={icon} /></span>{/if}
      <span class="truncate">{title}</span>
    </h1>
    {@render start?.()}
    <div class="ml-auto flex min-w-0 flex-wrap items-center gap-1">{@render tools?.()}</div>
  </div>
  <div
    {@attach fills ? undefined : shell.scrolls}
    tabindex="-1"
    data-scrolls
    class={[
      "min-h-0 flex-1 outline-none",
      fills ? "flex flex-col" : "overflow-auto",
      !wide && "px-5 pt-2 pb-10",
    ]}
  >
    {@render children()}
  </div>
  {@render foot?.()}
</div>
