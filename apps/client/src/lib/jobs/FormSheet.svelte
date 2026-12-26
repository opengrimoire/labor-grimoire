<script lang="ts">
  import type { JobView, Reply, SheetView } from "$lib/backend";
  import { countries } from "$lib/profile/countries";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Select from "$lib/ui/Select.svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import { help } from "$lib/help/help.svelte";
  import HelpNote from "$lib/help/HelpNote.svelte";
  import AddressLine from "./AddressLine.svelte";
  import FieldRow from "./FieldRow.svelte";
  import { copyOf, groupsOf, needsCountry } from "./form";
  import { form } from "./form.svelte";

  interface Props {
    job: JobView;
    view: SheetView;
    /** The person goes to the letter. */
    onletter: () => void;
  }

  const { job, view, onletter }: Props = $props();
  const t = $derived(words.t.jobs.form);
  const files = $derived(form.files?.files ?? []);
  const hasFiles = $derived(job.state === "preparing" || job.failed !== null || files.length > 0);
  const offers = $derived(help.of("answer", job.id));
</script>

<div class="flex h-full min-h-0 flex-col bg-frame">
  <div
    class="flex min-h-control flex-wrap items-center gap-x-2 border-b border-rule px-6 py-1 max-[75rem]:pl-8"
  >
    <p class="min-w-0 flex-1">{view.source === "usual" ? t.usual : t.seen}</p>
    {#if needsCountry(view)}
      <Select
        label={t.country}
        quiet
        options={[{ value: "", label: t.noCountry }, ...countries(words.locale)]}
        value={view.country ?? ""}
        onselect={(code: string) => void form.chooseCountry(job.id, code === "" ? null : code)}
      />
    {/if}
  </div>
  <div class="min-h-0 flex-1 overflow-auto p-6">
    <div class="mx-auto grid max-w-[50rem] gap-5 border border-rule bg-surface py-5 pr-4 pl-3.5">
      <AddressLine {job} />
      {#if hasFiles}
        <section aria-label={t.files} class="flex flex-wrap items-start gap-x-4 gap-y-2 px-2.5">
          <div class="min-w-0 flex-1">
            <p class="text-note text-text-2">{t.files}</p>
            {#if job.state === "preparing"}
              <p>{t.making}</p>
            {:else if job.failed !== null}
              <div class="flex items-start gap-2">
                <span class="pt-0.5 text-caution"><Icon name="caution" /></span>
                <p class="max-w-prose">{t.failures[job.failed]}</p>
              </div>
            {:else}
              <ul>
                {#each files as file (file.name)}<li class="wrap-anywhere">{file.name}</li>{/each}
              </ul>
            {/if}
          </div>
          {#if job.failed !== null}
            <Button onclick={() => void form.readFiles()}>{words.t.steps.again}</Button>
          {:else if files.length > 0}
            <Button onclick={() => void form.showFiles()}>{t.folder}</Button>
          {/if}
        </section>
      {/if}
      <div role="group" aria-label={t.questions} class="grid gap-4">
        {#each groupsOf(view.fields) as group (group.key)}
          <section class="grid gap-1">
            {#if group.section !== ""}
              <h2 lang={view.language} class="px-2.5 font-semibold wrap-anywhere">{group.section}</h2>
            {/if}
            <ul class="grid gap-2">
              {#each group.fields as field (field.key)}
                {const offer = $derived(
                  offers.find(({ spot }) => spot.kind === "answer" && spot.key === field.key),
                )}
                {#snippet drafted()}
                  {#if offer}<HelpNote {offer} lang={view.language} />{/if}
                {/snippet}
                <li>
                  <FieldRow
                    {field}
                    lang={view.language}
                    turn={form.steps.turn}
                    hasOptional={view.source !== "usual"}
                    isCopied={form.copied?.isThere === true &&
                      form.copied.key === field.key &&
                      form.copied.text === copyOf(field)}
                    onreply={(reply: Reply) => form.reply(job.id, field.key, reply)}
                    oncopy={(text: string) => void form.copy(field.key, text)}
                    {onletter}
                    {...offer && { drafted }}
                    {...preferences.help &&
                      view.for_help.includes(field.key) && {
                        ondraft: () =>
                          void help.ask({ task: "answer", job: job.id, key: field.key }, words.language),
                      }}
                  />
                </li>
              {/each}
            </ul>
          </section>
        {/each}
      </div>
    </div>
  </div>
</div>
