<script lang="ts">
  import { LANGUAGES, type JobField, type JobView, type Language } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Select from "$lib/ui/Select.svelte";
  import { showDay } from "./days";
  import { jobs } from "./store.svelte";

  const { job }: { job: JobView } = $props();
  const t = $derived(words.t.jobs);

  const write = (field: JobField, text: string, step?: string): Promise<boolean> =>
    jobs.change(job.id, [{ change: "write", field, text }], step);
</script>

<!-- The app reads these from the text and can be wrong, so each one is a field, and an empty one offers the first lines. -->
{#snippet field(name: JobField, offers: boolean)}
  <span class="inline-flex max-w-full items-center">
    <Ink
      name="job-{name}"
      label={t.fields[name]}
      placeholder={t.fields[name]}
      lang={job.about.language}
      text={job.about[name]}
      turn={jobs.steps.turn}
      write={(text: string, step: string) => write(name, text, step)}
    />
    {#if offers && job.about[name] === "" && job.lines.length > 0}
      <Menu
        icon="down"
        label="{t.fromText}: {t.fields[name]}"
        items={job.lines.map((line) => ({ label: line, onselect: () => void write(name, line) }))}
      />
    {/if}
  </span>
{/snippet}

<header class="grid gap-1">
  <h1 class="sr-only" tabindex="-1">{job.about.title || job.opening}</h1>
  <div class="text-name font-semibold">{@render field("title", true)}</div>
  <div class="flex flex-wrap items-baseline gap-x-5 gap-y-1">
    {@render field("company", true)}
    {@render field("place", true)}
  </div>
  <div class="flex flex-wrap items-baseline gap-x-5 gap-y-1 text-text-2">
    {@render field("salary", false)}
    {@render field("contract", false)}
    <div class="-ml-1">
      <Select
        label={t.language}
        labelHidden
        quiet
        options={LANGUAGES.map((value) => ({ value, label: words.t.settings.languages[value] }))}
        value={job.about.language}
        onselect={(language: Language) => void jobs.change(job.id, [{ change: "choose_language", language }])}
      />
    </div>
    {#if job.about.posted !== null}
      <span class="text-note text-text-3">{t.posted} {showDay(job.about.posted, words.language)}</span>
    {/if}
  </div>
</header>
