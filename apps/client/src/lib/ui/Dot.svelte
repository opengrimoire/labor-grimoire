<script lang="ts">
  import type { DotShape } from "./shapes";

  const { shape }: { shape: DotShape } = $props();

  /** The shapes that are only a line. */
  const LINES: Partial<Record<DotShape, string>> = {
    done: "M1.5 5.4 4 8 8.5 2.4",
    talk: "M1 1.5h8v5H5.2L3 8.7V6.5H1Z",
    ended: "M1.5 5h7",
  };
  const line = $derived(LINES[shape]);
</script>

<svg
  viewBox="0 0 10 10"
  class="size-2.5 shrink-0 self-center fill-none stroke-current stroke-[1.4]"
  aria-hidden="true"
>
  {#if line}
    <path d={line} />
  {:else}
    <circle cx="5" cy="5" r="4" class={[shape === "full" && "fill-current"]} />
    {#if shape === "inner"}<circle cx="5" cy="5" r="1.6" class="fill-current stroke-none" />{/if}
    {#if shape === "half"}<path d="M5 1A4 4 0 0 0 5 9Z" class="fill-current stroke-none" />{/if}
  {/if}
</svg>
