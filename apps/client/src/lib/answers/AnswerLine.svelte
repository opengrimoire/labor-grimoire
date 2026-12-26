<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import type { Answer, FormQuestion } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import AnswerEditor from "./AnswerEditor.svelte";
  import { editorOf } from "./editor";

  interface Props {
    question: FormQuestion;
    kind: string;
    value: Answer | null;
    country: string | null;
    lang: string;
    turn: number;
    /** The answer as a text, or an empty one when there is none. */
    text: string;
    /** Stores the answer, and gives whether it is stored. The line stays open until then, so nothing that was typed is lost. */
    onanswer: (answer: Answer | null) => Promise<boolean>;
    /** What stands after the question, such as its country. */
    about?: Snippet;
    actions?: Snippet;
    /** What stands under the answer. */
    details?: Snippet;
    /** The person said it. Without that the app only proposes it, in pencil. */
    isSure?: boolean;
    /** What an empty line says, when it is not an answer. */
    empty?: string;
  }

  const {
    question,
    kind,
    value,
    country,
    lang,
    turn,
    text,
    onanswer,
    about,
    actions,
    details,
    isSure = true,
    empty,
  }: Props = $props();
  const t = $derived(words.t.answers);

  let root = $state<HTMLElement>();
  let isOpen = $state(false);
  /** What the person answered, until it is stored. A step back takes it away, as every text that waits. */
  let given = $state.raw<{
    readonly value: Answer | null;
    readonly turn: number;
    readonly isRefused: boolean;
  }>();
  const waits = $derived(given?.turn === turn ? given : undefined);

  const FIELD = "input, textarea, button";

  async function store(answer: Answer | null): Promise<void> {
    const mine = { value: answer, turn, isRefused: false };
    given = mine;
    const isStored = await onanswer(answer);
    // The person answered again meanwhile.
    if (given !== mine) return;
    given = isStored ? undefined : { ...mine, isRefused: true };
    // Of several options the person can want more than one.
    if (isStored && editorOf(question, kind) !== "several") await close();
  }

  async function open(): Promise<void> {
    isOpen = true;
    await tick();
    root?.querySelector<HTMLElement>(FIELD)?.focus();
  }

  /** Shows the answer again. The keyboard stays on it when it was in the editor. */
  async function close(): Promise<void> {
    const hadFocus = root?.contains(document.activeElement) ?? false;
    isOpen = false;
    await tick();
    if (hadFocus) root?.querySelector<HTMLElement>(FIELD)?.focus();
  }

  /** The person went on to another part of the page. A list of the editor stands outside of it. */
  function onfocusout({ relatedTarget }: FocusEvent): void {
    if (!isOpen || !(relatedTarget instanceof Node) || root?.contains(relatedTarget)) return;
    if (relatedTarget instanceof Element && relatedTarget.closest(".floating")) return;
    // What is not stored or not whole stays on the screen.
    if (waits || root?.querySelector("[data-unfinished]")) return;
    isOpen = false;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (!isOpen || event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    if (waits && !waits.isRefused) return;
    given = undefined;
    void close();
  }
</script>

<div class="flex items-start gap-2" data-question>
  <!-- The keys belong to the fields inside. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div bind:this={root} class="min-w-0 flex-1" {onfocusout} {onkeydown}>
    {#if isOpen}
      <div class="py-1 pl-2.5">
        <AnswerEditor
          {question}
          {kind}
          value={waits ? waits.value : value}
          {country}
          {lang}
          {turn}
          isRefused={waits?.isRefused === true}
          onanswer={(answer: Answer | null) => void store(answer)}
        />
      </div>
    {:else}
      <button
        type="button"
        class="grid w-full rounded-control px-2.5 py-1 text-left hover:bg-hover"
        onclick={() => void open()}
      >
        <span class="flex flex-wrap gap-x-2 text-note text-text-2">
          <span {lang} class="wrap-anywhere">{question.label}</span>{@render about?.()}
        </span>
        {#if text === ""}
          <span class="text-text-3">{empty ?? t.write}</span>
        {:else}
          <span class={["wrap-anywhere whitespace-pre-line", !isSure && "text-pencil"]}>{text}</span>
        {/if}
      </button>
    {/if}
    {@render details?.()}
  </div>
  {@render actions?.()}
</div>
