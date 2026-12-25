<script module lang="ts">
  /** One column of a table. */
  export interface Column<R> {
    readonly id: string;
    readonly label: string;
    /** How the rows go in the order of this column. Without it, the column has no order. */
    readonly compare?: (a: R, b: R) => number;
    /** The column disappears first when the space is small. */
    readonly minor?: boolean;
    /** The column takes the space that the others leave. */
    readonly wide?: boolean;
    /** The label is only for a screen reader, because the cells say what they are. */
    readonly labelHidden?: boolean;
  }

  /** The column that gives the rows their order. */
  export interface Order {
    readonly column: string;
    readonly descending: boolean;
  }
</script>

<script lang="ts" generics="R">
  import type { Snippet } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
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
    /** Names of the selected rows. Without it, no row can be selected. */
    selected?: SvelteSet<string>;
    order?: Order | undefined;
  }

  let { label, columns, rows, keyOf, cell, onopen, selected, order = $bindable() }: Props = $props();

  let body = $state<HTMLElement>();
  let current = $state<string>();

  const sorted = $derived.by(() => {
    const chosen = order;
    const compare = columns.find(({ id }) => id === chosen?.column)?.compare;
    if (!chosen || !compare) return rows;
    const ordered = rows.toSorted(compare);
    return chosen.descending ? ordered.reverse() : ordered;
  });
  /** The one row that the tab key reaches. */
  const reachable = $derived(
    sorted.some((row) => keyOf(row) === current) ? current : sorted[0] && keyOf(sorted[0]),
  );

  function orderBy(column: string): void {
    order = { column, descending: order?.column === column && !order.descending };
  }

  function select(key: string): void {
    if (selected?.delete(key) === false) selected.add(key);
  }

  function onkeydown(event: KeyboardEvent, row: R, index: number): void {
    // A key inside a cell belongs to what is in the cell.
    if (event.target !== event.currentTarget || event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.key === "Enter") {
      onopen(row);
    } else if (event.key === " " && selected) {
      select(keyOf(row));
    } else {
      const next = move(event.key, index, sorted.length, false);
      if (next === undefined) return;
      body?.querySelectorAll<HTMLElement>(":scope > tr")[next]?.focus();
    }
    event.preventDefault();
  }
</script>

<div class="@container">
  <table role="grid" aria-label={label} aria-multiselectable={selected ? true : undefined} class="w-full">
    <thead>
      <tr class="border-b border-rule-strong text-left text-text-2">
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
              "h-row px-2 font-normal",
              column.minor && "hidden @3xl:table-cell",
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
      {#each sorted as row, index (keyOf(row))}
        {const key = $derived(keyOf(row))}
        {const isSelected = $derived(selected?.has(key) ?? false)}
        <tr
          tabindex={key === reachable ? 0 : -1}
          aria-selected={selected ? isSelected : undefined}
          class="cursor-pointer border-b border-rule -outline-offset-2 hover:bg-hover"
          data-row={key}
          onfocusin={() => (current = key)}
          onkeydown={(event) => {
            onkeydown(event, row, index);
          }}
          onclick={(event) => {
            // A press on a control of a cell is only for the control.
            if (event.target instanceof Element && event.target.closest("button, [popover]")) return;
            if (event.ctrlKey) select(key);
            else onopen(row);
          }}
        >
          {#each columns as column, position (column.id)}
            <td
              class={[
                "h-row px-2 py-1",
                column.minor && "hidden @3xl:table-cell",
                position === 0 && "border-l-2",
                position === 0 && (isSelected ? "border-l-text" : "border-l-transparent"),
              ]}
            >
              {@render cell(row, column.id, key === reachable)}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
