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
  <div class="border-t border-rule/50 px-1 py-2.5">
    <dt class="text-control font-medium">{use}</dt>
    <dd data-text class="mt-0.5 text-note wrap-anywhere text-text-2">{hosts.join(", ")}</dd>
  </div>
{/snippet}

<!-- Everything outside this computer that the app can ask, and for what. -->
<div>
  <p class="max-w-prose px-1 pb-3 text-text-2">{t.none}</p>
  <dl>
    {#if shipped.about}
      {@render row(t.companies, shipped.about.companies)}
      {@render row(t.search, shipped.about.search)}
    {/if}
    {@render row(t.link, [t.linkHost])}
    {#if model !== undefined}{@render row(t.model, [model])}{/if}
  </dl>
</div>
