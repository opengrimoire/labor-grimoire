<script lang="ts">
  interface Props {
    label: string;
    checked: boolean;
    disabled?: boolean;
    onselect: (checked: boolean) => void;
  }

  const { label, checked, disabled = false, onselect }: Props = $props();
</script>

<!-- A setting that is on or off. The words stand beside it. -->
<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  class={[
    "inline-flex h-6 w-10 shrink-0 items-center rounded-full border p-0.5 transition-colors disabled:opacity-50",
    checked ? "border-primary bg-primary" : "border-rule bg-text/10",
  ]}
  onclick={() => {
    onselect(!checked);
  }}
>
  <span class={["size-4.5 rounded-full bg-surface transition-transform", checked && "translate-x-4"]}></span>
</button>
