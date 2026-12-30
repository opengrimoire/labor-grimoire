<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLButtonAttributes, "type" | "class"> {
    children: Snippet;
    /** `main` is the one action of a page. `quiet` has no border. `danger` takes something away for good. */
    kind?: "main" | "plain" | "quiet" | "danger";
    /** The action runs. The button keeps its label, its width and the focus. */
    pending?: boolean;
    /** `submit` sends the form around the button. */
    type?: "button" | "submit";
    /** Gives the element to a parent, for example to place a menu beside it. */
    attach?: Attachment<HTMLButtonElement>;
  }

  const {
    children,
    kind = "plain",
    pending = false,
    type = "button",
    attach,
    onclick,
    ...rest
  }: Props = $props();

  const KINDS = {
    main: "border-primary bg-primary text-on-primary enabled:hover:opacity-90",
    plain: "border-rule enabled:hover:bg-hover aria-expanded:bg-hover",
    quiet:
      "border-transparent text-text-2 enabled:hover:bg-hover enabled:hover:text-text aria-expanded:text-text",
    danger: "border-danger bg-danger text-on-danger enabled:hover:opacity-90",
  };
</script>

<button
  {...rest}
  {@attach attach}
  {type}
  aria-disabled={pending || undefined}
  aria-busy={pending || undefined}
  class={[
    "inline-flex min-h-control items-center justify-center gap-1.5 rounded-control border px-2.5 py-0.5 text-center text-control font-medium transition-colors",
    "disabled:border-rule disabled:bg-transparent disabled:text-text-2 disabled:opacity-60",
    "aria-busy:cursor-progress aria-busy:opacity-60",
    KINDS[kind],
  ]}
  onclick={(event) => {
    if (!pending) onclick?.(event);
  }}
>
  {@render children()}
</button>
