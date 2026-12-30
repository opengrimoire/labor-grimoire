<script lang="ts">
  import type { Snippet } from "svelte";
  import AnswerLine from "$lib/answers/AnswerLine.svelte";
  import type { Answer, FormField, Language, Reply } from "$lib/backend";
  import { countryName } from "$lib/profile/countries";
  import { words } from "$lib/texts/index.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import Note, { type NoteAction } from "$lib/ui/Note.svelte";
  import { copyOf, countryOf, formerQuestion, formerText, isOnlyHere, kindOf, rowOf } from "./form";

  interface Props {
    field: FormField;
    /** Language of the form. */
    lang: Language;
    turn: number;
    /** The answer is on the clipboard. */
    isCopied?: boolean;
    /** The form says which questions need an answer. */
    hasOptional?: boolean;
    /** Gives whether the core has it now. */
    onreply: (reply: Reply) => Promise<boolean>;
    oncopy?: (text: string) => void;
    /** The person goes to the letter. */
    onletter: () => void;
    /** The applications that ask the question. With them the answer is for all, and the page of no job is around it. */
    askers?: Snippet;
    /** Asks for a draft of the answer. */
    ondraft?: () => void;
    /** The draft that waits for the person. */
    drafted?: Snippet;
  }

  const {
    field,
    lang,
    turn,
    isCopied = false,
    hasOptional = false,
    onreply,
    oncopy,
    onletter,
    askers,
    ondraft,
    drafted,
  }: Props = $props();
  const t = $derived(words.t.jobs.form);
  const row = $derived(rowOf(field));
  const question = $derived(field.question);
  const text = $derived(copyOf(field));
  const former = $derived(formerQuestion(field));
  const before = $derived(formerText(field));
  const isHere = $derived(isOnlyHere(field));
  const country = $derived(countryOf(field));

  const uses = $derived.by((): NoteAction[] => {
    if (before !== undefined)
      return [
        {
          label: t.use,
          onselect: () => {
            void onreply({ reply: "write", value: { is: "text", text: before }, here: false });
          },
        },
      ];
    if (field.state.is !== "look") return [];
    return [
      {
        label: t.use,
        onselect: () => {
          void onreply({ reply: "accept" });
        },
      },
    ];
  });

  const options = $derived.by((): MenuItem[] => {
    if (askers || field.state.is !== "ready") return [];
    const back: MenuItem = {
      label: t.takeBack,
      onselect: () => {
        void onreply({ reply: "clear" });
      },
    };
    if (isHere) return [back];
    const { value, from } = field.state.proposal;
    if (value === null || from.is !== "library") return [];
    const here: MenuItem = {
      label: t.onlyHere,
      onselect: () => {
        void onreply({ reply: "write", value, here: true });
      },
    };
    // The answer to other words is here only because the person accepted it for this question.
    return from.question === null ? [here] : [here, back];
  });

  const menu = $derived<MenuItem[]>([
    ...options,
    ...(ondraft ? [{ label: words.t.help.ask.answer, onselect: ondraft }] : []),
  ]);
</script>

{#snippet about()}
  {#if hasOptional && !question.is_required}<span class="text-text-2">{t.optional}</span>{/if}
  {#if askers && country !== null}
    <span class="text-text-2">{countryName(country, words.locale)}</span>
  {/if}
{/snippet}

<!-- What the form says about the question, which can change the answer. -->
{#snippet help()}
  {#if question.description !== ""}
    <p {lang} class="px-2.5 text-note wrap-anywhere whitespace-pre-line text-text-2">
      {question.description}
    </p>
  {/if}
  {#if question.is_cut}<p class="px-2.5 text-note text-text-2">{t.cut}</p>{/if}
{/snippet}

{#snippet copying(what: string)}
  <IconButton
    label="{t.copy}: {question.label}"
    icon={isCopied ? "check" : "copy"}
    onclick={() => {
      oncopy?.(what);
    }}
  />
{/snippet}

{#if row.is === "answer"}
  <AnswerLine
    {question}
    kind={kindOf(field)}
    value={row.value}
    {country}
    {lang}
    {turn}
    text={row.text}
    isSure={row.isSure}
    onanswer={(value: Answer | null) =>
      onreply(value === null ? { reply: "clear" } : { reply: "write", value, here: isHere })}
    {about}
  >
    {#snippet details()}
      {@render help()}
      {#if former !== undefined || !row.isSure}
        <div class="px-2">
          <Note actions={uses}>
            {#if former === undefined}
              {t.check}
            {:else}
              {t.former} <q>{former}</q>{#if field.state.is === "open" && field.state.before}:
                {field.state.before.text}{/if}
            {/if}
          </Note>
        </div>
      {/if}
      {#if drafted}<div class="px-2">{@render drafted()}</div>{/if}
      {@render askers?.()}
    {/snippet}
    {#snippet actions()}
      {#if oncopy && text !== undefined}{@render copying(text)}{/if}
      {#if menu.length > 0}
        <Menu label="{words.t.jobs.options}: {question.label}" icon="more" items={menu} />
      {/if}
    {/snippet}
  </AnswerLine>
{:else}
  <div class="flex items-start gap-2">
    <div class="min-w-0 flex-1">
      <div class="grid px-2.5 py-1">
        <p class="flex flex-wrap gap-x-2 text-note text-text-2">
          <span {lang} class="wrap-anywhere">{question.label}</span>{@render about()}
        </p>
        {#if row.is === "page"}
          <p class="text-text-2">{t[row.why]}</p>
        {:else if row.isReady}
          <p>{t[row.document]}</p>
        {:else}
          <p class="text-text-2">
            {t.noLetter}
            <button
              type="button"
              class="rounded-control px-1.5 font-medium text-text-2 transition-colors hover:bg-hover hover:text-text"
              onclick={onletter}
            >
              {t.openLetter}
            </button>
          </p>
        {/if}
      </div>
      {@render help()}
      {@render askers?.()}
    </div>
    {#if oncopy && text !== undefined && row.is === "file"}{@render copying(text)}{/if}
  </div>
{/if}
