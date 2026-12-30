<script lang="ts">
  import type { Edge, WindowFrame } from "$lib/backend";

  const { frame }: { frame: WindowFrame } = $props();

  // The corners come last, so they are over the ends of the sides.
  const EDGES: readonly { readonly edge: Edge; readonly place: string }[] = [
    { edge: "North", place: "inset-x-0 top-0 h-1 cursor-ns-resize" },
    { edge: "South", place: "inset-x-0 bottom-0 h-1 cursor-ns-resize" },
    { edge: "West", place: "inset-y-0 left-0 w-1 cursor-ew-resize" },
    { edge: "East", place: "inset-y-0 right-0 w-1 cursor-ew-resize" },
    { edge: "NorthWest", place: "top-0 left-0 size-3 cursor-nwse-resize" },
    { edge: "NorthEast", place: "top-0 right-0 size-3 cursor-nesw-resize" },
    { edge: "SouthWest", place: "bottom-0 left-0 size-3 cursor-nesw-resize" },
    { edge: "SouthEast", place: "right-0 bottom-0 size-3 cursor-nwse-resize" },
  ];
</script>

<!-- The system draws no frame around the window, so its edges are ours. -->
<div class="pointer-events-none fixed inset-0 z-50" aria-hidden="true">
  {#each EDGES as { edge, place } (edge)}
    <div
      role="presentation"
      class={["pointer-events-auto absolute", place]}
      onpointerdown={(event) => {
        if (!event.isPrimary || event.button !== 0) return;
        event.preventDefault();
        void frame.resize(edge);
      }}
    ></div>
  {/each}
</div>
