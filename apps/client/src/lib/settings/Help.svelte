<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import { help } from "$lib/help/help.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import Server from "./Server.svelte";
  import SettingRow from "./SettingRow.svelte";

  const t = $derived(words.t.help);

  async function choose(isOn: boolean): Promise<void> {
    await preferences.chooseHelp(isOn);
    if (!isOn) help.clear();
  }
</script>

<SettingRow label={t.switch} note={t.about}>
  <Switch label={t.switch} checked={preferences.help} onselect={(isOn: boolean) => void choose(isOn)} />
</SettingRow>
{#if preferences.help}
  <div class="h-px shrink-0 bg-rule/50"></div>
  <Server />
{/if}
