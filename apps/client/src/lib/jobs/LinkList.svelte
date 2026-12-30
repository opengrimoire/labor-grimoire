<script lang="ts">
  import { tick } from "svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { endText, shownLink } from "./link";
  import { reading, type LinkEnd } from "./reading.svelte";
  import { jobs } from "./store.svelte";

  interface Props {
    /** Where the keyboard goes when the link that had it is gone. */
    onleave: () => void;
  }

  const { onleave }: Props = $props();
  const t = $derived(words.t.jobs.links);

  /** Another try can only help when the reason can pass. */
  function canPass({ why }: LinkEnd): boolean {
    return why === "busy" || why === "unreachable" || why === "not_saved";
  }

  async function again(link: string): Promise<void> {
    await reading.add([link]);
    await tick();
    if (document.activeElement === document.body) onleave();
  }
</script>

{#if reading.links.length > 0}
  <ul aria-label={t.label} class="w-full max-w-prose divide-y divide-rule border-y border-rule">
    {#each reading.links as { link, isReading, end } (link)}
      <li class="flex items-start gap-2 py-2">
        <div class="grid min-w-0 flex-1 gap-1">
          <span class="line-clamp-2 break-all">{shownLink(link)}</span>
          {#if end && !isReading}
            <span class="flex gap-1.5 text-note text-text-2">
              {#if end.why !== "known"}
                <span class="shrink-0 text-text-2"><Icon name="caution" /></span>
              {/if}
              {endText(t, end)}
            </span>
          {:else}
            <span class="text-note text-text-2">{t.reading}</span>
          {/if}
        </div>
        {#if end?.why === "known"}
          <Button
            kind="quiet"
            onclick={() => {
              reading.remove(link);
              void jobs.open(end.id);
            }}
          >
            {t.open}
          </Button>
        {:else if end && canPass(end)}
          <Button kind="quiet" pending={isReading} onclick={() => void again(link)}>{t.again}</Button>
        {/if}
        <IconButton
          label={t.remove}
          icon="close"
          onclick={() => {
            reading.remove(link);
            onleave();
          }}
        />
      </li>
    {/each}
  </ul>
{/if}
