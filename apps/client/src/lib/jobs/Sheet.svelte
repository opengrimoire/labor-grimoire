<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import {
    DESIGNS,
    LANGUAGES,
    LENGTHS,
    type CvView,
    type Design,
    type JobChange,
    type JobView,
    type Language,
    type Length,
    type Side,
  } from "$lib/backend";
  import { help } from "$lib/help/help.svelte";
  import HelpNote from "$lib/help/HelpNote.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Aside from "./Aside.svelte";
  import LineNote from "./LineNote.svelte";
  import type { Links } from "./links.svelte";
  import MachineText from "./MachineText.svelte";
  import Paper from "./Paper.svelte";
  import { moved } from "./reasons";
  import { jobs } from "./store.svelte";

  interface Props {
    job: JobView;
    view: CvView;
    links: Links;
    /** Shows a requirement in the posting. */
    onrequirement: (id: string) => void;
  }

  const { job, view, links, onrequirement }: Props = $props();
  const t = $derived(words.t.jobs.sheet);

  let root = $state<HTMLElement>();
  let area = $state<HTMLElement>();
  let paper = $state<Paper>();
  /** The person looks at the text of the file, and not at the page. */
  let isReading = $state(false);

  const names = $derived(new Map(view.lines.map(({ id, text }) => [id, text])));

  const change = (changes: readonly JobChange[]): void => {
    void jobs.change(job.id, changes);
  };

  /** The language of the posting is a choice of its own, because it follows a correction of the job. */
  type Tongue = Language | "same";
  const languages = $derived([
    {
      value: "same" as const,
      label: `${words.t.settings.languages[job.about.language]}, ${t.same}`,
      short: words.t.settings.languages[job.about.language],
    },
    ...LANGUAGES.map((value) => ({ value, label: words.t.settings.languages[value] })),
  ]);

  const line = $derived(
    links.picked?.kind === "line" ? view.lines.find(({ id }) => id === links.picked?.id) : undefined,
  );
  const requirements = $derived(job.requirements.filter(({ id }) => links.requirements.has(id)));
  const offers = $derived(help.of("reword", job.id));

  /** Asks for other words for some lines, or for all of them. */
  function reword(facts: readonly string[]): void {
    void help.ask({ task: "reword", job: job.id, facts }, words.language);
  }

  /** Everything that can take a line or its note away. */
  const content = (): unknown => [view, line];
  let hadFocus = false;

  $effect.pre(() => {
    void content();
    hadFocus = root?.contains(document.activeElement) ?? false;
  });

  // What the person pressed can go away with its change, and then the keyboard goes on in the page.
  $effect(() => {
    void content();
    if (hadFocus && document.activeElement === document.body) paper?.focus();
  });
</script>

<div bind:this={root} class="flex h-full min-h-0 flex-col bg-panel" data-sheet>
  <div class="flex flex-wrap items-center gap-x-2 border-b border-rule px-5 py-1">
    <Select
      label={t.language}
      labelHidden
      quiet
      options={languages}
      value={view.is_language_chosen ? view.language : "same"}
      onselect={(chosen: Tongue) => {
        change([{ change: "choose_cv_language", language: chosen === "same" ? null : chosen }]);
      }}
    />
    <Select
      label={t.length}
      labelHidden
      quiet
      options={LENGTHS.map((value) => ({ value, label: t.lengths[value] }))}
      value={view.length}
      onselect={(length: Length) => {
        change([{ change: "choose_length", length }]);
      }}
    />
    <Select
      label={t.design}
      labelHidden
      quiet
      options={DESIGNS.map((value) => ({ value, label: t.designs[value] }))}
      value={view.design}
      onselect={(design: Design) => void preferences.chooseDesign(design)}
    />
    <div class="ml-auto flex flex-wrap items-baseline">
      {#if preferences.help}
        <Button
          kind="quiet"
          onclick={() => {
            reword([]);
          }}
        >
          {words.t.help.ask.reword}
        </Button>
      {/if}
      <Button kind="quiet" aria-pressed={isReading} onclick={() => (isReading = !isReading)}>
        <span class={["border-b", isReading ? "border-text text-text" : "border-transparent"]}>
          {words.t.jobs.files.read}
        </span>
      </Button>
    </div>
  </div>
  <div role="status">
    {#if view.is_longer}
      <div class="flex items-start gap-2 border-b border-rule px-6 py-2">
        <span class="pt-0.5 shrink-0 text-text-2"><Icon name="caution" /></span>
        <p class="max-w-prose">{t.longer}</p>
      </div>
    {/if}
    {#if view.missing_signs.length > 0}
      <div class="flex items-start gap-2 border-b border-rule px-6 py-2">
        <span class="pt-0.5 shrink-0 text-text-2"><Icon name="caution" /></span>
        <div class="max-w-prose min-w-0">
          <p>{words.t.jobs.files.signs}</p>
          <ul class="max-h-24 overflow-y-auto">
            {#each view.missing_signs as { sign, source }, at (at)}
              {const text = $derived(source === null ? undefined : names.get(source))}
              <li class="flex gap-2">
                <span>{sign}</span>
                {#if source !== null && text !== undefined}
                  <button
                    type="button"
                    class="min-h-6 min-w-0 truncate rounded-control px-1 text-left text-text-2 hover:bg-hover"
                    onclick={() => {
                      isReading = false;
                      links.pick("line", source);
                    }}
                  >
                    {text}
                  </button>
                {/if}
              </li>
            {/each}
          </ul>
        </div>
      </div>
    {/if}
  </div>
  <div class="grid min-h-0 flex-1 grid-cols-1 grid-rows-1">
    <!-- The page stays where it was while its text is there. -->
    <div
      bind:this={area}
      class={["col-start-1 row-start-1 min-h-0 overflow-auto p-6", isReading && "invisible"]}
    >
      <div class="mx-auto max-w-[50rem]">
        <Paper
          bind:this={paper}
          {view}
          {links}
          {area}
          onmove={(id: string, by: Side) => {
            const changes = moved(view, id, by);
            if (changes) change(changes);
          }}
        />
        <Aside
          {view}
          onkeep={(id: string) => {
            // The mark shows where it went.
            links.pick("line", id);
            change([{ change: "decide", id, decision: "keep" }]);
          }}
        />
      </div>
    </div>
    {#if isReading}
      <div class="col-start-1 row-start-1 min-h-0 min-w-0"><MachineText job={job.id} {view} /></div>
    {/if}
  </div>
  {#if offers.length > 0 && !isReading}
    <section
      aria-label={words.t.help.proposals}
      class="max-h-1/2 shrink-0 overflow-y-auto border-t border-rule bg-surface px-4 py-2"
    >
      {#if offers.length > 1}
        <div class="flex justify-end">
          <Button
            kind="quiet"
            onclick={() => {
              help.leave(offers);
            }}
          >
            {words.t.help.leaveAll}
          </Button>
        </div>
      {/if}
      <ul class="grid gap-3">
        {#each offers as offer (offer.place)}
          {const id = $derived(offer.spot.kind === "fact" ? offer.spot.id : "")}
          <li>
            <HelpNote
              {offer}
              lang={offer.spot.kind === "fact" ? offer.spot.language : view.language}
              selected={links.lines.has(id)}
              onselect={() => {
                links.toggle("line", id);
              }}
            />
          </li>
        {/each}
      </ul>
    </section>
  {:else if line && !isReading}
    <section aria-label={t.why} class="max-h-1/2 overflow-y-auto border-t border-rule bg-surface px-4 py-2">
      <LineNote
        {line}
        {view}
        {requirements}
        {change}
        {onrequirement}
        {...preferences.help && line.kind !== "entry" && { onreword: reword }}
      />
    </section>
  {/if}
</div>
