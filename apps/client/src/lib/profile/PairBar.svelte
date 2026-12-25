<script lang="ts">
  import { LANGUAGES, type Language } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Select from "$lib/ui/Select.svelte";
  import type { Sheet } from "./sheet.svelte";

  const { sheet }: { sheet: Sheet } = $props();
  const t = $derived(words.t.profile.pair);
  const { pair } = $derived(sheet);
  const [first, second] = $derived(pair.languages);

  /** What the page can leave out. A language where nothing is missing is not a choice. */
  const options = $derived([
    { value: "" as const, label: t.everything },
    ...LANGUAGES.map((language) => ({ language, count: pair.count(language) }))
      .filter(({ language, count }) => count > 0 || pair.only === language)
      .map(({ language, count }) => ({
        value: language,
        label: `${t.without[language]} (${String(count)})`,
      })),
  ]);
</script>

<!-- The names stand above the columns of the lines, so the space at both sides is the same. -->
{#if first && second}
  <div
    class="pointer-events-auto mb-3 grid gap-x-6 border-b border-rule bg-surface pr-6 pb-1 pl-2.5 @min-[28rem]/cell:grid-cols-2"
  >
    <div class="flex min-w-0 items-center justify-between gap-2">
      <span class="font-semibold">{t.languages[first]}</span>
      {#if options.length > 1}
        <Select
          label={t.show}
          labelHidden
          quiet
          {options}
          value={pair.only ?? ""}
          onselect={(value: Language | "") => {
            pair.show(value === "" ? undefined : value);
          }}
        />
      {/if}
    </div>
    <div class="flex min-w-0 items-center justify-between gap-2 text-text-2">
      <span class="font-semibold">{t.languages[second]}</span>
      <IconButton
        label={t.close}
        icon="close"
        small
        onclick={() => {
          pair.close();
          void sheet.keepFocus();
        }}
      />
    </div>
  </div>
{/if}
