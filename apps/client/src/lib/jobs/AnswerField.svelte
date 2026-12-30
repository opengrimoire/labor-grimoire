<script lang="ts">
  import { LEVELS, type Language, type NewTruth } from "$lib/backend";
  import { SPOKEN } from "$lib/profile/spoken";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { fold } from "$lib/ui/options";
  import Select from "$lib/ui/Select.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import type { AnswerDraft, Where } from "./drafts.svelte";

  interface Props {
    draft: AnswerDraft;
    /** What the profile has: the jobs and studies where a fact can go, and the texts that say something already. */
    things: readonly { readonly id: string; readonly kind: string; readonly text: string }[];
    language: Language;
    /** What is used already, so nobody has to choose it. */
    known?: readonly string[];
    /** Stores a new fact, and gives whether it is stored. */
    onadd: (truth: NewTruth) => Promise<boolean>;
    /** The person chose something that the profile has already. Without it, nothing is offered. */
    onchoose?: (id: string) => void;
    onclose: () => void;
  }

  const { draft, things, language, known = [], onadd, onchoose, onclose }: Props = $props();
  const t = $derived(words.t.jobs.answer);
  const MOST_FOUND = 3;

  let isPending = $state(false);

  const places = $derived<readonly { value: Where; label: string }[]>([
    ...(["skill", "certificate", "license", "language"] as const).map((value) => ({
      value,
      label: t.kinds[value],
    })),
    ...things
      .filter(({ kind }) => kind === "entry")
      .map(({ id, text }) => ({ value: `entry:${id}` as const, label: text })),
  ]);
  const spoken = $derived(
    SPOKEN.map((one) => ({ value: one.code, label: one[words.language] })).toSorted((one, other) =>
      one.label.localeCompare(other.label, words.language),
    ),
  );
  const levels = $derived([
    { value: "", label: words.t.profile.levels.unknown },
    ...LEVELS.map((value) => ({
      value,
      label: value === "native" ? words.t.profile.levels.native : value,
    })),
  ]);

  /** The text of the fact. A language has its own name, in the language of the document. */
  const text = $derived(
    draft.where === "language"
      ? (SPOKEN.find(({ code }) => code === draft.spoken)?.[language] ?? "")
      : draft.text.trim(),
  );

  /** What the profile already says with these words, so that nobody has to write it twice. */
  const found = $derived.by(() => {
    const parts = fold(text).split(/\s+/u).filter(Boolean);
    if (parts.length === 0 || !onchoose) return [];
    return things
      .filter(
        ({ id, kind, text: said }) =>
          // An introduction speaks of a whole life, so it answers nothing.
          kind !== "introduction" && !known.includes(id) && parts.every((part) => fold(said).includes(part)),
      )
      .slice(0, MOST_FOUND);
  });

  async function add(): Promise<void> {
    if (text === "" || isPending) return;
    isPending = true;
    const isStored = await onadd({ entry: draft.entry, fact: draft.kind, text });
    isPending = false;
    if (isStored) onclose();
  }

  function focusFirst(form: HTMLElement): void {
    form.querySelector<HTMLElement>("input, [role=combobox]")?.focus({ preventScroll: true });
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  {@attach focusFirst}
  class="grid gap-2 pt-1 pb-2"
  role="group"
  aria-label={t.add}
  onkeydown={(event) => {
    // An open list closes first.
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (event.target instanceof Element && event.target.getAttribute("aria-expanded") === "true") return;
    event.preventDefault();
    onclose();
  }}
>
  {#if draft.where === "language"}
    <Select
      label={t.spoken}
      labelHidden
      options={[{ value: "", label: t.spoken }, ...spoken]}
      value={draft.spoken}
      onselect={(code: string) => (draft.spoken = code)}
    />
    <Select
      label={words.t.profile.level}
      labelHidden
      options={levels}
      value={draft.level ?? ""}
      onselect={(value: string) => (draft.level = LEVELS.find((one) => one === value) ?? null)}
    />
  {:else}
    <TextField
      label={t.text}
      labelHidden
      placeholder={t.text}
      lang={language}
      bind:value={draft.text}
      onkeydown={(event) => {
        if (event.key !== "Enter" || event.isComposing) return;
        event.preventDefault();
        void add();
      }}
    />
  {/if}
  <Select
    label={t.where}
    labelHidden
    options={places}
    value={draft.where}
    onselect={(where: Where) => (draft.where = where)}
  />
  {#if found.length > 0}
    <div class="text-note">
      <p class="text-text-2">{t.found}</p>
      <ul>
        {#each found as { id, text: said } (id)}
          <li>
            <button
              type="button"
              class="-ml-1.5 min-h-6 text-left wrap-anywhere rounded-control px-1.5 font-medium text-text-2 transition-colors hover:bg-hover hover:text-text"
              onclick={() => {
                onchoose?.(id);
                onclose();
              }}
            >
              {said}
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
  <div class="flex flex-wrap gap-1">
    <Button pending={isPending} disabled={text === ""} onclick={() => void add()}>{t.save}</Button>
    <Button kind="quiet" onclick={onclose}>{t.cancel}</Button>
  </div>
</div>
