<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";
  import { isOnlyLink } from "./link";
  import { jobs, type Added } from "./store.svelte";

  type Problem = Exclude<Added, "new" | "known"> | "link";

  const t = $derived(words.t.jobs);
  let text = $state("");
  let problem = $state<Problem>();
  /** What a screen reader says after a job came in. The others see the new row. */
  let said = $state("");

  /** The texts that the core reads now. A second press or paste of the same one is no new wish. */
  const adding: string[] = [];

  /** Saves a text as a job. It stays in the field when that is not possible. */
  async function add(pasted: string): Promise<void> {
    if (adding.includes(pasted)) return;
    text = pasted;
    said = "";
    problem = isOnlyLink(pasted) ? "link" : undefined;
    if (problem) return;
    adding.push(pasted);
    const added = await jobs.add(pasted);
    adding.splice(adding.indexOf(pasted), 1);
    if (added === "new" || added === "known") {
      // The person may already write the next one.
      if (text === pasted) text = "";
      if (added === "new") said = t.saved;
    } else {
      problem = added;
    }
  }

  /** The text in the clipboard, when it can be a job. */
  function pastedText(event: ClipboardEvent): string {
    return event.clipboardData?.getData("text/plain") ?? "";
  }

  /** A text that is pasted in the empty field is a whole job, so nothing else has to be pressed. */
  function onpaste(event: ClipboardEvent): void {
    const pasted = pastedText(event);
    if (text.trim() !== "" || pasted.trim() === "") return;
    event.preventDefault();
    void add(pasted);
  }

  /** The same key works anywhere on the page, except where the person writes. */
  function onpasteOutside(event: ClipboardEvent): void {
    if (event.defaultPrevented || !(event.target instanceof Element)) return;
    if (event.target.closest("input, textarea, [role=dialog], [role=menu], dialog")) return;
    const pasted = pastedText(event);
    if (pasted.trim() === "") return;
    event.preventDefault();
    void add(pasted);
  }
</script>

<svelte:window onpaste={onpasteOutside} />

<div class="grid justify-items-start gap-2">
  <div class="w-full max-w-prose">
    <TextArea
      label={t.paste}
      labelHidden
      placeholder={t.paste}
      rows={3}
      scrolls
      bind:value={text}
      oninput={() => {
        problem = undefined;
      }}
      {onpaste}
      error={problem && t.problems[problem]}
    />
  </div>
  <Button disabled={text.trim() === ""} onclick={() => void add(text)}>{t.add}</Button>
  <p class="sr-only" role="status">{said}</p>
</div>
