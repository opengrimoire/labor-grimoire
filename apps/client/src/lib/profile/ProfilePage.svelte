<script lang="ts">
  import { onMount, tick, type Snippet } from "svelte";
  import { ENTRY_KINDS, LEVELS, type EntryKind, type Fact, type Language, type Level } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Dialog from "$lib/ui/Dialog.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Contact from "./Contact.svelte";
  import DateButton from "./DateButton.svelte";
  import { showDate } from "./dates";
  import { drag } from "./drag";
  import EntryBlock from "./EntryBlock.svelte";
  import FactList from "./FactList.svelte";
  import { intake } from "./intake.svelte";
  import IntakeActions from "./IntakeActions.svelte";
  import IntakeResults from "./IntakeResults.svelte";
  import LineOf from "./Line.svelte";
  import OriginalPane from "./OriginalPane.svelte";
  import PairBar from "./PairBar.svelte";
  import PasteField from "./PasteField.svelte";
  import Row from "./Row.svelte";
  import { Sheet, type Place } from "./sheet.svelte";
  import { SPOKEN } from "./spoken";
  import { profile } from "./store.svelte";
  import When from "./When.svelte";

  const t = $derived(words.t.profile);
  const sheet = new Sheet(profile);

  /** They are always on the page. The other kinds appear with their first line. */
  const USUAL: readonly EntryKind[] = ["job", "study"];
  const INTRODUCTIONS = { entry: null, kind: "introduction" } as const;
  const SKILLS = { entry: null, kind: "skill" } as const;
  const SPEAKS = { entry: null, kind: "language" } as const;
  const CERTIFICATES = { entry: null, kind: "certificate" } as const;
  const LICENSES = { entry: null, kind: "license" } as const;
  const STATEMENTS = { entry: null, kind: "statement" } as const;

  const person = $derived(profile.view?.dossier.profile.person);
  const { pair } = sheet;
  /** The page has everything, and not only what has no text in a language. */
  const isWhole = $derived(pair.only === undefined);
  const introductions = $derived(sheet.introductions().filter(({ id }) => pair.shows(id)));
  const spoken = $derived(
    sheet.facts(SPEAKS).flatMap(({ thing }) => (thing?.kind === "language" ? [thing.language] : [])),
  );
  const drafts = $derived(sheet.drafts);

  const levels = $derived([
    { value: "", label: t.levels.unknown },
    ...LEVELS.map((value) => ({ value, label: value === "native" ? t.levels.native : value })),
  ]);

  const languageItems = $derived.by((): MenuItem[] => {
    const [first, second] = pair.languages;
    if (first === undefined) return [];
    if (second === undefined) {
      return pair.spare === undefined
        ? []
        : [{ label: t.pair.also[pair.spare], onselect: () => void writeAlso() }];
    }
    return [
      pair.isOpen
        ? {
            label: t.pair.close,
            onselect: () => {
              pair.close();
            },
          }
        : {
            label: t.pair.open,
            onselect: () => {
              pair.open();
            },
          },
      { label: t.pair.first[second], onselect: () => void sheet.setLanguages([second, first]) },
      { label: t.pair.stop[second], onselect: () => void stopWriting(first) },
    ];
  });

  async function writeAlso(): Promise<void> {
    const { languages, spare } = pair;
    if (spare !== undefined && (await sheet.setLanguages([...languages, spare]))) pair.open();
  }

  async function stopWriting(left: Language): Promise<void> {
    if (await sheet.setLanguages([left])) pair.close();
  }

  let showButton: HTMLButtonElement | undefined;

  function keepShowButton(button: HTMLButtonElement): () => void {
    showButton = button;
    return () => {
      showButton = undefined;
    };
  }

  /** The button that was pressed goes away with the pane, so the focus goes to the one that brings it back. */
  async function hideOriginal(): Promise<void> {
    sheet.original.toggle();
    await tick();
    showButton?.focus();
  }

  async function showOriginal(): Promise<void> {
    sheet.original.toggle();
    await tick();
    document.querySelector<HTMLElement>("[data-original]")?.focus();
  }

  /** Whether a list of the person is on the page. The usual ones are there also without a line. */
  const has = (place: Place): boolean => sheet.facts(place).some(({ id }) => pair.shows(id));

  onMount(() => {
    // The first page is gone, and the focus with it.
    if (document.activeElement !== document.body) return;
    if (person?.name === "") void sheet.focus("contact-name");
    else sheet.root?.focus({ preventScroll: true });
  });

  function drop(item: string, list: string, to: number): void {
    const [of, ...rest] = list.split(":");
    const name = rest.join(":");
    const places: readonly Place[] = [SKILLS, SPEAKS, CERTIFICATES, LICENSES, STATEMENTS];
    const place: Place | undefined =
      of === "entry" ? { entry: name, kind: "statement" } : places.find(({ kind }) => kind === name);
    if (place) void sheet.put(item, place, to);
  }

  /** Shows where the thing with the focus comes from. */
  function onfocusin({ target }: FocusEvent): void {
    const thing = target instanceof Element ? target.closest<HTMLElement>("[data-of]") : null;
    if (thing?.dataset["of"] !== undefined) sheet.original.visit(thing.dataset["of"]);
  }

  /** The keys of the page. A menu, a date or a dialog on top of it keeps its own. */
  function onkeydown(event: KeyboardEvent): void {
    const { target, key } = event;
    if (event.defaultPrevented || !(target instanceof Element)) return;
    if (target.closest("[role=dialog], [role=menu], [role=combobox], dialog")) return;
    if ((event.ctrlKey || event.metaKey) && !event.altKey) {
      const letter = key.toLowerCase();
      if (letter !== "z" && letter !== "y") return;
      event.preventDefault();
      void (letter === "y" || event.shiftKey ? profile.redo() : profile.undo());
      return;
    }
    if (event.altKey || event.shiftKey || !(target instanceof HTMLTextAreaElement)) return;
    const { selectionStart, selectionEnd, value } = target;
    if (selectionStart !== selectionEnd) return;
    const isLeaving =
      (key === "ArrowUp" && selectionStart === 0) || (key === "ArrowDown" && selectionEnd === value.length);
    if (isLeaving && sheet.go(key === "ArrowUp" ? -1 : 1)) event.preventDefault();
  }
</script>

<svelte:window {onkeydown} />

{#snippet section(title: string, children: Snippet, action?: Snippet)}
  <section aria-label={title} class="pt-8">
    <Row {sheet}><h2 class="pb-1 pl-2.5 text-section font-semibold">{title}</h2></Row>
    {@render children()}
    {#if action && isWhole}
      <Row {sheet}>
        <div class="-ml-0.5 flex flex-wrap gap-x-2">{@render action()}</div>
      </Row>
    {/if}
  </section>
{/snippet}

{#snippet add(label: string, onclick: () => void)}
  <Button kind="quiet" {onclick}>{label}</Button>
{/snippet}

{#snippet level(fact: Fact)}
  {#if fact.kind === "language"}
    <Select
      label={t.level}
      labelHidden
      quiet
      options={levels}
      value={fact.level ?? ""}
      onselect={(value: string) => {
        const level: Level | null = LEVELS.find((one) => one === value) ?? null;
        void sheet.ask(() => [
          { change: "fact_kind", id: fact.id, fact: { kind: "language", language: fact.language, level } },
        ]);
      }}
    />
  {/if}
{/snippet}

{#snippet given(fact: Fact)}
  {#if fact.kind === "certificate"}
    {const { id, organization, date } = $derived(fact)}
    <span class="text-text-2">
      <Ink
        name="{id}-organization"
        label={t.line.organization}
        placeholder={t.line.organization}
        text={organization}
        turn={sheet.turn}
        write={(text: string, step: string) =>
          sheet.ask(
            () => [{ change: "fact_kind", id, fact: { kind: "certificate", organization: text, date } }],
            step,
          )}
        onenter={() => void sheet.add(CERTIFICATES, id)}
      />
    </span>
    <DateButton
      label={t.dates.date}
      shown={date === null ? "" : showDate(date, words.locale)}
      empty={t.dates.addOne}
      open={sheet.dated === id}
      onopen={(open) => (sheet.dated = open ? id : undefined)}
    >
      <When
        label={t.dates.date}
        {date}
        write={(next) =>
          void sheet.ask(
            () => [{ change: "fact_kind", id, fact: { kind: "certificate", organization, date: next } }],
            `${id}-date`,
          )}
      />
    </DateButton>
  {/if}
{/snippet}

{#if person}
  <div class="flex flex-1 flex-col min-[62rem]:flex-row">
    <div
      bind:this={sheet.root}
      {@attach drag(drop)}
      {onfocusin}
      tabindex="-1"
      class={[
        "@container relative min-w-0 flex-1 pb-12 outline-none",
        pair.isOpen ? "[--paper:60rem]" : "[--paper:46rem]",
      ]}
    >
      <!-- The margin has the color of the frame along the whole page. -->
      <div
        class="absolute inset-y-0 right-0 left-[min(var(--paper),100%-16rem)] hidden border-l border-rule bg-frame @min-[44rem]:block"
      ></div>
      <div class="relative">
        <h1 class="sr-only">{words.t.navigation.profile}</h1>
        <div class="pointer-events-none sticky top-0 z-10">
          <Row {sheet}>
            <div
              class="pointer-events-auto -ml-2 flex flex-wrap items-center justify-end gap-1 bg-surface py-2"
            >
              <IconButton
                label={t.undo}
                icon="undo"
                disabled={profile.view?.can_undo !== true}
                onclick={() => void profile.undo()}
              />
              <IconButton
                label={t.redo}
                icon="redo"
                disabled={profile.view?.can_redo !== true}
                onclick={() => void profile.redo()}
              />
              <div class="flex-1" role="alert">
                {#if profile.hasFailed}
                  <p class="flex gap-2 px-2">
                    <span class="mt-0.5 text-caution"><Icon name="caution" /></span>{t.failed}
                  </p>
                {/if}
              </div>
              <Button
                kind="quiet"
                onclick={() => {
                  intake.open();
                }}
              >
                {words.t.start.bring}
              </Button>
              {#if languageItems.length > 0}
                <Menu kind="quiet" label={t.pair.label} items={languageItems} />
              {/if}
              {#if sheet.original.shown && !sheet.original.isOpen}
                <Button kind="quiet" attach={keepShowButton} onclick={() => void showOriginal()}>
                  {t.file.show}
                </Button>
              {/if}
              {#if drafts.length > 0 && isWhole}
                <Button kind="main" onclick={() => void sheet.confirmDrafts(drafts)}>{t.confirmAll}</Button>
              {/if}
            </div>
            {#if pair.isOpen}<PairBar {sheet} />{/if}
            {#if !intake.isOpen && intake.phase.is !== "waiting"}
              <div class="pointer-events-auto flex gap-2 border-b border-rule bg-surface pb-2">
                <div class="flex-1"><IntakeResults /></div>
                {#if intake.phase.is === "ended"}
                  <IconButton
                    label={words.t.start.close}
                    icon="close"
                    onclick={() => {
                      intake.forget();
                    }}
                  />
                {/if}
              </div>
            {/if}
          </Row>
        </div>

        {#if intake.isOpen}
          <Dialog
            title={words.t.start.bring}
            onclose={() => {
              intake.close();
            }}
          >
            <PasteField rows={10} />
            {#snippet actions()}
              <Button
                kind="quiet"
                onclick={() => {
                  intake.close();
                }}
              >
                {words.t.start.close}
              </Button>
              <IntakeActions />
            {/snippet}
          </Dialog>
        {/if}

        {#if isWhole}<Contact {sheet} {person} />{/if}

        {#snippet introductionLines()}
          {#each introductions as line (line.id)}
            <Row
              {sheet}
              notes={sheet.notes([line.id])}
              drafts={line.thing?.state === "draft"
                ? { ids: [line.id], origin: line.thing.origin }
                : undefined}
              questions={sheet.original.differences([line.id])}
            >
              {#if line.thing && (introductions.length > 1 || line.thing.direction !== "")}
                {const { id, direction } = $derived(line.thing)}
                <div class="pt-2 pl-2.5 text-note text-text-3">
                  <Ink
                    name="{id}-direction"
                    label={t.line.direction}
                    placeholder={t.line.direction}
                    text={direction}
                    turn={sheet.turn}
                    write={(text: string, step: string) =>
                      sheet.ask(() => [{ change: "write_direction", id, direction: text }], step)}
                    onenter={() => sheet.go(1)}
                  />
                </div>
              {/if}
              <LineOf
                {sheet}
                {line}
                place={INTRODUCTIONS}
                writes={INTRODUCTIONS}
                placeholder={t.line.introduction}
              />
            </Row>
          {/each}
        {/snippet}
        {#snippet addIntroduction()}
          {@render add(t.add.introduction, () => void sheet.add(INTRODUCTIONS))}
        {/snippet}
        {#if isWhole || introductions.length > 0}
          {@render section(t.sections.introduction, introductionLines, addIntroduction)}
        {/if}

        {#each ENTRY_KINDS as kind (kind)}
          {const entries = $derived(sheet.shownEntries(kind))}
          {#if entries.length > 0 || (isWhole && USUAL.includes(kind))}
            {#snippet blocks()}
              {#each entries as entry (entry.id)}<EntryBlock {sheet} {entry} />{/each}
            {/snippet}
            {#snippet addEntry()}
              {@render add(t.add[kind], () => void sheet.addEntry(kind))}
            {/snippet}
            {@render section(t.sections[kind], blocks, addEntry)}
          {/if}
        {/each}

        {#snippet skills()}
          <FactList {sheet} place={SKILLS} writes={SKILLS} placeholder={t.line.skill} columns />
        {/snippet}
        {#snippet addSkill()}
          {@render add(t.add.skill, () => void sheet.add(SKILLS))}
        {/snippet}
        {#if isWhole || has(SKILLS)}
          {@render section(t.sections.skill, skills, addSkill)}
        {/if}

        {#snippet speaks()}
          <FactList {sheet} place={SPEAKS} placeholder={t.line.language} more={level} />
        {/snippet}
        {#snippet addLanguage()}
          <Menu
            kind="quiet"
            label={t.add.language}
            items={SPOKEN.filter(({ code }) => !spoken.includes(code))
              .map((one) => ({ label: one[words.language], onselect: () => void sheet.addSpoken(one) }))
              .sort((one, other) => one.label.localeCompare(other.label, words.locale))}
          />
        {/snippet}
        {#if isWhole || has(SPEAKS)}
          {@render section(t.sections.language, speaks, addLanguage)}
        {/if}

        {#if has(CERTIFICATES) || has(LICENSES)}
          {#snippet papers()}
            <FactList
              {sheet}
              place={CERTIFICATES}
              writes={CERTIFICATES}
              placeholder={t.line.certificate}
              more={given}
            />
            <FactList {sheet} place={LICENSES} writes={LICENSES} placeholder={t.line.license} />
          {/snippet}
          {#snippet addPaper()}
            {@render add(t.add.certificate, () => void sheet.add(CERTIFICATES))}
            {@render add(t.add.license, () => void sheet.add(LICENSES))}
          {/snippet}
          {@render section(t.sections.certificate, papers, addPaper)}
        {/if}

        {#if has(STATEMENTS)}
          {#snippet statements()}
            <FactList {sheet} place={STATEMENTS} writes={STATEMENTS} placeholder={t.line.statement} />
          {/snippet}
          {#snippet addStatement()}
            {@render add(t.add.statement, () => void sheet.add(STATEMENTS))}
          {/snippet}
          {@render section(t.sections.statement, statements, addStatement)}
        {/if}

        {#if isWhole}
          <div class="pt-8">
            <Row {sheet}>
              <Menu
                label={t.add.label}
                items={[
                  { label: t.add.project, onselect: () => void sheet.addEntry("project") },
                  { label: t.add.course, onselect: () => void sheet.addEntry("course") },
                  { label: t.add.volunteer, onselect: () => void sheet.addEntry("volunteer") },
                  { label: t.add.certificate, onselect: () => void sheet.add(CERTIFICATES) },
                  { label: t.add.license, onselect: () => void sheet.add(LICENSES) },
                  { label: t.add.statement, onselect: () => void sheet.add(STATEMENTS) },
                ]}
              />
            </Row>
          </div>
        {/if}
      </div>
    </div>
    {#if sheet.original.isOpen && sheet.original.shown}
      <OriginalPane {sheet} review={sheet.original.shown} onhide={() => void hideOriginal()} />
    {/if}
  </div>
{:else}
  <div class="grid justify-items-start gap-3 p-8">
    <h1 class="sr-only">{words.t.navigation.profile}</h1>
    <p class="flex gap-2" role="alert">
      <span class="mt-0.5 text-caution"><Icon name="caution" /></span>{t.unread}
    </p>
    <Button onclick={() => void profile.load()}>{t.again}</Button>
  </div>
{/if}
