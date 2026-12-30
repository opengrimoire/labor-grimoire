<script lang="ts">
  import type { Snippet } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import Button from "$lib/ui/Button.svelte";
  import Checkbox from "$lib/ui/Checkbox.svelte";
  import DayField from "$lib/ui/DayField.svelte";
  import Dialog from "$lib/ui/Dialog.svelte";
  import Dot from "$lib/ui/Dot.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Note from "$lib/ui/Note.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Table, { type Order } from "$lib/ui/Table.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";
  import TextField from "$lib/ui/TextField.svelte";

  interface Job {
    readonly id: string;
    readonly title: string;
    readonly company: string;
    readonly state: State;
    readonly date: string;
  }

  const LONG = "Auxiliar de recepción y atención a huéspedes, turno nocturno con fines de semana";
  const STATES = [
    { value: "saved", label: "Saved" },
    { value: "sent", label: "Sent" },
    { value: "talking", label: "Talking" },
  ] as const;
  type State = (typeof STATES)[number]["value"];

  const jobs: readonly Job[] = [
    { id: "1", title: "Recepcionista", company: "Hotel Aurora", state: "saved", date: "2026-03-02" },
    { id: "2", title: LONG, company: "Posada del Río", state: "sent", date: "2026-02-20" },
    { id: "3", title: "Front desk agent", company: "Casa Nogal", state: "talking", date: "2026-02-27" },
  ];

  let last = $state("nothing");
  let jobState = $state<State>("saved");
  let name = $state("Alicia Mendoza");
  let text = $state("Registré hasta 80 llegadas al día en temporada alta.");
  let noted = $state(true);
  let dialog = $state(false);
  let day = $state<string | null>(null);
  let isChecked = $state(true);
  let position = $state("Recepcionista");
  let order = $state<Order>();
  const selected = new SvelteSet<string>(["2"]);
</script>

{#snippet piece(title: string, content: Snippet)}
  <section aria-label={title} class="grid gap-3 border-t border-rule pt-3 pb-8 sm:grid-cols-[8rem_1fr]">
    <h2 class="font-semibold">{title}</h2>
    <div class="flex min-w-0 flex-wrap items-start gap-4">{@render content()}</div>
  </section>
{/snippet}

<main class="max-w-4xl p-6">
  <h1 class="mb-3 text-title font-semibold">Pieces</h1>
  <p class="mb-6" data-testid="last">Last action: {last}</p>

  {#snippet buttons()}
    <Button kind="main" onclick={() => (last = "main")}>Save files</Button>
    <Button onclick={() => (last = "plain")}>Open the form</Button>
    <Button kind="quiet" onclick={() => (last = "quiet")}>Show all</Button>
    <Button disabled>Disabled</Button>
    <Button pending onclick={() => (last = "pending")}>Reading the file</Button>
    <IconButton label="Close" icon="close" onclick={() => (last = "close")} />
    <div class="w-40"><Button>{LONG}</Button></div>
  {/snippet}
  {@render piece("Button", buttons)}

  {#snippet fields()}
    <TextField label="Name" bind:value={name} />
    <TextField label="Phone" value="33 1234" error="The number has 10 digits." />
    <TextField label="Disabled" value="Guadalajara" disabled />
    <div class="w-full max-w-prose"><TextArea label="What you did" bind:value={text} /></div>
    <div class="w-full max-w-prose">
      <Ink
        label="Position"
        placeholder="Your position"
        text={position}
        write={(next: string) => {
          position = next;
          return Promise.resolve(true);
        }}
      />
    </div>
  {/snippet}
  {@render piece("Text field", fields)}

  {#snippet choices()}
    <Select label="State" options={STATES} value={jobState} onselect={(value) => (jobState = value)} />
    <Menu
      label="Actions"
      items={[
        { label: "Copy", onselect: () => (last = "copy") },
        { label: "Delete", onselect: () => (last = "delete") },
      ]}
    />
    <Menu
      label="Ready"
      kind="quiet"
      shape="full"
      items={[{ label: "Sent", onselect: () => (last = "sent") }]}
    />
    <Menu label="Save as" kind="main" pending items={[{ label: "PDF", onselect: () => (last = "pdf") }]} />
    <Menu label="Options" icon="move" items={[{ label: "Move up", onselect: () => (last = "up") }]} />
    <DayField label="Day" value={day} onselect={(next: string) => (day = next)} />
    <Checkbox label="Weekends" checked={isChecked} onselect={(next: boolean) => (isChecked = next)} />
    <Button onclick={() => (dialog = true)}>Delete everything</Button>
    {#if dialog}
      <Dialog title="Delete everything?" onclose={() => (dialog = false)}>
        The profile, the jobs and the files disappear from this computer.
        {#snippet actions()}
          <Button onclick={() => (dialog = false)}>Cancel</Button>
          <Button kind="main" onclick={() => ((dialog = false), (last = "deleted"))}>Delete</Button>
        {/snippet}
      </Dialog>
    {/if}
  {/snippet}
  {@render piece("Choices", choices)}

  {#snippet notes()}
    <p class="max-w-80">
      <span class={["border-b-2 border-pencil", noted && "bg-pencil-soft"]}>Hotel Sol, desde 2022</span>,
      recepción
    </p>
    <div class="grid w-56 gap-3">
      <Note
        selected={noted}
        onselect={() => (noted = !noted)}
        actions={[{ label: "Write the date", onselect: () => (last = "date") }]}
      >
        The end date is missing.
      </Note>
      <Note
        actions={[
          { label: "Use", onselect: () => (last = "use") },
          { label: "Leave", onselect: () => (last = "leave") },
        ]}
      >
        No text in English for this line.
      </Note>
    </div>
  {/snippet}
  {@render piece("Note", notes)}

  {#snippet dots()}
    {#each ["full", "inner", "half", "empty", "done", "talk", "ended"] as const as shape (shape)}
      <span class="inline-flex items-center gap-1.5"><Dot {shape} />{shape}</span>
    {/each}
  {/snippet}
  {@render piece("Dot", dots)}

  {#snippet table()}
    <div class="w-full">
      <Table
        label="Jobs"
        columns={[
          { id: "title", label: "Job", wide: true, compare: (a, b) => a.title.localeCompare(b.title) },
          { id: "company", label: "Company", compare: (a, b) => a.company.localeCompare(b.company) },
          { id: "state", label: "State" },
          { id: "date", label: "Date", shownFrom: "medium", compare: (a, b) => a.date.localeCompare(b.date) },
        ]}
        rows={jobs}
        keyOf={(job) => job.id}
        onopen={(job: Job) => (last = `open ${job.company}`)}
        selection={{ rows: selected, labelOf: (job: Job) => `Select ${job.title}`, all: "Select all" }}
        bind:order
      >
        {#snippet cell(job, column)}
          {#if column === "title"}{job.title}
          {:else if column === "company"}<span class="whitespace-nowrap">{job.company}</span>
          {:else if column === "state"}{STATES.find(({ value }) => value === job.state)?.label}
          {:else}<span class="text-note whitespace-nowrap text-text-2">{job.date}</span>{/if}
        {/snippet}
      </Table>
    </div>
  {/snippet}
  {@render piece("Table", table)}
</main>
