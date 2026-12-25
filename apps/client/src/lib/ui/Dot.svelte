<script lang="ts">
  import type { DotShape } from "./shapes";

  const { shape }: { shape: DotShape } = $props();
</script>

<svg viewBox="0 0 10 10" class="size-2.5 shrink-0 self-center fill-none stroke-current" aria-hidden="true">
  <circle cx="5" cy="5" r="4" class={["stroke-[1.4]", shape === "full" && "fill-current"]} />
  {#if shape === "inner"}<circle cx="5" cy="5" r="1.6" class="fill-current stroke-none" />{/if}
  {#if shape === "half"}<path d="M5 1A4 4 0 0 0 5 9Z" class="fill-current stroke-none" />{/if}
</svg>
