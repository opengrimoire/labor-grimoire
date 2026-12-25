<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { LANGUAGES, THEMES } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";

  type View = "profile" | "settings";
  let view = $state<View>("profile");
  let pasted = $state("");
</script>

{#snippet choice(label: string, isChosen: boolean, choose: () => void)}
  <button
    type="button"
    aria-pressed={isChosen}
    class="h-control border-b-2 px-2 {isChosen ? 'border-text' : 'border-transparent text-text-2'}"
    onclick={choose}
  >
    {label}
  </button>
{/snippet}

<div class="flex h-dvh">
  <nav aria-label={words.t.navigation.label} class="flex w-40 flex-col gap-1 bg-frame p-3">
    {@render choice(words.t.navigation.profile, view === "profile", () => (view = "profile"))}
    <div class="grow"></div>
    {@render choice(words.t.navigation.settings, view === "settings", () => (view = "settings"))}
  </nav>
  <main class="grow overflow-auto p-8">
    {#if view === "profile"}
      <div class="max-w-prose">
        <h1 id="paste" class="text-title font-semibold">{words.t.start.paste}</h1>
        <textarea
          bind:value={pasted}
          aria-labelledby="paste"
          rows="12"
          class="mt-3 block w-full resize-none rounded-control border border-rule-strong bg-raised p-3"
        ></textarea>
      </div>
    {:else}
      <h1 class="mb-6 text-title font-semibold">{words.t.navigation.settings}</h1>
      <h2 class="text-section font-semibold">{words.t.settings.theme}</h2>
      <div class="mt-2 mb-6 flex gap-2">
        {#each THEMES as theme (theme)}
          {@render choice(words.t.settings.themes[theme], preferences.theme === theme, () => {
            void preferences.chooseTheme(theme);
          })}
        {/each}
      </div>
      <h2 class="text-section font-semibold">{words.t.settings.language}</h2>
      <div class="mt-2 flex gap-2">
        {#each LANGUAGES as language (language)}
          {@render choice(words.t.settings.languages[language], words.language === language, () => {
            void preferences.chooseLanguage(language);
          })}
        {/each}
      </div>
      {#if !preferences.kept}<p class="mt-6 max-w-prose">{words.t.settings.notKept}</p>{/if}
    {/if}
  </main>
</div>
