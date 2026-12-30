<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import type { HTMLInputAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import IconButton from "./IconButton.svelte";

  interface Props extends Omit<HTMLInputAttributes, "class" | "id" | "value" | "type" | "placeholder"> {
    /** What the field finds. It also stands in the field while it is empty. */
    label: string;
    /** Name of the button that empties the field. */
    clearLabel: string;
    value: string;
    attach?: Attachment<HTMLInputElement>;
  }

  let { label, clearLabel, value = $bindable(), attach, onkeydown, ...rest }: Props = $props();

  let field = $state<HTMLInputElement>();

  function clear(): void {
    value = "";
    field?.focus();
  }
</script>

<div
  class="flex h-control w-full items-center gap-2 rounded-control border border-rule bg-transparent pl-2 text-text-2"
>
  <Icon name="search" />
  <input
    {...rest}
    {@attach attach}
    bind:this={field}
    type="search"
    aria-label={label}
    placeholder={label}
    autocomplete="off"
    data-search
    bind:value
    class="min-w-0 flex-1 bg-transparent text-text placeholder:text-text-2"
    onkeydown={(event) => {
      onkeydown?.(event);
      if (event.key !== "Escape" || value === "") return;
      event.preventDefault();
      clear();
    }}
  />
  {#if value !== ""}<IconButton label={clearLabel} icon="close" small onclick={clear} />{/if}
</div>
