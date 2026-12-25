<script module lang="ts">
  /** Lines of each icon on a grid of 16 by 16. */
  const LINES = {
    caution: "M8 2.5 14.5 13.5H1.5ZM8 6.5V9.5M8 11.4V11.6",
    check: "M3 8.5 6.5 12 13 4.5",
    close: "M4 4 12 12M12 4 4 12",
    down: "M4 6 8 10 12 6",
    menu: "M2.5 4.5H13.5M2.5 8H13.5M2.5 11.5H13.5",
    up: "M4 10 8 6 12 10",
  } as const;

  export type IconName = keyof typeof LINES;
</script>

<script lang="ts">
  const { name }: { name: IconName } = $props();
</script>

<svg
  viewBox="0 0 16 16"
  class="size-4 shrink-0 fill-none stroke-current stroke-[1.5]"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={LINES[name]} />
</svg>
