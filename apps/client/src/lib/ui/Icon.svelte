<script module lang="ts">
  /** Lines of each icon on a grid of 16 by 16. */
  const LINES = {
    caution: "M8 2.5 14.5 13.5H1.5ZM8 6.5V9.5M8 11.4V11.6",
    check: "M3 8.5 6.5 12 13 4.5",
    close: "M4 4 12 12M12 4 4 12",
    copy: "M5.5 5.5H13.5V13.5H5.5ZM10.5 5.5V2.5H2.5V10.5H5.5",
    down: "M4 6 8 10 12 6",
    left: "M10 4 6 8 10 12",
    menu: "M2.5 4.5H13.5M2.5 8H13.5M2.5 11.5H13.5",
    more: "M3.5 8H3.51M8 8H8.01M12.5 8H12.51",
    move: "M6 4H6.01M10 4H10.01M6 8H6.01M10 8H10.01M6 12H6.01M10 12H10.01",
    redo: "M10 3.5 13 6.5 10 9.5M13 6.5H6.5A3.5 3.5 0 0 0 6.5 13.5H8",
    right: "M6 4 10 8 6 12",
    star: "M8 2.2 9.8 5.9 13.8 6.5 10.9 9.3 11.6 13.3 8 11.4 4.4 13.3 5.1 9.3 2.2 6.5 6.2 5.9Z",
    undo: "M6 3.5 3 6.5 6 9.5M3 6.5H9.5A3.5 3.5 0 0 1 9.5 13.5H8",
    up: "M4 10 8 6 12 10",
  } as const;

  export type IconName = keyof typeof LINES;
</script>

<script lang="ts">
  interface Props {
    name: IconName;
    /** The shape is full, for something that is on. */
    filled?: boolean;
  }

  const { name, filled = false }: Props = $props();

  /** Icons that are only dots, which need a thicker line. */
  const DOTS: readonly IconName[] = ["more", "move"];
</script>

<svg
  viewBox="0 0 16 16"
  class={[
    "size-4 shrink-0 stroke-current",
    filled ? "fill-current" : "fill-none",
    DOTS.includes(name) ? "stroke-2" : "stroke-[1.5]",
  ]}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={LINES[name]} />
</svg>
