<script lang="ts">
  import type { Answer, FormQuestion } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Checkbox from "$lib/ui/Checkbox.svelte";
  import DayField from "$lib/ui/DayField.svelte";
  import Select from "$lib/ui/Select.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import { editorOf, isSameAnswer } from "./editor";
  import SalaryField from "./SalaryField.svelte";
  import StartField from "./StartField.svelte";

  interface Props {
    question: FormQuestion;
    /** What the app thinks that the question asks, or an empty text. */
    kind: string;
    /** The answer now, or nothing. */
    value: Answer | null;
    /** Country that the answer is about, when it is known. */
    country: string | null;
    /** Language of the question. */
    lang: string;
    /** A new number shows the stored answer again. */
    turn: number;
    /** The last answer could not be stored. The same one can be given again then. */
    isRefused: boolean;
    /** Takes a complete answer, or nothing when the person emptied it. */
    onanswer: (answer: Answer | null) => void;
  }

  const { question, kind, value, country, lang, turn, isRefused, onanswer }: Props = $props();
  const t = $derived(words.t.answers);

  /** Letters that the core accepts in an answer. It matches `LONGEST_ANSWER` in `crates/lg-forms/src/answer.rs`. */
  const LONGEST = 10_000;

  const editor = $derived(editorOf(question, kind));
  let draft = $state.raw<{ readonly text: string; readonly turn: number }>();
  const stored = $derived(value?.is === "text" ? value.text : "");
  const text = $derived(draft?.turn === turn ? draft.text : stored);
  const chosen = $derived(value?.is === "options" ? value.options : []);

  /** Two options can have the same words, so a choice is the place of its option. */
  const options = $derived([
    { value: "", label: t.none },
    ...question.options.map((label, place) => ({ value: String(place), label })),
  ]);

  function answer(next: Answer | null): void {
    if (isRefused || (next === null ? value !== null : !isSameAnswer(value, next))) onanswer(next);
  }

  function leave(): void {
    if (draft?.turn !== turn && !isRefused) return;
    const written = text.trim();
    draft = undefined;
    answer(written === "" ? null : { is: "text", text: written });
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    leave();
  }

  /** Adds or takes away one of several options, in the order of the form. */
  function toggle(option: string, isChosen: boolean): void {
    const next = question.options.filter((one) => (one === option ? isChosen : chosen.includes(one)));
    answer(next.length === 0 ? null : { is: "options", options: next });
  }
</script>

{#if editor === "options"}
  <Select
    label={question.label}
    {options}
    value={chosen[0] === undefined ? "" : String(question.options.indexOf(chosen[0]))}
    onselect={(place: string) => {
      const option = question.options[Number(place)];
      answer(place === "" || option === undefined ? null : { is: "options", options: [option] });
    }}
  />
{:else if editor === "check"}
  <Select
    label={question.label}
    options={[
      { value: "", label: t.none },
      { value: "yes", label: t.yes },
      { value: "no", label: t.no },
    ]}
    value={value?.is === "checked" ? (value.checked ? "yes" : "no") : ""}
    onselect={(next: string) => {
      answer(next === "" ? null : { is: "checked", checked: next === "yes" });
    }}
  />
{:else if editor === "several"}
  <fieldset class="grid gap-1">
    <legend class="pb-1 text-text-2">{question.label}</legend>
    {#each question.options as option, place (place)}
      <Checkbox
        label={option}
        checked={chosen.includes(option)}
        onselect={(isChosen: boolean) => {
          toggle(option, isChosen);
        }}
      />
    {/each}
  </fieldset>
{:else if editor === "salary"}
  <SalaryField label={question.label} {value} {country} {turn} {isRefused} onanswer={answer} />
{:else if editor === "start"}
  <StartField label={question.label} {value} onanswer={answer} />
{:else if editor === "day"}
  <DayField
    label={question.label}
    value={value?.is === "day" ? value.day : null}
    onselect={(day: string) => {
      answer({ is: "day", day });
    }}
  />
{:else if editor === "long"}
  <TextArea
    label={question.label}
    rows={3}
    maxlength={LONGEST}
    {lang}
    bind:value={() => text, (next) => (draft = { text: next, turn })}
    onblur={leave}
  />
{:else if editor === "line"}
  <TextField
    label={question.label}
    maxlength={LONGEST}
    {lang}
    bind:value={() => text, (next) => (draft = { text: next, turn })}
    onblur={leave}
    {onkeydown}
  />
{/if}
