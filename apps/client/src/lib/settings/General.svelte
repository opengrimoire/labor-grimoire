<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { LANGUAGES, THEMES, type Language, type Theme } from "$lib/backend";
  import { jobs } from "$lib/jobs/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { today } from "$lib/today/store.svelte";
  import Parts from "$lib/ui/Parts.svelte";
  import Select from "$lib/ui/Select.svelte";
  import SettingRow from "./SettingRow.svelte";

  /** Days that people wait before they write again. */
  const WAITS = [3, 5, 7, 10, 14, 21, 30];

  const t = $derived(words.t.settings);
  const waits = $derived([...new Set([...WAITS, preferences.interval])].sort((one, other) => one - other));

  /** The next dates of all open applications depend on it. */
  async function chooseInterval(days: number): Promise<void> {
    await preferences.chooseInterval(days);
    await Promise.all([jobs.load(), today.load()]);
  }
</script>

<SettingRow label={t.theme}>
  <Parts
    label={t.theme}
    parts={THEMES.map((value) => ({ value, label: t.themes[value] }))}
    value={preferences.theme}
    onselect={(theme: Theme) => void preferences.chooseTheme(theme)}
  />
</SettingRow>
<SettingRow label={t.language}>
  <Parts
    label={t.language}
    parts={LANGUAGES.map((value) => ({ value, label: t.languages[value] }))}
    value={words.language}
    onselect={(language: Language) => void preferences.chooseLanguage(language)}
  />
</SettingRow>
<div class="h-px bg-rule/50"></div>
<SettingRow label={t.interval}>
  <div class="w-56 max-w-full">
    <Select
      label={t.interval}
      labelHidden
      options={waits.map((days) => ({ value: String(days), label: t.days(days) }))}
      value={String(preferences.interval)}
      onselect={(days: string) => void chooseInterval(Number(days))}
    />
  </div>
</SettingRow>
