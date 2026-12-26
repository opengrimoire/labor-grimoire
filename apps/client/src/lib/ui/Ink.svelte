<script lang="ts">
  import { partsOf } from "./parts";

  interface Props {
    /** Name of the field for a screen reader. */
    label: string;
    /** The stored text. The field shows it, except while the person writes. */
    text: string;
    /**
     * Stores the text, and gives whether it is stored. It runs with each letter.
     *
     * @param step - The same for the letters that one undo takes back together.
     */
    write: (text: string, step: string) => Promise<boolean>;
    /** The field waits with an empty text until the person leaves it, because an empty text removes the thing. */
    removes?: boolean;
    /** Language of the text, for the spelling and for a screen reader. */
    lang?: string;
    /** What to write here, while the field is empty. */
    placeholder?: string;
    /** A new number shows the stored text again, also while the person writes. */
    turn?: number;
    /** Name of the thing in the page, to give it the focus. */
    name?: string;
    /** The words that a note points to. */
    marked?: boolean;
    /** Parts of the stored text with a line under them, in units of UTF-16. */
    spots?: readonly { readonly start: number; readonly end: number }[];
    /** The most letters. */
    longest?: number;
    /** The text can have several lines. Enter then begins a line, and `onenter` does not run. */
    multiline?: boolean;
    onenter?: () => void;
    /** The person pressed Backspace in an empty field. */
    onerase?: () => void;
    /** The person left the field, and its text was empty or not. */
    onleave?: (text: string) => void;
  }

  /** Letters that the core accepts in most texts. It matches `LONGEST_TEXT` in `crates/lg-core/src/change.rs`. */
  const LONGEST = 4000;

  const {
    label,
    text,
    write,
    removes = false,
    lang,
    placeholder = "",
    turn = 0,
    name,
    marked = false,
    spots = [],
    longest = LONGEST,
    multiline = false,
    onenter,
    onerase,
    onleave,
  }: Props = $props();

  /** A pause that begins a new step of undo, in milliseconds. */
  const PAUSE = 1500;

  const id = $props.id();
  let draft = $state.raw<{ readonly text: string; readonly turn: number }>();
  const shown = $derived(draft?.turn === turn ? draft.text : text);

  let step = 0;
  let last = -Infinity;
  /** The current step has something that undo can take back. */
  let hasSent = false;
  let stored: Promise<boolean> = Promise.resolve(true);

  function begin(): void {
    step += 1;
    hasSent = false;
  }

  function send(next: string): void {
    hasSent = true;
    stored = write(next, `${id}-${String(step)}`);
  }

  function oninput(event: Event & { currentTarget: HTMLTextAreaElement }): void {
    const field = event.currentTarget;
    if (!multiline && /[\r\n]/u.test(field.value)) {
      // A pasted text can have several lines. A line of the page has one.
      const caret = field.selectionStart;
      field.value = field.value.replaceAll(/[\r\n]/gu, " ");
      field.setSelectionRange(caret, caret);
    }
    if (event.timeStamp - last > PAUSE) begin();
    last = event.timeStamp;
    const next = field.value;
    draft = { text: next, turn };
    if (!removes || next.trim() !== "") send(next);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.isComposing) return;
    if (event.key === "Enter" && !multiline) {
      event.preventDefault();
      if (!event.repeat) onenter?.();
    } else if (event.key === "Backspace" && shown === "" && onerase && !event.repeat) {
      event.preventDefault();
      onerase();
    } else if (event.key.toLowerCase() === "z" && (event.ctrlKey || event.metaKey) && !event.shiftKey) {
      // The core does not know yet that the text is empty, so there is no step to take back.
      if (!removes || draft === undefined || shown.trim() !== "" || hasSent) return;
      event.preventDefault();
      draft = undefined;
    }
  }

  async function leave(): Promise<void> {
    const written = draft;
    onleave?.(shown);
    if (!written) return;
    if (removes && written.turn === turn && written.text.trim() === "" && text !== "") send("");
    // A text that is not stored stays in the field, so that the person does not lose it.
    if ((await stored) && draft === written) draft = undefined;
  }
</script>

<!-- The invisible copy gives the field the size of its text, without measuring it. -->
<span class={["inline-grid max-w-full min-w-0 align-top", multiline && "min-h-32 w-full"]}>
  <span
    class="invisible col-start-1 row-start-1 min-w-0 wrap-anywhere whitespace-pre-wrap"
    aria-hidden="true"
  >
    {#each shown === text ? partsOf(shown, spots) : [{ text: shown, isMarked: false }] as part, at (at)}<span
        class={part.isMarked
          ? "visible text-transparent underline decoration-pencil decoration-2 underline-offset-3"
          : undefined}
      >
        {part.text}
      </span>{/each}{shown === "" ? placeholder : ""}&#8203;
  </span>
  <textarea
    class={[
      "col-start-1 row-start-1 h-full w-0 min-w-full resize-none overflow-hidden wrap-anywhere whitespace-pre-wrap",
      "rounded-control bg-transparent placeholder:text-text-3",
      marked && "bg-pencil-soft underline decoration-pencil decoration-2 underline-offset-3",
    ]}
    rows="1"
    cols="1"
    maxlength={longest}
    {lang}
    aria-label={label}
    data-ink={name ?? ""}
    {placeholder}
    value={shown}
    {oninput}
    {onkeydown}
    onfocus={begin}
    onblur={() => void leave()}></textarea>
</span>
