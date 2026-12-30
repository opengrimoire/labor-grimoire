<script lang="ts">
  import AnswerLine from "$lib/answers/AnswerLine.svelte";
  import type { Answer, FormQuestion, JobView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import { shownAddress } from "./form";
  import { jobs } from "./store.svelte";

  const { job }: { job: JobView } = $props();
  const t = $derived(words.t.jobs.form);

  /** What the person wrote when it was not an address. It stays, so that they can correct it. */
  let refused = $state<string>();
  const text = $derived(refused ?? shownAddress(job.about.address));

  /** The address is a line that the person writes, like an answer. */
  const question: FormQuestion = $derived({
    section: "",
    label: t.address,
    description: "",
    options: [],
    input: "text",
    is_required: false,
    is_cut: false,
  });

  async function write(next: string): Promise<boolean> {
    const result = await jobs.writeAddress(job.id, next);
    refused = result === "refused" ? next : undefined;
    // A text that is no address stays on the line, with the reason.
    return result !== "not_saved";
  }
</script>

<AnswerLine
  {question}
  kind=""
  value={text === "" ? null : { is: "text", text }}
  country={null}
  lang={words.language}
  turn={jobs.steps.turn}
  {text}
  empty={t.writeAddress}
  onanswer={(answer: Answer | null) => write(answer?.is === "text" ? answer.text : "")}
>
  {#snippet details()}
    {#if refused !== undefined}<p class="px-2.5 text-note text-text-2" role="alert">{t.badAddress}</p>{/if}
  {/snippet}
  {#snippet actions()}
    {#if text === "" && job.addresses.length > 0}
      <Menu
        icon="down"
        label="{words.t.jobs.fromText}: {t.address}"
        items={job.addresses.map((address) => ({
          label: shownAddress(address),
          onselect: () => void write(address),
        }))}
      />
    {/if}
  {/snippet}
</AnswerLine>
