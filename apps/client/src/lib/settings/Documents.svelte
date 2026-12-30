<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { PAPERS, type Paper } from "$lib/backend";
  import { countries } from "$lib/profile/countries";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Select from "$lib/ui/Select.svelte";
  import SettingRow from "./SettingRow.svelte";

  /** The page of the country is the usual one, and the core knows it. */
  const USUAL = "usual";

  const t = $derived(words.t.settings);
  const country = $derived(profile.view?.dossier.profile.person.country);
</script>

{#if country !== undefined}
  <SettingRow label={t.country}>
    <div class="w-64 max-w-full">
      <Select
        label={t.country}
        labelHidden
        options={[{ value: "", label: t.noCountry }, ...countries(words.locale)]}
        value={country}
        onselect={(text: string) =>
          void profile.change(() => [{ change: "write_detail", detail: "country", text }])}
      />
    </div>
  </SettingRow>
{/if}
<SettingRow label={t.paper}>
  <div class="w-64 max-w-full">
    <Select
      label={t.paper}
      labelHidden
      options={[
        { value: USUAL, label: t.papers.usual },
        ...PAPERS.map((value) => ({ value, label: t.papers[value] })),
      ]}
      value={preferences.paper ?? USUAL}
      onselect={(paper: Paper | typeof USUAL) => void preferences.choosePaper(paper === USUAL ? null : paper)}
    />
  </div>
</SettingRow>
