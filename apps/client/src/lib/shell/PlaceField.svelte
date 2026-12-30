<script lang="ts">
  import { find, findable } from "$lib/jobs/find";
  import { titleOf } from "$lib/jobs/names";
  import { stateText } from "$lib/jobs/life";
  import { jobs } from "$lib/jobs/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { fold, move } from "$lib/ui/options";
  import Popover from "$lib/ui/Popover.svelte";
  import { PAGE_ICONS } from "./names";
  import { PAGES, type Place } from "./tabs";

  interface Props {
    onselect: (place: Place) => void;
    onclose: () => void;
  }

  const { onselect, onclose }: Props = $props();

  /** Jobs that the list shows. More letters find the others. */
  const MOST_JOBS = 8;

  interface Found {
    readonly name: string;
    readonly about: string;
    readonly place: Place;
  }

  const id = $props.id();
  const t = $derived(words.t.shell);
  let typed = $state("");
  let active = $state(0);
  let field = $state<HTMLElement>();

  const all = $derived(findable(jobs.rows ?? [], (row) => stateText(words.t.jobs.life, row)));
  const found = $derived.by((): readonly Found[] => {
    const pages = PAGES.map((page) => ({ name: words.t.navigation[page], about: "", place: { page } }));
    const rows = find(all, typed).slice(0, MOST_JOBS);
    return [
      ...pages.filter(({ name }) => fold(name).includes(fold(typed.trim()))),
      ...rows.map((row) => ({
        name: titleOf(row),
        about: row.about.company,
        place: { page: "jobs" as const, job: row.id },
      })),
    ];
  });

  function onkeydown(event: KeyboardEvent): void {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      onclose();
    } else if (event.key === "Enter") {
      const chosen = found[active];
      if (chosen) onselect(chosen.place);
    } else {
      const next = event.key.startsWith("Arrow") ? move(event.key, active, found.length) : undefined;
      if (next === undefined) return;
      active = next;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  /** Keeps the active row in view. */
  function follow(element: HTMLElement): void {
    if (element.dataset["active"] === "true") element.scrollIntoView({ block: "nearest" });
  }
</script>

<div
  bind:this={field}
  class="flex h-7 w-72 min-w-32 items-center gap-1.5 rounded-control bg-card px-3 text-text-2"
>
  <Icon name="search" />
  <input
    {@attach (element) => {
      element.focus();
    }}
    type="text"
    role="combobox"
    aria-label={t.goTo}
    aria-expanded="true"
    aria-controls="{id}-list"
    aria-activedescendant={found.length > 0 ? `${id}-${String(active)}` : undefined}
    placeholder={t.goTo}
    autocomplete="off"
    spellcheck="false"
    bind:value={typed}
    oninput={() => (active = 0)}
    {onkeydown}
    class="min-w-0 flex-1 bg-transparent text-control text-text placeholder:text-text-2"
  />
</div>

{#if field}
  <Popover anchor={field} label={t.goTo} takesFocus={false} {onclose}>
    <ul id="{id}-list" role="listbox" aria-label={t.goTo} class="w-[min(28rem,calc(100vw-2rem))]">
      {#each found as one, at (one.place.job ?? one.place.page)}
        <!-- The field keeps the focus and handles the keys. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          {@attach follow}
          id="{id}-{at}"
          role="option"
          aria-selected={at === active}
          data-active={at === active}
          class="floating-row cursor-pointer data-[active=true]:bg-hover"
          onpointermove={() => (active = at)}
          onpointerdown={(event) => {
            event.preventDefault();
          }}
          onclick={() => {
            onselect(one.place);
          }}
        >
          <span class="text-text-2">
            <Icon name={one.place.job === undefined ? PAGE_ICONS[one.place.page] : "document"} />
          </span>
          <span class="min-w-0 truncate">{one.name}</span>
          <span class="ml-auto max-w-2/5 truncate pl-3 text-note text-text-2">{one.about}</span>
        </li>
      {:else}
        <li role="option" aria-selected="false" aria-disabled="true" class="floating-row text-text-2">
          {t.nothing}
        </li>
      {/each}
    </ul>
  </Popover>
{/if}
