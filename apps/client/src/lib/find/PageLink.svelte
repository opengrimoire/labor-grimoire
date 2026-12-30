<script lang="ts">
  import { opener } from "./saving.svelte";

  interface Props {
    /** A public page. It opens in the browser of the person. */
    address: string;
    text: string;
    tabindex?: number;
  }

  const { address, text, tabindex }: Props = $props();
</script>

<button
  type="button"
  role="link"
  {tabindex}
  class="-mx-1 rounded-control px-1 text-left wrap-anywhere transition-colors underline decoration-rule-strong underline-offset-2 hover:bg-hover"
  onclick={() => void opener.open(address)}
>
  {text}
</button>
