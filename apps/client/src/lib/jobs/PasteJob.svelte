<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";
  import { endText, linksOf, shownLink } from "./link";
  import LinkList from "./LinkList.svelte";
  import { MOST_LINKS, reading } from "./reading.svelte";
  import { jobs, type Added } from "./store.svelte";

  type Problem = Exclude<Added, "new" | "known"> | "too_many";

  const t = $derived(words.t.jobs);
  let text = $state("");
  let problem = $state<Problem>();
  let field = $state<HTMLElement>();
  /** What a screen reader says after a job came in. The others see the new row. */
  let said = $state("");
  const heard = $derived.by(() => {
    if (!reading.heard) return said;
    const { name, end } = reading.heard;
    return end ? `${shownLink(name)}: ${endText(t.links, end)}` : `${name}: ${t.saved}`;
  });

  /** The texts that the core reads now. A second press or paste of the same one is no new wish. */
  const adding: string[] = [];

  /** Reads links in a list of their own, so the field is free for the next one. */
  function addLinks(links: readonly string[]): void {
    if (links.length > MOST_LINKS) {
      problem = "too_many";
      return;
    }
    text = "";
    void reading.add(links);
  }

  /** Saves a text as a job. It stays in the field when that is not possible. */
  async function add(pasted: string): Promise<void> {
    if (adding.includes(pasted)) return;
    text = pasted;
    said = "";
    reading.heard = undefined;
    problem = undefined;
    const links = linksOf(pasted);
    if (links.length > 0) {
      addLinks(links);
      return;
    }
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

<div class="grid gap-3">
  <div class="flex max-w-3xl items-end gap-2">
    <div bind:this={field} class="min-w-0 flex-1">
      <TextArea
        label={t.paste}
        labelHidden
        placeholder={t.paste}
        rows={2}
        scrolls
        data-new-job
        bind:value={text}
        oninput={() => {
          problem = undefined;
        }}
        {onpaste}
        error={problem === "too_many" ? t.links.tooMany(MOST_LINKS) : problem && t.problems[problem]}
      />
    </div>
    <Button disabled={text.trim() === ""} onclick={() => void add(text)}>{t.add}</Button>
  </div>
  <LinkList onleave={() => field?.querySelector("textarea")?.focus()} />
  <p class="sr-only" role="status">{heard}</p>
</div>
