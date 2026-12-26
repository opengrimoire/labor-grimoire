<script lang="ts">
  import { tick } from "svelte";
  import { preferences } from "$lib/app/preferences.svelte";
  import { ENTRY_KINDS, type FactKind, type Review } from "$lib/backend";
  import { help } from "$lib/help/help.svelte";
  import HelpNote from "$lib/help/HelpNote.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import Select from "$lib/ui/Select.svelte";
  import type { Open, Target } from "./original.svelte";
  import type { Sheet } from "./sheet.svelte";

  const { sheet, review, onhide }: { sheet: Sheet; review: Review; onhide: () => void } = $props();
  const t = $derived(words.t.profile);
  const { original } = $derived(sheet);
  const { unplaced, marks } = $derived(original);

  let pane = $state<HTMLElement>();
  let text = $state<HTMLElement>();

  const nameOf = ({ name }: Review): string => name || t.file.pasted;

  /** Keeps the marked lines in view. Only this text moves, and not the page. */
  $effect(() => {
    const line = text?.children[marks[0] ?? -1];
    if (!text || !(line instanceof HTMLElement)) return;
    const { offsetTop: top, offsetHeight: height } = line;
    const isInView = top >= text.scrollTop && top + height <= text.scrollTop + text.clientHeight;
    if (!isInView) text.scrollTop = top - text.clientHeight / 3;
  });

  type Unplaced = (typeof unplaced)[number];

  /** The kinds of facts that need nothing more than their text. */
  const KINDS: readonly {
    readonly name: "skill" | "certificate" | "license" | "statement";
    fact: FactKind;
  }[] = [
    { name: "skill", fact: { kind: "skill" } },
    { name: "certificate", fact: { kind: "certificate", organization: "", date: null } },
    { name: "license", fact: { kind: "license" } },
    { name: "statement", fact: { kind: "statement" } },
  ];

  const entries = $derived(ENTRY_KINDS.flatMap((kind) => sheet.entries(kind)));

  async function place(question: Unplaced, target: Target): Promise<void> {
    const id = await original.place(question, target);
    if (id !== undefined) await sheet.focus(id);
  }

  function places(question: Unplaced): MenuItem[] {
    return [
      ...entries.map(({ id, role, organization, kind }) => ({
        label: [sheet.wording(role).text, organization].filter(Boolean).join(", ") || t.entry[kind].role,
        onselect: () => void place(question, { entry: id, fact: { kind: "statement" } }),
      })),
      ...KINDS.map(({ name, fact }) => ({
        label: t.file.kinds[name],
        onselect: () => void place(question, { entry: null, fact }),
      })),
    ];
  }

  async function leave(questions: readonly Open[]): Promise<void> {
    await original.leave(questions);
    await tick();
    if (document.activeElement === document.body) pane?.focus({ preventScroll: true });
  }

  async function end(): Promise<void> {
    await original.end(review.id);
    await sheet.keepFocus();
  }

  /** Goes to what the profile has from a line. A press that selects words of the file does nothing more. */
  function open(line: number): void {
    if (getSelection()?.isCollapsed === false) return;
    const question = original.questionAt(line);
    if (question) {
      original.ask(question);
      sheet.showQuestion(question.key, question.matter.kind === "unplaced" ? pane : sheet.root);
      return;
    }
    void sheet.focusFirst(original.thingsAt(line));
  }
</script>

<!-- What the file says, beside the profile. In a narrow window it stands below it. -->
<section
  bind:this={pane}
  data-original
  aria-label={t.file.label}
  tabindex="-1"
  class="sticky bottom-0 z-10 flex h-[45dvh] shrink-0 flex-col border-t border-rule bg-surface outline-none min-[62rem]:top-0 min-[62rem]:h-dvh min-[62rem]:w-[clamp(22rem,36%,32rem)] min-[62rem]:self-start min-[62rem]:border-t-0 min-[62rem]:border-l"
>
  <div class="flex items-center justify-between gap-2 border-b border-rule py-2 pr-2 pl-4">
    {#if original.reviews.length > 1}
      <div class="-ml-1 min-w-0">
        <Select
          label={t.file.label}
          labelHidden
          quiet
          options={original.reviews.map((one) => ({ value: one.id, label: nameOf(one) }))}
          value={review.id}
          onselect={(id: string) => {
            original.choose(id);
          }}
        />
      </div>
    {:else}
      <h2 class="truncate font-semibold">{nameOf(review)}</h2>
    {/if}
    <div class="flex shrink-0">
      {#if preferences.help}
        <Button kind="quiet" onclick={() => void help.ask({ task: "cv", review: review.id }, words.language)}>
          {words.t.help.ask.cv}
        </Button>
      {/if}
      <Button kind="quiet" onclick={onhide}>{t.file.hide}</Button>
      <Button kind="quiet" onclick={() => void end()}>{t.file.end}</Button>
    </div>
  </div>
  {#each help.of("cv", review.id) as offer (offer.place)}
    <div class="border-b border-rule px-4 py-2">
      <HelpNote {offer} lang={review.language} />
    </div>
  {/each}
  <div class="flex min-h-0 flex-1 min-[62rem]:flex-col">
    {#if unplaced.length > 0}
      <div
        class="w-2/5 shrink-0 overflow-auto border-r border-rule px-4 py-3 min-[62rem]:max-h-2/5 min-[62rem]:w-auto min-[62rem]:border-r-0 min-[62rem]:border-b"
      >
        <div class="flex flex-wrap items-center justify-between gap-x-2">
          <h3 class="font-semibold">{t.file.unplaced}</h3>
          {#if unplaced.length > 1}
            <button
              type="button"
              class="-mx-1 min-h-6 rounded-control px-1 text-left text-note text-text-2 hover:bg-hover"
              onclick={() => void leave(unplaced)}
            >
              {t.file.leaveAll}
            </button>
          {/if}
        </div>
        <ul aria-label={t.file.unplaced}>
          {#each unplaced as question (question.key)}
            <li data-question={question.key} class="pt-2">
              <button
                type="button"
                aria-pressed={original.isAt(question.key)}
                class={[
                  "-ml-2.5 block border-l-2 pl-2 text-left wrap-anywhere",
                  original.isAt(question.key) ? "border-pencil" : "border-transparent",
                ]}
                onclick={() => {
                  original.ask(question);
                }}
              >
                {question.matter.text}
              </button>
              <div class="-ml-3 flex flex-wrap items-center">
                <Menu kind="quiet" label={t.file.place} items={places(question)} />
                <Button kind="quiet" onclick={() => void leave([question])}>{t.file.leave}</Button>
              </div>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
    <!-- The keyboard scrolls the text. It reaches the same facts in the profile, so a line is no button. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      bind:this={text}
      role="region"
      aria-label={t.file.text}
      tabindex="0"
      class="relative min-w-0 flex-1 overflow-auto px-4 py-3 -outline-offset-2"
    >
      {#each review.lines as line, at (at)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <p
          class="min-h-5 wrap-anywhere whitespace-pre-wrap text-text-2"
          onclick={() => {
            open(at);
          }}
        >
          {#if marks.includes(at)}
            <mark
              class="bg-pencil-soft text-text underline decoration-pencil decoration-2 underline-offset-3"
            >
              {line}
            </mark>
          {:else}{line}{/if}
        </p>
      {/each}
    </div>
  </div>
</section>
