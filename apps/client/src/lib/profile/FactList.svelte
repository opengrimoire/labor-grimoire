<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Fact } from "$lib/backend";
  import LineOf from "./Line.svelte";
  import Row from "./Row.svelte";
  import type { Drafts, Line, Place, Sheet, WrittenPlace } from "./sheet.svelte";

  interface Props {
    sheet: Sheet;
    place: Place;
    writes?: WrittenPlace;
    placeholder?: string;
    /** Short lines stand beside each other, and their notes stand together. */
    columns?: boolean;
    /** The job or study above has its own mark and its own button to confirm all of it. */
    confirmedAbove?: boolean;
    /** What stands after the text of a line. */
    more?: Snippet<[Fact]>;
  }

  const {
    sheet,
    place,
    writes,
    placeholder,
    columns = false,
    confirmedAbove = false,
    more: after,
  }: Props = $props();

  const lines = $derived(sheet.facts(place).filter(({ id }) => sheet.pair.shows(id)));
  const drafts = $derived(
    confirmedAbove ? [] : lines.flatMap(({ thing }) => (thing?.state === "draft" ? [thing] : [])),
  );

  /** The drafts of each file have one note, beside the first of them. */
  function draftsFrom(id: string): Drafts | undefined {
    const file = (fact: Fact): string => (fact.origin.from === "file" ? fact.origin.name : "");
    const first = drafts.find((fact) => fact.id === id);
    if (!first) return undefined;
    const mates = drafts.filter((fact) => file(fact) === file(first));
    return mates[0] === first ? { ids: mates.map((fact) => fact.id), origin: first.origin } : undefined;
  }
</script>

{#snippet item({ id, thing }: Line<Fact>)}
  <LineOf
    {sheet}
    {place}
    line={{ id, thing }}
    {...writes && { writes }}
    {...placeholder !== undefined && { placeholder }}
  >
    {#snippet more()}
      {#if thing}{@render after?.(thing)}{/if}
    {/snippet}
  </LineOf>
{/snippet}

{#if columns && !sheet.pair.isOpen}
  <Row
    {sheet}
    ids={lines.map(({ id }) => id)}
    notes={sheet.notes(lines.map(({ id }) => id))}
    questions={sheet.original.differences(lines.map(({ id }) => id))}
    drafts={drafts[0] && { ids: drafts.map(({ id }) => id), origin: drafts[0].origin }}
  >
    <ul
      data-list="person:{place.kind}"
      data-takes={place.kind}
      class="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-x-8"
    >
      {#each lines as line (line.id)}
        <li data-item={line.id}><div data-cell>{@render item(line)}</div></li>
      {/each}
    </ul>
  </Row>
{:else}
  <ul
    data-list={place.entry === null ? `person:${place.kind}` : `entry:${place.entry}`}
    data-takes={place.entry === null ? place.kind : "entry"}
  >
    {#each lines as line (line.id)}
      <li data-item={line.id}>
        <Row
          {sheet}
          ids={[line.id]}
          notes={sheet.notes([line.id])}
          drafts={draftsFrom(line.id)}
          questions={sheet.original.differences([line.id])}
        >
          {@render item(line)}
        </Row>
      </li>
    {/each}
  </ul>
{/if}
