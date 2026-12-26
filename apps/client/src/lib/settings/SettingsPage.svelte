<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { LANGUAGES, PAPERS, THEMES, type Language, type Paper, type Theme } from "$lib/backend";
  import { jobs } from "$lib/jobs/store.svelte";
  import { countries } from "$lib/profile/countries";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { today } from "$lib/today/store.svelte";
  import Select from "$lib/ui/Select.svelte";
  import About from "./About.svelte";
  import Extension from "./Extension.svelte";
  import Help from "./Help.svelte";
  import Hosts from "./Hosts.svelte";
  import YourData from "./YourData.svelte";

  /** The page of the country is the usual one, and the core knows it. */
  const USUAL = "usual";
  /** Days that people wait before they write again. */
  const WAITS = [3, 5, 7, 10, 14, 21, 30];

  const t = $derived(words.t.settings);
  const country = $derived(profile.view?.dossier.profile.person.country);
  const waits = $derived([...new Set([...WAITS, preferences.interval])].sort((one, other) => one - other));

  /** The next dates of all open applications depend on it. */
  async function chooseInterval(days: number): Promise<void> {
    await preferences.chooseInterval(days);
    await Promise.all([jobs.load(), today.load()]);
  }
</script>

<div class="p-8">
  <h1 class="mb-6 text-title font-semibold">{words.t.navigation.settings}</h1>
  <div class="grid w-72 max-w-full gap-4">
    <Select
      label={t.theme}
      options={THEMES.map((value) => ({ value, label: t.themes[value] }))}
      value={preferences.theme}
      onselect={(theme: Theme) => void preferences.chooseTheme(theme)}
    />
    <Select
      label={t.language}
      options={LANGUAGES.map((value) => ({ value, label: t.languages[value] }))}
      value={words.language}
      onselect={(language: Language) => void preferences.chooseLanguage(language)}
    />
    <Select
      label={t.interval}
      options={waits.map((days) => ({ value: String(days), label: t.days(days) }))}
      value={String(preferences.interval)}
      onselect={(days: string) => void chooseInterval(Number(days))}
    />
  </div>
  <section class="mt-10" aria-labelledby="documents-title">
    <h2 id="documents-title" class="mb-2 text-section font-semibold">{t.documents}</h2>
    <div class="grid w-72 max-w-full gap-4">
      {#if country !== undefined}
        <Select
          label={t.country}
          options={[{ value: "", label: t.noCountry }, ...countries(words.locale)]}
          value={country}
          onselect={(text: string) =>
            void profile.change(() => [{ change: "write_detail", detail: "country", text }])}
        />
      {/if}
      <Select
        label={t.paper}
        options={[
          { value: USUAL, label: t.papers.usual },
          ...PAPERS.map((value) => ({ value, label: t.papers[value] })),
        ]}
        value={preferences.paper ?? USUAL}
        onselect={(paper: Paper | typeof USUAL) =>
          void preferences.choosePaper(paper === USUAL ? null : paper)}
      />
    </div>
  </section>
  <Extension />
  <Help />
  <Hosts />
  <YourData />
  <About />
</div>
