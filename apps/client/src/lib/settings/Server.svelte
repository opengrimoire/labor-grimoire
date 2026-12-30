<script lang="ts">
  import { untrack } from "svelte";
  import { sayServer, server } from "$lib/help/server.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Select from "$lib/ui/Select.svelte";
  import ServerForm from "./ServerForm.svelte";

  const t = $derived(words.t.help.server);
  const { view } = $derived(server);

  /** The person wants to write the key again. */
  let isChanging = $state(false);
  const hasForm = $derived(view.state === "none" || view.state === "key_missing" || isChanging);
  /** The chosen model is an option too when the service does not list it any more. */
  const options = $derived.by(() => {
    const chosen = view.state === "ready" ? [view.model] : [];
    const isListed = server.models.some(({ id }) => id === chosen[0]?.id);
    return [...(isListed ? [] : chosen), ...server.models].map(({ id, name }) => ({
      value: id,
      label: name,
    }));
  });

  /** Goes back to what is connected, without the problem of the last try. */
  const oncancel = (): void => {
    isChanging = false;
    void server.load();
  };

  $effect(() => {
    untrack(() => void server.load());
  });
</script>

<section class="px-1" aria-labelledby="server-title">
  <h4 id="server-title" class="mb-1 text-control font-medium">{t.title}</h4>
  {#if view.state === "none"}
    <p class="max-w-prose text-note text-text-2">{t.about}</p>
  {:else if view.state === "key_missing"}
    <p>{t.missing(view.server.host)}</p>
  {:else}
    <p>
      {t.connected(view.server.host)}
      {#if view.server.key !== "none"}<span class="text-text-2">{t.places[view.server.key]}</span>{/if}
    </p>
  {/if}

  {#if hasForm}
    {#key view.state}
      <ServerForm
        server={view.state === "none" ? undefined : view.server}
        {...isChanging && { oncancel }}
        onconnected={() => (isChanging = false)}
      />
    {/key}
  {:else}
    {#if server.models.length > 0}
      <div class="mt-3 max-w-80">
        <Select
          label={t.model}
          {options}
          value={view.state === "ready" ? view.model.id : ""}
          onselect={(id: string) => void server.choose(id)}
        />
      </div>
    {:else if view.state === "ready"}
      <p class="mt-3"><span class="text-text-2">{t.model}:</span> {view.model.name}</p>
    {:else if !server.isBusy && server.trouble === undefined}
      <p class="mt-3">{t.noModels}</p>
    {/if}
    {#if server.trouble}<p role="alert" class="mt-3">{sayServer(t, server.trouble)}</p>{/if}
    <div class="mt-4 flex flex-wrap gap-2">
      {#if server.models.length === 0}
        <Button pending={server.isBusy} onclick={() => void server.list()}>
          {view.state === "ready" ? t.changeModel : t.showModels}
        </Button>
      {/if}
      <Button onclick={() => (isChanging = true)}>{t.changeKey}</Button>
      <Button kind="quiet" pending={server.isBusy} onclick={() => void server.disconnect()}>
        {t.disconnect}
      </Button>
    </div>
  {/if}
  {#if server.isKeyLeft}<p role="alert" class="mt-3">{t.keyLeft}</p>{/if}
</section>
