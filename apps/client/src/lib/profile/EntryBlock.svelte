<script lang="ts">
  import { ENTRY_KINDS, type Entry, type Language } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import Dates from "./Dates.svelte";
  import FactList from "./FactList.svelte";
  import Row from "./Row.svelte";
  import type { Sheet } from "./sheet.svelte";
  import Wordings from "./Wordings.svelte";

  const { sheet, entry }: { sheet: Sheet; entry: Entry } = $props();
  const t = $derived(words.t.profile);
  const names = $derived(t.entry[entry.kind]);

  const { pair } = $derived(sheet);
  const { id } = $derived(entry);
  const role = $derived(sheet.wording(entry.role));
  const isDraft = $derived(entry.state === "draft");
  const place = $derived({ entry: id, kind: "statement" } as const);
  const isEmpty = $derived(sheet.facts(place).length === 0);

  const items = $derived.by((): MenuItem[] => [
    ...(isDraft ? [{ label: t.confirm, onselect: () => void sheet.confirmDrafts([id]) }] : []),
    ...(sheet.original.canSwap(id) && sheet.original.hasTwoNames(id)
      ? [{ label: t.notes.swap, onselect: () => void sheet.original.swap([id]) }]
      : []),
    ...ENTRY_KINDS.filter((kind) => kind !== entry.kind).map((kind) => ({
      label: t.kinds[kind],
      onselect: () => void changeKind(kind),
    })),
    ...sheet.twins(entry).map((twin) => ({
      label: `${t.pair.sameAs} ${nameOf(twin)}`,
      onselect: () => void sheet.join(id, twin.id, `${id}-role`),
    })),
    { label: t.remove, onselect: () => void sheet.remove(id) },
  ]);

  const nameOf = ({ role: names, organization }: Entry): string =>
    [sheet.wording(names).text, organization].filter((name) => name !== "").join(", ");

  /** The entry goes to another part of the page, and the person with it. */
  async function changeKind(kind: Entry["kind"]): Promise<void> {
    if (await sheet.original.setKind(id, kind)) await sheet.focus(`${id}-role`);
  }

  const write = (
    change: "write_organization" | "write_place",
    text: string,
    step: string,
  ): Promise<boolean> => sheet.ask(() => [{ change, id, text }], step);
</script>

<article class="group/entry py-2" aria-label={role.text || entry.organization || names.role}>
  <Row
    {sheet}
    notes={sheet.notes([id])}
    drafts={isDraft && pair.only === undefined ? { ids: [id], origin: entry.origin } : undefined}
    questions={sheet.original.differences([id])}
    unsure={sheet.unsure.includes(id) ? id : undefined}
  >
    <div data-of={id} class="group/head -ml-7 flex h-full items-start">
      <span
        class="flex w-7 shrink-0 justify-center opacity-0 group-focus-within/head:opacity-100 group-hover/head:opacity-100 has-aria-expanded:opacity-100 pointer-coarse:opacity-100"
      >
        <Menu label={t.options} icon="more" {items} />
      </span>
      <div
        class={[
          "min-w-0 flex-1 self-stretch border-l-2 pl-2",
          isDraft ? "border-pencil" : "border-transparent",
        ]}
      >
        <div class="flex flex-wrap items-baseline justify-between gap-x-4">
          <div class={["min-w-0 font-semibold", pair.isOpen && "basis-full pr-6"]}>
            <Wordings
              {sheet}
              {id}
              name="{id}-role"
              label={names.role}
              texts={entry.role}
              write={(language: Language, text: string, step: string) =>
                sheet.writeRole(id, language, text, step)}
              onenter={() => sheet.go(1)}
            />
          </div>
          <Dates {sheet} {entry} />
        </div>
        <div class="flex flex-wrap gap-x-3 text-text-2">
          <Ink
            name="{id}-organization"
            label={names.organization}
            placeholder={names.organization}
            text={entry.organization}
            turn={sheet.turn}
            write={(text: string, step: string) => write("write_organization", text, step)}
            onenter={() => sheet.go(1)}
          />
          <Ink
            name="{id}-place"
            label={t.entry.place}
            placeholder={t.entry.place}
            text={entry.place}
            turn={sheet.turn}
            write={(text: string, step: string) => write("write_place", text, step)}
            onenter={() => {
              if (isEmpty && pair.only === undefined) void sheet.add(place);
              else sheet.go(1);
            }}
          />
        </div>
      </div>
    </div>
  </Row>
  <FactList {sheet} {place} writes={place} placeholder={names.line} confirmedAbove={isDraft} />
  {#if pair.only === undefined}
    <Row {sheet}>
      <button
        type="button"
        class={[
          "min-h-6 rounded-control px-1 ml-1.5 text-note text-text-2 hover:bg-hover",
          !isEmpty &&
            "opacity-0 group-focus-within/entry:opacity-100 group-hover/entry:opacity-100 pointer-coarse:opacity-100",
        ]}
        onclick={() => void sheet.add(place)}
      >
        {t.add.line}
      </button>
    </Row>
  {/if}
</article>
