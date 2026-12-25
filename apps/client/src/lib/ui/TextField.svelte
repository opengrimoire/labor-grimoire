<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import type { HTMLInputAttributes } from "svelte/elements";
  import FieldFrame from "./FieldFrame.svelte";

  interface Props extends Omit<HTMLInputAttributes, "class" | "id" | "value"> {
    label: string;
    value: string;
    /** The label is only for screen readers, because the place of the field already says it. */
    labelHidden?: boolean;
    /** Help under the field. */
    note?: string | undefined;
    /** What is wrong with the text. It takes the place of the note. */
    error?: string | undefined;
    attach?: Attachment<HTMLInputElement>;
  }

  let {
    label,
    value = $bindable(),
    labelHidden = false,
    note,
    error,
    attach,
    type = "text",
    ...rest
  }: Props = $props();

  const id = $props.id();
</script>

<FieldFrame {id} {label} {labelHidden} {note} {error}>
  <input
    {...rest}
    {@attach attach}
    {id}
    {type}
    bind:value
    class="h-control w-full rounded-control border border-rule-strong bg-raised px-2 placeholder:text-text-3 disabled:border-rule disabled:text-text-3"
    autocomplete="off"
    aria-invalid={error === undefined ? undefined : true}
    aria-describedby={(error ?? note) === undefined ? undefined : `${id}-help`}
  />
</FieldFrame>
