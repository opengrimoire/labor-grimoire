<script module lang="ts">
  import type { SvelteSet } from "svelte/reactivity";

  /** One column of a table. */
  export interface Column<R> {
    readonly id: string;
    readonly label: string;
    /** How the rows go in the order of this column. Without it, the column has no order. */
    readonly compare?: (a: R, b: R) => number;
    /** The table needs this much space before it shows the column. Without it, the column is always there. */
    readonly shownFrom?: "small" | "narrow" | "medium" | "wide";
    /** The column takes the space that the others leave. */
    readonly wide?: boolean;
    /** The label is only for a screen reader, because the cells say what they are. */
    readonly labelHidden?: boolean;
  }

  /** The rows that the person selected, and what the checkboxes say. */
  export interface Selection<R> {
    /** Names of the selected rows. */
    readonly rows: SvelteSet<string>;
    readonly labelOf: (row: R) => string;
    /** The label of the checkbox for all rows. */
    readonly all: string;
  }

  /** The column that gives the rows their order. */
  export interface Order {
    readonly column: string;
    readonly descending: boolean;
  }
</script>

<script lang="ts" generics="R">
  import { tick, type Snippet } from "svelte";
  import Checkbox from "./Checkbox.svelte";
  import Icon from "./Icon.svelte";
  import { move } from "./options";

  interface Props {
    /** What the rows are, for a screen reader. */
    label: string;
    columns: readonly Column<R>[];
    rows: readonly R[];
    /** Name of a row that no other row has. */
    keyOf: (row: R) => string;
    /** Content of a cell: the row, the column, and whether the tab key reaches the row and the controls in it. */
    cell: Snippet<[R, string, boolean]>;
    onopen: (row: R) => void;
    /** A press of the middle button on a row. */
    onaside?: (row: R) => void;
    /** Without it, no row can be selected. */
    selection?: Selection<R>;
    order?: Order | undefined;
  }

  let {
    label,
    columns,
    rows,
    keyOf,
    cell,
    onopen,
    onaside,
    selection,
    order = $bindable(),
  }: Props = $props();

  const SHOWN = {
    small: "hidden @xs:table-cell",
    narrow: "hidden @md:table-cell",
    medium: "hidden @3xl:table-cell",
    wide: "hidden @5xl:table-cell",
  };

  /** The names of the columns stay in sight, with a line under them that moves with them. */
  const HEAD = "sticky top-0 z-1 h-row bg-surface shadow-[inset_0_-1px_0_var(--color-rule)]";

  /** Rows that the table draws at first, which fill a tall window, and each time that its end comes near. */
  const DRAWN = 60;

  let body = $state<HTMLElement>();
  let current = $state<string>();
  let most = $state(DRAWN);

  const sorted = $derived.by(() => {
    const chosen = order;
    const compare = columns.find(({ id }) => id === chosen?.column)?.compare;
    if (!chosen || !compare) return rows;
    const ordered = rows.toSorted(compare);
    return chosen.descending ? ordered.reverse() : ordered;
  });
  const drawn = $derived(sorted.slice(0, most));
  /** The one row that the tab key reaches. */
  const reachable = $derived(
    drawn.some((row) => keyOf(row) === current) ? current : drawn[0] && keyOf(drawn[0]),
  );

  function orderBy(column: string): void {
    order = { column, descending: order?.column === column && !order.descending };
    restart();
  }

  /** Draws only the first rows again. It is for a page that shows other rows, such as the ones that a word finds. */
  export function restart(): void {
    most = DRAWN;
  }

  /** Draws more rows when the end of the table comes near. */
  function grows(end: HTMLElement): () => void {
    const observer = new IntersectionObserver((entries) => {
      if (entries.some(({ isIntersecting }) => isIntersecting)) most += DRAWN;
    });
    observer.observe(end);
    return () => {
      observer.disconnect();
    };
  }

  async function focusAt(index: number): Promise<void> {
    if (index >= most) {
      most = index + 1;
      await tick();
    }
    body?.querySelectorAll<HTMLElement>(":scope > tr")[index]?.focus();
  }

  /** Puts the keyboard on a row. It tells whether the table has the row. */
  export async function focusRow(key: string): Promise<boolean> {
    const index = sorted.findIndex((row) => keyOf(row) === key);
    if (index >= 0) await focusAt(index);
    return index >= 0;
  }

  const areAllSelected = $derived(
    rows.length > 0 && rows.every((row) => selection?.rows.has(keyOf(row)) ?? false),
  );

  /** Selects the rows that are on the page, or none of them. */
  function selectAll(areSelected: boolean): void {
    for (const row of rows) {
      if (areSelected) selection?.rows.add(keyOf(row));
      else selection?.rows.delete(keyOf(row));
    }
  }

  function select(key: string): void {
    if (selection?.rows.delete(key) === false) selection.rows.add(key);
  }

  function onkeydown(event: KeyboardEvent, row: R, index: number): void {
    // A key inside a cell belongs to what is in the cell.
    if (event.target !== event.currentTarget || event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.key === "Enter") {
      onopen(row);
    } else if (event.key === " " && selection) {
      select(keyOf(row));
    } else {
      const next = move(event.key, index, sorted.length, false);
      if (next === undefined) return;
      void focusAt(next);
    }
    event.preventDefault();
  }
</script>

<div class="@container relative">
  <table
    role="grid"
    aria-label={label}
    aria-multiselectable={selection ? true : undefined}
    aria-rowcount={sorted.length + 1}
    class="w-full"
  >
    <thead>
      <tr aria-rowindex={1} class="text-left text-control text-text-2">
        {#if selection}
          <th scope="col" class={[HEAD, "pr-1 pl-5 font-normal"]}>
            <Checkbox label={selection.all} labelHidden checked={areAllSelected} onselect={selectAll} />
          </th>
        {/if}
        {#each columns as column (column.id)}
          {const isChosen = $derived(order?.column === column.id)}
          <th
            scope="col"
            aria-sort={!column.compare
              ? undefined
              : !isChosen
                ? "none"
                : order?.descending
                  ? "descending"
                  : "ascending"}
            class={[
              HEAD,
              "px-2 font-medium first:pl-5 last:pr-5",
              column.shownFrom && SHOWN[column.shownFrom],
              column.wide && "w-full",
            ]}
          >
            {#if column.compare}
              <button
                type="button"
                class={["flex items-center gap-1 rounded-control whitespace-nowrap", isChosen && "text-text"]}
                onclick={() => {
                  orderBy(column.id);
                }}
              >
                {column.label}
                {#if isChosen}<Icon name={order?.descending ? "down" : "up"} />{/if}
              </button>
            {:else}
              <span class={[column.labelHidden && "sr-only"]}>{column.label}</span>
            {/if}
          </th>
        {/each}
      </tr>
    </thead>
    <tbody bind:this={body}>
      {#each drawn as row, index (keyOf(row))}
        {const key = $derived(keyOf(row))}
        {const isSelected = $derived(selection?.rows.has(key) ?? false)}
        <tr
          tabindex={key === reachable ? 0 : -1}
          aria-selected={selection ? isSelected : undefined}
          aria-rowindex={index + 2}
          class="scroll-mt-10 cursor-pointer border-b border-rule/50 -outline-offset-2 transition-colors hover:bg-text/4 aria-selected:bg-hover"
          data-row={key}
          onfocusin={() => (current = key)}
          onkeydown={(event) => {
            onkeydown(event, row, index);
          }}
          onauxclick={(event) => {
            if (event.button === 1) onaside?.(row);
          }}
          onmousedown={(event) => {
            // The middle button would begin to scroll.
            if (event.button === 1 && onaside) event.preventDefault();
          }}
          onclick={(event) => {
            // A press on a control of a cell is only for the control.
            if (event.target instanceof Element && event.target.closest("button, label, [popover]")) return;
            const isBeside =
              event.target instanceof Element && event.target.closest("[data-select]") !== null;
            if (event.ctrlKey || isBeside) select(key);
            else onopen(row);
          }}
        >
          {#if selection}
            <td class="h-row pr-1 pl-5" data-select>
              <Checkbox
                label={selection.labelOf(row)}
                labelHidden
                checked={isSelected}
                tabindex={key === reachable ? 0 : -1}
                onselect={() => {
                  select(key);
                }}
              />
            </td>
          {/if}
          {#each columns as column (column.id)}
            <td class={["h-row px-2 py-1 first:pl-5 last:pr-5", column.shownFrom && SHOWN[column.shownFrom]]}>
              {@render cell(row, column.id, key === reachable)}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
  {#if drawn.length < sorted.length}
    <!-- A new element after each growth, because an observer says nothing while the end stays in sight. -->
    {#key most}
      <div
        {@attach grows}
        aria-hidden="true"
        class="pointer-events-none absolute inset-x-0 bottom-0 h-[min(100%,60rem)]"
      ></div>
    {/key}
  {/if}
</div>
