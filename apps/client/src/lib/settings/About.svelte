<script lang="ts">
  import PageLink from "$lib/find/PageLink.svelte";
  import icon from "../../../src-tauri/icons/128x128.png";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Notice from "$lib/ui/Notice.svelte";
  import Select from "$lib/ui/Select.svelte";
  import SettingRow from "./SettingRow.svelte";
  import { shipped } from "./shipped.svelte";

  const t = $derived(words.t.settings.about);

  let isOpen = $state(false);
  /** Position of the part whose license shows. */
  let chosen = $state(0);

  const options = $derived(
    (shipped.credits ?? []).map(({ name }, at) => ({ value: String(at), label: name })),
  );
  const credit = $derived(shipped.credits?.[chosen]);

  function toggle(): void {
    isOpen = !isOpen;
    if (isOpen && !shipped.credits) void shipped.loadCredits();
  }
</script>

<div class="flex items-center gap-4 px-1">
  <img src={icon} alt="" class="size-14" />
  <div>
    {#if shipped.about}<p class="text-title font-semibold">{t.version(shipped.about.version)}</p>{/if}
    <p class="text-text-2">{t.license}</p>
    {#if shipped.about}<p><PageLink address={shipped.about.code} text={t.code} /></p>{/if}
  </div>
</div>
<div class="h-px shrink-0 bg-rule/50"></div>
<div>
  <Button kind="quiet" aria-expanded={isOpen} onclick={toggle}>
    <Icon name={isOpen ? "down" : "right"} />{t.show}
  </Button>
</div>
{#if isOpen && shipped.isUnread}
  <Notice>{t.unread}</Notice>
{:else if isOpen && credit}
  <SettingRow label={t.part}>
    <div class="w-72 max-w-full">
      <Select
        label={t.part}
        labelHidden
        {options}
        value={String(chosen)}
        onselect={(at: string) => {
          chosen = Number(at);
        }}
      />
    </div>
  </SettingRow>
  <p class="flex flex-wrap gap-x-4 px-1">
    <span>{credit.license}</span>
    {#if credit.address}<PageLink address={credit.address} text={credit.address} />{/if}
  </p>
  {#each credit.texts as text, at (at)}
    <p data-text class="px-1 text-note wrap-anywhere whitespace-pre-wrap text-text-2">{text}</p>
  {:else}
    <p class="px-1 text-text-2">{t.noText}</p>
  {/each}
{/if}
