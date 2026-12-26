<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { LANGUAGES, THEMES, type Language, type Theme } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Extension from "./Extension.svelte";
  import Help from "./Help.svelte";
</script>

<div class="p-8">
  <h1 class="mb-6 text-title font-semibold">{words.t.navigation.settings}</h1>
  <div class="mb-10 grid w-56 gap-4">
    <Select
      label={words.t.settings.theme}
      options={THEMES.map((value) => ({ value, label: words.t.settings.themes[value] }))}
      value={preferences.theme}
      onselect={(theme: Theme) => void preferences.chooseTheme(theme)}
    />
    <Select
      label={words.t.settings.language}
      options={LANGUAGES.map((value) => ({ value, label: words.t.settings.languages[value] }))}
      value={words.language}
      onselect={(language: Language) => void preferences.chooseLanguage(language)}
    />
  </div>
  <Extension />
  <Help />
</div>
