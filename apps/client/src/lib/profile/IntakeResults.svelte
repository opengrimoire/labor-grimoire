<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { intake } from "./intake.svelte";

  const t = $derived(words.t.start);
  const { phase } = $derived(intake);
</script>

<!-- What the app does with a file, and what happened to the ones that changed nothing. -->
<div role="status">
  {#if phase.is === "reading"}
    <p class="late text-text-2 wrap-anywhere">{t.reading} {phase.name}</p>
  {:else if phase.is === "ended"}
    <div class="grid gap-1">
      {#each phase.results as { name, outcome }, index (index)}
        <p class="flex gap-2">
          {#if outcome !== "known"}
            <span class="mt-0.5 shrink-0 text-text-2"><Icon name="caution" /></span>
          {/if}
          <span class="wrap-anywhere">
            {#if name !== ""}<span class="font-semibold">{name}</span><br />{/if}
            {t.outcomes[outcome]}
          </span>
        </p>
      {/each}
    </div>
  {/if}
</div>
