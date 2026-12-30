<script module lang="ts">
  export type { IconName } from "./lucide/shapes";
</script>

<script lang="ts">
  import { SHAPES, type IconName } from "./lucide/shapes";

  interface Props {
    name: IconName;
    /** The shape is full, for something that is on. */
    filled?: boolean;
  }

  const { name, filled = false }: Props = $props();

  /** Small shapes, which need a thicker line. */
  const SIMPLE: readonly IconName[] = ["more", "move", "check", "down", "right", "left", "up"];
</script>

<svg
  viewBox="0 0 24 24"
  class={[
    "size-[0.933333rem] shrink-0 stroke-current",
    filled ? "fill-current" : "fill-none",
    SIMPLE.includes(name) ? "stroke-2" : "stroke-[1.6]",
  ]}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={SHAPES[name]} />
</svg>
