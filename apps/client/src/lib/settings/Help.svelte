<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { help } from "$lib/help/help.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Checkbox from "$lib/ui/Checkbox.svelte";
  import Server from "./Server.svelte";

  const t = $derived(words.t.help);

  async function choose(isOn: boolean): Promise<void> {
    await preferences.chooseHelp(isOn);
    if (!isOn) help.clear();
  }
</script>

<section class="mt-10 max-w-prose" aria-labelledby="help-title">
  <h2 id="help-title" class="mb-2 text-section font-semibold">{t.title}</h2>
  <Checkbox label={t.switch} checked={preferences.help} onselect={(isOn: boolean) => void choose(isOn)} />
  <p class="mt-1 text-text-2">{t.about}</p>
  {#if preferences.help}<Server />{/if}
</section>
