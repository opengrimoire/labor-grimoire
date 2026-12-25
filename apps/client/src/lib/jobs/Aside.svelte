<script lang="ts">
  import type { CvView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    view: CvView;
    /** Puts something on the CV. */
    onkeep: (id: string) => void;
  }

  const { view, onkeep }: Props = $props();
  const t = $derived(words.t.jobs.sheet);
  const id = $props.id();
  let isOpen = $state(false);

  const names = $derived(new Map([...view.lines, ...view.others].map((thing) => [thing.id, thing.text])));
</script>

<!-- What the profile has and this CV does not, so that nothing seems lost. -->
{#if view.others.length > 0}
  <section class="pt-4">
    <button
      type="button"
      aria-expanded={isOpen}
      aria-controls={isOpen ? `${id}-list` : undefined}
      class="-ml-1 flex min-h-control items-center gap-1 rounded-control px-1 text-text-2 hover:bg-hover"
      onclick={() => (isOpen = !isOpen)}
    >
      <span class={["inline-flex", !isOpen && "-rotate-90"]}><Icon name="down" /></span>
      {t.others}, {view.others.length}
    </button>
    {#if isOpen}
      <ul id="{id}-list" class="border-t border-rule">
        {#each view.others as other (other.id)}
          <li class="flex items-start gap-3 border-b border-rule py-1.5">
            <div class="min-w-0 flex-1">
              <p id="{id}-{other.id}" lang={view.language} class="wrap-anywhere">{other.text}</p>
              <p class="text-note text-text-3 empty:hidden">
                {[
                  other.entry === null ? "" : (names.get(other.entry) ?? ""),
                  other.is_left_out ? t.leftOut : "",
                ]
                  .filter(Boolean)
                  .join(". ")}
              </p>
            </div>
            <button
              type="button"
              aria-describedby="{id}-{other.id}"
              class="min-h-6 shrink-0 rounded-control px-1 underline decoration-rule-strong underline-offset-2 hover:bg-hover"
              onclick={() => {
                onkeep(other.id);
              }}
            >
              {words.t.jobs.keep}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}
