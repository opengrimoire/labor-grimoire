<script lang="ts">
  import PageLink from "$lib/find/PageLink.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Note from "$lib/ui/Note.svelte";
  import Select from "$lib/ui/Select.svelte";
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

<section class="mt-10 max-w-prose" aria-labelledby="about-title">
  <h2 id="about-title" class="mb-2 text-section font-semibold">{t.title}</h2>
  {#if shipped.about}<p>{t.version(shipped.about.version)}</p>{/if}
  <p class="text-text-2">{t.license}</p>
  {#if shipped.about}<p class="mt-1"><PageLink address={shipped.about.code} text={t.code} /></p>{/if}
  <div class="mt-2 -ml-3">
    <Button kind="quiet" aria-expanded={isOpen} onclick={toggle}>
      <Icon name={isOpen ? "down" : "right"} />{t.show}
    </Button>
  </div>
  {#if isOpen && shipped.isUnread}
    <div class="mt-2"><Note>{t.unread}</Note></div>
  {:else if isOpen && credit}
    <div class="mt-3 grid grid-cols-1 gap-3">
      <div class="w-72 max-w-full">
        <Select
          label={t.part}
          {options}
          value={String(chosen)}
          onselect={(at: string) => {
            chosen = Number(at);
          }}
        />
      </div>
      <p class="flex flex-wrap gap-x-4">
        <span>{credit.license}</span>
        {#if credit.address}<PageLink address={credit.address} text={credit.address} />{/if}
      </p>
      {#each credit.texts as text, at (at)}
        <p class="text-note wrap-anywhere whitespace-pre-wrap text-text-2">{text}</p>
      {:else}
        <p class="text-text-2">{t.noText}</p>
      {/each}
    </div>
  {/if}
</section>
