<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { LANGUAGES, THEMES, type Language, type Theme } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Frame from "$lib/ui/Frame.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Select from "$lib/ui/Select.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";

  type Page = "profile" | "settings";
  let page = $state<Page>("profile");
  let pasted = $state("");
</script>

<Frame
  label={words.t.navigation.label}
  menuLabel={words.t.navigation.menu}
  entries={[
    { page: "profile", label: words.t.navigation.profile },
    { page: "settings", label: words.t.navigation.settings, last: true },
  ]}
  current={page}
  onopen={(chosen) => (page = chosen)}
>
  <!-- It stands on every page, because it is about all that the person does now. -->
  <div role="alert">
    {#if preferences.notKept}
      <p class="flex gap-2 border-b border-rule px-8 py-3">
        <span class="mt-0.5 text-caution"><Icon name="caution" /></span>
        <span class="max-w-prose">{words.t.notKept[preferences.notKept]}</span>
      </p>
    {/if}
  </div>
  <div class="p-8">
    {#if page === "profile"}
      <div class="max-w-prose">
        <h1 class="mb-3 text-title font-semibold">{words.t.start.paste}</h1>
        <TextArea label={words.t.start.paste} labelHidden rows={12} bind:value={pasted} />
      </div>
    {:else}
      <h1 class="mb-6 text-title font-semibold">{words.t.navigation.settings}</h1>
      <div class="grid w-56 gap-4">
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
    {/if}
  </div>
</Frame>
