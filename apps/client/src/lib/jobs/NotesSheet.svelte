<script lang="ts">
  import { tick } from "svelte";
  import {
    CONTACT_FIELDS,
    type ContactField,
    type JobContact,
    type JobView,
    type JournalView,
  } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { today } from "$lib/ui/calendar";
  import DayField from "$lib/ui/DayField.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import { journal } from "./journal.svelte";
  import { jobs } from "./store.svelte";

  const { job, view }: { job: JobView; view: JournalView } = $props();
  const t = $derived(words.t.jobs.notes);
  /** The app reminds only of an application that waits for an answer. */
  const isWaiting = $derived(job.sent !== null && job.closed === null);
  let root = $state<HTMLElement>();

  /** Limits of the core. They match the ones in `crates/lg-core/src/journal.rs`. */
  const LONGEST_NOTES = 10_000;
  const LONGEST_FIELD = 300;
  const MOST_CONTACTS = 20;

  const nameOf = (contact: JobContact): string => contact.name || contact.email || t.contact;

  function focus(name: string): void {
    root?.querySelector<HTMLElement>(`[data-ink="${name}"]`)?.focus();
  }

  const write = (id: string, field: ContactField, text: string, step: string): Promise<boolean> =>
    journal.change(job.id, { change: "write_contact", id, field, text }, step);

  async function add(): Promise<void> {
    const id = crypto.randomUUID();
    if (!(await journal.change(job.id, { change: "add_contact", id }))) return;
    await tick();
    focus(`name-${id}`);
  }

  /** Enter goes to the next field of the contact, and from the last one to the next contact. */
  function next(id: string, field: ContactField): void {
    const after = CONTACT_FIELDS[CONTACT_FIELDS.indexOf(field) + 1];
    if (after) {
      focus(`${after}-${id}`);
      return;
    }
    const following = view.contacts[view.contacts.findIndex((contact) => contact.id === id) + 1];
    if (following) focus(`name-${following.id}`);
  }

  async function remove(id: string): Promise<void> {
    if (!(await journal.change(job.id, { change: "remove_contact", id }))) return;
    await tick();
    // The button went away with its contact.
    if (document.activeElement === document.body) root?.focus();
  }
</script>

<div
  bind:this={root}
  tabindex="-1"
  role="group"
  aria-label={words.t.jobs.sides.notes}
  class="h-full min-h-0 overflow-auto p-5 -outline-offset-2"
>
  <div class="mx-auto grid max-w-[50rem] gap-6">
    {#if isWaiting}
      <section aria-label={t.next} class="flex flex-wrap items-end gap-x-3 gap-y-2">
        <DayField
          label={t.next}
          value={job.next}
          from={today()}
          onselect={(day: string) => void jobs.remind(job.id, { remind: "on", day })}
        />
        {#if job.next !== null}
          <Button kind="quiet" onclick={() => void jobs.remind(job.id, { remind: "never" })}>
            {words.t.jobs.life.noReminder}
          </Button>
        {/if}
      </section>
    {/if}
    <section aria-label={t.notes} class="grid gap-1">
      <h2 class="font-semibold">{t.notes}</h2>
      <div class="grid min-h-38 grid-cols-1 rounded-control border border-rule bg-surface px-4 py-3">
        <Ink
          name="notes"
          label={t.notes}
          placeholder={t.hint}
          text={view.notes}
          longest={LONGEST_NOTES}
          multiline
          turn={journal.steps.turn}
          write={(text: string, step: string) =>
            journal.change(job.id, { change: "write_notes", text }, step)}
        />
      </div>
    </section>
    <section aria-label={t.contacts} class="grid justify-items-start gap-2">
      <h2 class="font-semibold">{t.contacts}</h2>
      {#if view.contacts.length > 0}
        <ul class="w-full rounded-control border border-rule bg-surface">
          {#each view.contacts as contact (contact.id)}
            <li class="flex items-start gap-1 border-b border-rule py-2 pr-2 pl-4 last:border-b-0">
              <div class="grid min-w-0 flex-1 grid-cols-1 gap-x-6 gap-y-1 sm:grid-cols-2">
                {#each CONTACT_FIELDS as field (field)}
                  <Ink
                    name="{field}-{contact.id}"
                    label="{t.fields[field]}, {nameOf(contact)}"
                    placeholder={t.fields[field]}
                    text={contact[field]}
                    longest={LONGEST_FIELD}
                    turn={journal.steps.turn}
                    write={(text: string, step: string) => write(contact.id, field, text, step)}
                    onenter={() => {
                      next(contact.id, field);
                    }}
                  />
                {/each}
              </div>
              <IconButton
                label="{t.remove}: {nameOf(contact)}"
                icon="close"
                small
                onclick={() => void remove(contact.id)}
              />
            </li>
          {/each}
        </ul>
      {/if}
      {#if view.contacts.length < MOST_CONTACTS}
        <Button onclick={() => void add()}>{t.add}</Button>
      {/if}
    </section>
  </div>
</div>
