<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  interface Props {
    children: Snippet;
    /** What the person can do about it. */
    actions?: Snippet;
    icon?: IconName;
    /** With the smaller text of a detail, beside something else. */
    small?: boolean;
  }

  const { children, actions, icon = "caution", small = false }: Props = $props();
</script>

<!-- One row that tells something: a quiet icon, plain words and their actions. It has no box and no color. -->
<div class={["flex flex-wrap items-center gap-x-3 gap-y-1", small && "text-note text-text-2"]}>
  <p class="flex max-w-prose min-w-0 items-start gap-2">
    <span class={["shrink-0 text-text-2", small ? "mt-px" : "mt-0.5"]}><Icon name={icon} /></span>
    <span class="min-w-0 wrap-anywhere">{@render children()}</span>
  </p>
  {@render actions?.()}
</div>
