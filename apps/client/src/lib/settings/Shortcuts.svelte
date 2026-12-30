<script lang="ts">
  import { KEYS, type Shortcut } from "$lib/shell/keys";
  import { keyNames } from "$lib/shell/names";
  import { words } from "$lib/texts/index.svelte";
  import { fold } from "$lib/ui/options";
  import SearchField from "$lib/ui/SearchField.svelte";

  const GROUPS = {
    app: ["search", "undo", "redo", "theme", "settings", "shortcuts", "closeWindow"],
    tabs: ["newTab", "goTo", "closeTab", "reopenTab", "nextTab", "previousTab", "tabAt", "lastTab"],
    jobs: ["newJob"],
  } as const satisfies Record<string, readonly Shortcut[]>;
  type Group = keyof typeof GROUPS;

  const t = $derived(words.t.shell.shortcuts);
  let typed = $state("");

  const groups = $derived.by(() => {
    const wanted = fold(typed.trim());
    return (Object.keys(GROUPS) as Group[])
      .map((group) => ({
        group,
        rows: GROUPS[group]
          .map((name) => ({ name, label: t.names[name], keys: KEYS[name].map((one) => keyNames(one)) }))
          .filter(({ label, keys }) =>
            [label, ...keys.map((one) => one.join("+"))].some((text) => fold(text).includes(wanted)),
          ),
      }))
      .filter(({ rows }) => rows.length > 0);
  });
</script>

<SearchField label={t.search} clearLabel={t.clear} bind:value={typed} />
{#each groups as { group, rows } (group)}
  <section aria-labelledby="keys-{group}">
    <h3 id="keys-{group}" class="mb-1 px-1 text-note font-medium text-text-2">{t.groups[group]}</h3>
    <dl>
      {#each rows as { name, label, keys } (name)}
        <div class="flex min-h-row items-center justify-between gap-4 rounded-control px-1">
          <dt>{label}</dt>
          <dd class="flex shrink-0 flex-wrap justify-end gap-x-3 gap-y-1">
            {#each keys as one, at (at)}
              <span class="flex gap-1">
                {#each one as key, place (place)}<kbd class="key">{key}</kbd>{/each}
              </span>
            {/each}
          </dd>
        </div>
      {/each}
    </dl>
  </section>
{:else}
  <p class="px-1 text-text-2">{t.nothing}</p>
{/each}
