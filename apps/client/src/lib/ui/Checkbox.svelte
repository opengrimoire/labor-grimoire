<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";

  interface Props extends Omit<
    HTMLInputAttributes,
    "class" | "id" | "type" | "checked" | "value" | "onselect"
  > {
    label: string;
    /** The label is only for a screen reader. */
    labelHidden?: boolean;
    checked: boolean;
    onselect: (checked: boolean) => void;
  }

  const { label, labelHidden = false, checked, onselect, ...rest }: Props = $props();
</script>

<label class="flex min-h-6 w-fit cursor-pointer items-start gap-2 pointer-coarse:min-h-control">
  <span class="relative mt-0.5 grid size-4 shrink-0 place-items-center">
    <input
      {...rest}
      type="checkbox"
      {checked}
      class="peer absolute inset-0 m-0 cursor-pointer appearance-none rounded-small border border-text/30 bg-transparent transition-colors checked:border-primary checked:bg-primary"
      onchange={(event) => {
        onselect(event.currentTarget.checked);
      }}
    />
    <span class="pointer-events-none relative hidden scale-85 text-on-primary peer-checked:block">
      <Icon name="check" />
    </span>
  </span>
  <span class={labelHidden ? "sr-only" : "min-w-0 break-words"}>{label}</span>
</label>
