<script lang="ts">
  import { untrack } from "svelte";
  import { DIALECTS, type Dialect, type ServerInfo } from "$lib/backend";
  import { sayServer, server as store } from "$lib/help/server.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Select from "$lib/ui/Select.svelte";
  import TextField from "$lib/ui/TextField.svelte";

  interface Props {
    /** The server that the app knows already. */
    server: ServerInfo | undefined;
    onconnected: () => void;
    oncancel?: () => void;
  }

  const { server, onconnected, oncancel }: Props = $props();
  const t = $derived(words.t.help.server);

  /** The usual addresses, only as an example in the empty field. */
  const EXAMPLES: Record<Dialect, string> = {
    compatible: "https://api.openai.com/v1",
    anthropic: "https://api.anthropic.com",
  };
  const ABOUT_ADDRESS = ["address", "not_safe", "not_found", "unreadable", "unreachable"];
  const ABOUT_KEY = ["no_key", "key", "key_gone", "key_locked"];

  let dialect = $state<Dialect>(untrack(() => server?.dialect ?? "compatible"));
  let address = $state(untrack(() => server?.address ?? ""));
  let key = $state("");

  const isKept = $derived(
    store.view.state !== "key_missing" &&
      server !== undefined &&
      server.key !== "none" &&
      server.dialect === dialect &&
      server.address === address.trim(),
  );
  const trouble = $derived(store.trouble && sayServer(t, store.trouble));
  const place = $derived.by(() => {
    const why = typeof store.trouble === "object" ? store.trouble.why : "";
    if (ABOUT_ADDRESS.includes(why)) return "address";
    return ABOUT_KEY.includes(why) ? "key" : "form";
  });

  async function connect(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!(await store.connect({ dialect, address, key }))) return;
    key = "";
    onconnected();
  }
</script>

<form class="mt-3 grid max-w-96 grid-cols-1 gap-4" onsubmit={(event) => void connect(event)}>
  <Select
    label={t.dialect}
    options={DIALECTS.map((value) => ({ value, label: t.dialects[value] }))}
    value={dialect}
    onselect={(chosen: Dialect) => (dialect = chosen)}
  />
  <TextField
    label={t.address}
    placeholder={EXAMPLES[dialect]}
    note={dialect === "compatible" ? t.addressNote : undefined}
    error={place === "address" ? trouble : undefined}
    spellcheck={false}
    bind:value={address}
  />
  <TextField
    label={t.key}
    type="password"
    note={isKept ? t.keyKept : t.keyNote}
    error={place === "key" ? trouble : undefined}
    bind:value={key}
  />
  {#if place === "form" && trouble}<p role="alert">{trouble}</p>{/if}
  <div class="flex flex-wrap gap-2">
    <Button type="submit" pending={store.isBusy}>{t.connect}</Button>
    {#if server && store.view.state === "key_missing"}
      <Button kind="quiet" onclick={() => void store.disconnect()}>{t.disconnect}</Button>
    {/if}
    {#if oncancel}<Button kind="quiet" onclick={oncancel}>{t.cancel}</Button>{/if}
  </div>
</form>
