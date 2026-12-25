<script lang="ts">
  import type { CvPage } from "$lib/backend";
  import { Drawing } from "./drawing.svelte";

  interface Props {
    pages: readonly CvPage[];
  }

  const { pages }: Props = $props();
  const drawing = new Drawing();

  $effect(() => {
    void drawing.show(pages);
  });
</script>

<div class="grid gap-4">
  {#each drawing.shown as { page, image }, at (at)}
    <!-- Paper is white in both themes, because that is what the other person gets. -->
    <div
      {@attach (sheet: HTMLElement) => {
        image.className = "block size-full";
        sheet.prepend(image);
        return () => {
          image.remove();
        };
      }}
      data-page={at + 1}
      class="relative bg-white shadow-float"
      style:aspect-ratio="{page.width} / {page.height}"
    ></div>
  {/each}
</div>
