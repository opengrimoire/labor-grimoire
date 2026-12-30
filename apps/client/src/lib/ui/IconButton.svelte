<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon, { type IconName } from "./Icon.svelte";
  import { tooltip } from "./tooltip";

  interface Props extends Omit<HTMLButtonAttributes, "type" | "class" | "aria-label"> {
    /** Name of the action. It also appears beside the button. */
    label: string;
    icon: IconName;
    filled?: boolean;
    /** As high as a line of text, for an action inside a row. */
    small?: boolean;
    /** The keys that do the same. They stand after the name beside the button. */
    keys?: string | undefined;
    /** The button is on the frame of the window. */
    framed?: boolean;
    attach?: Attachment<HTMLButtonElement> | undefined;
  }

  const {
    label,
    icon,
    filled = false,
    small = false,
    keys,
    framed = false,
    attach,
    ...rest
  }: Props = $props();
</script>

<button
  {...rest}
  {@attach attach}
  {@attach tooltip(keys === undefined ? label : `${label} (${keys})`, label)}
  type="button"
  aria-label={label}
  class={[
    "inline-flex shrink-0 items-center justify-center rounded-control transition-colors enabled:hover:text-text disabled:opacity-40 aria-expanded:text-text",
    framed
      ? "text-text/70 enabled:hover:bg-frame-hover aria-expanded:bg-frame-hover"
      : "text-text-2 enabled:hover:bg-hover aria-expanded:bg-hover aria-pressed:text-text",
    small ? "size-6 pointer-coarse:size-control" : "size-control",
  ]}
>
  <Icon name={icon} {filled} />
</button>
