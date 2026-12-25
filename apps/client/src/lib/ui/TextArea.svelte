<script lang="ts">
  import type { HTMLTextareaAttributes } from "svelte/elements";
  import FieldFrame from "./FieldFrame.svelte";
  import { grow } from "./grow.svelte";

  interface Props extends Omit<HTMLTextareaAttributes, "class" | "id" | "value"> {
    label: string;
    value: string;
    /** The label is only for screen readers, because the place of the field already says it. */
    labelHidden?: boolean;
    /** Help under the field. */
    note?: string | undefined;
    /** It keeps the height of its rows, and a longer text scrolls inside it. */
    scrolls?: boolean;
    /** What is wrong with the text. It takes the place of the note. */
    error?: string | undefined;
  }

  let {
    label,
    value = $bindable(),
    labelHidden = false,
    scrolls = false,
    note,
    error,
    rows = 2,
    ...rest
  }: Props = $props();

  const id = $props.id();
</script>

<FieldFrame {id} {label} {labelHidden} {note} {error}>
  <textarea
    {...rest}
    {@attach scrolls ? undefined : grow(() => value)}
    {id}
    {rows}
    bind:value
    class={[
      "block w-full resize-none rounded-control border border-rule-strong bg-raised px-2 py-1 placeholder:text-text-3 disabled:border-rule disabled:text-text-3",
      scrolls ? "overflow-auto" : "overflow-hidden",
    ]}
    aria-invalid={error === undefined ? undefined : true}
    aria-describedby={(error ?? note) === undefined ? undefined : `${id}-help`}></textarea>
</FieldFrame>
