<script lang="ts" generics="T extends string">
  import Icon, { type IconName } from "./Icon.svelte";

  interface Props {
    /** Name of the group, for a screen reader. */
    label: string;
    parts: readonly { readonly value: T; readonly label: string; readonly icon?: IconName }[];
    value: T;
    onselect: (value: T) => void;
  }

  const { label, parts, value, onselect }: Props = $props();
</script>

<!-- The parts of one page. One of them shows at a time. -->
<div role="group" aria-label={label} class="flex min-w-0 flex-wrap items-center gap-0.5">
  {#each parts as part (part.value)}
    <button
      type="button"
      aria-pressed={part.value === value}
      class="inline-flex min-h-control items-center gap-1.5 rounded-control px-2.5 text-control font-medium text-text-2 transition-colors hover:bg-hover hover:text-text aria-pressed:bg-hover aria-pressed:text-text"
      onclick={() => {
        onselect(part.value);
      }}
    >
      {#if part.icon}<Icon name={part.icon} />{/if}{part.label}
    </button>
  {/each}
</div>
