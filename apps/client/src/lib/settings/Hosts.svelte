<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { server } from "$lib/help/server.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { shipped } from "./shipped.svelte";

  const t = $derived(words.t.settings.hosts);
  const model = $derived(
    preferences.help && server.view.state !== "none" ? server.view.server.host : undefined,
  );
</script>

{#snippet row(use: string, hosts: readonly string[])}
  <div>
    <dt>{use}</dt>
    <dd class="wrap-anywhere text-text-2">{hosts.join(", ")}</dd>
  </div>
{/snippet}

<!-- Everything outside this computer that the app can ask, and for what. -->
<section class="mt-10 max-w-prose" aria-labelledby="hosts-title">
  <h2 id="hosts-title" class="mb-2 text-section font-semibold">{t.title}</h2>
  <p class="text-text-2">{t.none}</p>
  <dl class="mt-3 grid gap-3">
    {#if shipped.about}
      {@render row(t.companies, shipped.about.companies)}
      {@render row(t.search, shipped.about.search)}
    {/if}
    {@render row(t.link, [t.linkHost])}
    {#if model !== undefined}{@render row(t.model, [model])}{/if}
  </dl>
</section>
