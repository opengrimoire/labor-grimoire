<script lang="ts">
  import {
    WEIGHTS,
    type CvView,
    type JobChange,
    type JobRequirement,
    type NewAnswer,
    type NewTruth,
    type Weight,
  } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Dot from "$lib/ui/Dot.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Note, { type NoteAction } from "$lib/ui/Note.svelte";
  import Select from "$lib/ui/Select.svelte";
  import AnswerField from "./AnswerField.svelte";
  import type { Thing } from "./answers";
  import { AnswerDraft } from "./drafts.svelte";
  import type { Links } from "./links.svelte";
  import { SHAPES, standingText } from "./standing";

  interface Props {
    requirement: JobRequirement;
    links: Links;
    view: CvView;
    /** Stores a correction, and gives whether it is stored. */
    change: (changes: readonly JobChange[]) => Promise<boolean>;
    answer: (answer: NewAnswer) => Promise<boolean>;
  }

  const { requirement, links, view, change, answer }: Props = $props();
  const t = $derived(words.t.jobs);
  const { id } = $derived(requirement);
  const answers = $derived(links.answersOf(id));
  const facts = $derived(answers?.facts.map((one) => one.id) ?? []);
  const isOpen = $derived(links.isPicked("requirement", id));
  /** Proposals that a note shows. The field for a new fact finds all the others. */
  const MOST_CLOSE = 3;

  let root = $state<HTMLElement>();
  /** The new fact stays here while the person looks at another requirement. */
  let draft = $state<AnswerDraft>();

  const say = (said: readonly string[] | null): void => {
    void change([{ change: "answer", id, answers: said }]);
  };
  const add = (thing: string): void => {
    void change([{ change: "add_answer", id, answer: thing }]);
  };

  const actions = $derived.by((): NoteAction[] => {
    if (!isOpen) return [];
    if (!requirement.relevant) {
      return [{ label: t.count, onselect: () => void change([{ change: "count", id, relevant: true }]) }];
    }
    if (!answers || draft) return [];
    const list: NoteAction[] = [
      { label: t.answer.add, onselect: () => (draft = new AnswerDraft(requirement.condition)) },
    ];
    if (answers.standing === "unclear") {
      list.push({
        label: t.notMine,
        onselect: () => {
          say([]);
        },
      });
    }
    if (answers.isOwn) {
      list.push({
        label: t.propose,
        onselect: () => {
          say(null);
        },
      });
    }
    list.push({
      label: t.ignore,
      onselect: () => void change([{ change: "count", id, relevant: false }]),
    });
    return list;
  });

  const weights = $derived(WEIGHTS.map((value) => ({ value, label: t.weights[value] })));

  /** Everything that can add or take away a button of this note. */
  const content = (): unknown => [actions, answers];
  /** Whether the focus was in the note before the page changed. */
  let hadFocus = false;

  $effect.pre(() => {
    void content();
    hadFocus = root?.contains(document.activeElement) ?? false;
  });

  // The button that the person pressed can go away with its change, and then the note takes the focus.
  $effect(() => {
    void content();
    if (!hadFocus || document.activeElement !== document.body) return;
    root?.querySelector<HTMLElement>("[aria-pressed]")?.focus({ preventScroll: true });
  });
</script>

{#snippet things(label: string, list: readonly Thing[], action: "drop" | "place" | "take")}
  <ul aria-label={label} class={action === "take" ? undefined : "max-h-64 overflow-y-auto"}>
    {#each list as thing (thing.id)}
      {const drop = () => {
        void change([{ change: "drop_answer", id, answer: thing.id }]);
      }}
      <li class="flex items-start gap-1">
        <span class="min-w-0 flex-1 py-0.5 wrap-anywhere">{thing.text}</span>
        {#if action === "drop"}
          <IconButton small icon="close" label={t.wrong} onclick={drop} />
        {:else if action === "take"}
          <IconButton
            small
            icon="check"
            label={t.right}
            onclick={() => {
              add(thing.id);
            }}
          />
        {:else}
          <Menu
            icon="more"
            label="{t.options}: {thing.text}"
            items={[
              {
                label: t.keep,
                onselect: () => void change([{ change: "decide", id: thing.id, decision: "keep" }]),
              },
              { label: t.wrong, onselect: drop },
            ]}
          />
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet details()}
  {#if answers && requirement.relevant}
    {#if draft}
      <AnswerField
        {draft}
        things={[...view.lines, ...view.others]}
        language={view.language}
        known={facts}
        onadd={(truth: NewTruth) =>
          answer({ ...truth, requirement: id, id: crypto.randomUUID(), language: view.language })}
        onchoose={add}
        onclose={() => {
          draft = undefined;
        }}
      />
    {:else if isOpen}
      {const onPage = $derived(answers.facts.filter(({ id: fact }) => links.isOnPage(fact)))}
      {const aside = $derived(answers.facts.filter(({ id: fact }) => !links.isOnPage(fact)))}
      {#if onPage.length > 0}{@render things(t.standing.shown, onPage, "drop")}{/if}
      {#if aside.length > 0}
        {#if onPage.length > 0}<p class="pt-1 text-pencil">{t.standing.aside}</p>{/if}
        {@render things(t.standing.aside, aside, "place")}
      {/if}
      {#if facts.length === 0 && answers.close.length > 0}
        <p class="pt-1 text-pencil">{t.close}</p>
        {@render things(t.close, answers.close.slice(0, MOST_CLOSE), "take")}
      {/if}
      <div class="-ml-1 flex">
        <Select
          label={t.weight}
          labelHidden
          quiet
          options={weights}
          value={requirement.weight}
          onselect={(weight: Weight) => void change([{ change: "weigh", id, weight }])}
        />
      </div>
    {/if}
  {/if}
{/snippet}

<div bind:this={root}>
  <Note
    selected={links.requirements.has(id)}
    onselect={() => {
      links.toggle("requirement", id);
    }}
    {details}
    {actions}
  >
    <span class={["inline-flex gap-1.5", !requirement.relevant && "text-text-3"]}>
      {#if !requirement.relevant}
        {t.ignored}
      {:else if answers}
        <Dot shape={SHAPES[answers.standing]} />{standingText(t.standing, answers)}
      {/if}
      <span class="sr-only">{requirement.text}</span>
    </span>
  </Note>
</div>
