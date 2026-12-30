<script module lang="ts">
  /** Something that is not in a document and can be. */
  export interface Offer {
    readonly id: string;
    readonly text: string;
    readonly lang: string;
    /** What helps to recognize it. */
    readonly about: string;
  }
</script>

<script lang="ts">
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    label: string;
    offers: readonly Offer[];
    /** Name of the action that puts one in the document. */
    action: string;
    ontake: (id: string) => void;
  }

  const { label, offers, action, ontake }: Props = $props();
  const id = $props.id();
  let isOpen = $state(false);
</script>

{#if offers.length > 0}
  <section class="pt-4">
    <button
      type="button"
      aria-expanded={isOpen}
      aria-controls={isOpen ? `${id}-list` : undefined}
      class="-ml-1 flex min-h-control items-center gap-1 rounded-control px-1 text-text-2 hover:bg-hover"
      onclick={() => (isOpen = !isOpen)}
    >
      <span class={["inline-flex", !isOpen && "-rotate-90"]}><Icon name="down" /></span>
      {label}, {offers.length}
    </button>
    {#if isOpen}
      <ul id="{id}-list" class="border-t border-rule">
        {#each offers as offer (offer.id)}
          <li class="flex items-start gap-3 border-b border-rule py-1.5">
            <div class="min-w-0 flex-1">
              <p id="{id}-{offer.id}" lang={offer.lang} class="wrap-anywhere">{offer.text}</p>
              <p class="text-note text-text-2 empty:hidden">{offer.about}</p>
            </div>
            <button
              type="button"
              aria-describedby="{id}-{offer.id}"
              class="min-h-6 shrink-0 rounded-control px-1.5 font-medium text-text-2 transition-colors hover:bg-hover hover:text-text"
              onclick={() => {
                ontake(offer.id);
              }}
            >
              {action}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}
