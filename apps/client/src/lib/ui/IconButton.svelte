<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon, { type IconName } from "./Icon.svelte";
  import { tooltip } from "./tooltip";

  interface Props extends Omit<HTMLButtonAttributes, "type" | "class" | "aria-label"> {
    /** Name of the action. It also appears beside the button. */
    label: string;
    icon: IconName;
    attach?: Attachment<HTMLButtonElement>;
  }

  const { label, icon, attach, ...rest }: Props = $props();
</script>

<button
  {...rest}
  {@attach attach}
  {@attach tooltip(label)}
  type="button"
  aria-label={label}
  class="inline-flex size-control shrink-0 items-center justify-center rounded-control text-text-2 enabled:hover:bg-hover enabled:hover:text-text disabled:text-text-3"
>
  <Icon name={icon} />
</button>
