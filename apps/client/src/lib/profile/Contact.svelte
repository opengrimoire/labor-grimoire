<script lang="ts">
  import { tick } from "svelte";
  import type { Detail, Link, Profile } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Ink from "$lib/ui/Ink.svelte";
  import Select from "$lib/ui/Select.svelte";
  import { countries } from "./countries";
  import Row from "./Row.svelte";
  import type { Sheet } from "./sheet.svelte";

  const { sheet, person }: { sheet: Sheet; person: Profile["person"] } = $props();
  const t = $derived(words.t.profile);

  /** A new link that has no address yet. */
  let newLabel = $state<string>();
  /** The person left the new link without its address. */
  let isUnfinished = $state(false);
  /** The address that cannot be the one of a page. */
  let badLink = $state<number>();

  const links = $derived<readonly Link[]>(
    newLabel === undefined ? person.links : [...person.links, { label: newLabel, url: "" }],
  );
  const options = $derived([{ value: "", label: t.country }, ...countries(words.locale)]);

  const write = (detail: Detail, text: string, step?: string): Promise<boolean> =>
    sheet.ask(() => [{ change: "write_detail", detail, text }], step);

  /** Changes one link. A link without an address is not kept. */
  function writeLink(at: number, part: Partial<Link>, step: string): Promise<boolean> {
    if (at >= person.links.length && part.url === undefined) {
      newLabel = part.label;
      return Promise.resolve(true);
    }
    return sheet.ask((profile) => {
      const before = profile.person.links;
      const link = { label: newLabel ?? "", url: "", ...before[at], ...part };
      return [{ change: "links", links: before.toSpliced(at, 1, ...(link.url.trim() === "" ? [] : [link])) }];
    }, step);
  }

  /** The core refuses an address with another scheme. The text stays in the field until it is one. */
  async function writeUrl(at: number, url: string, step: string): Promise<boolean> {
    if (url.includes(":") && !/^https?:\/\//u.test(url.trim())) {
      badLink = at;
      return false;
    }
    badLink = undefined;
    const isDone = await writeLink(at, { url }, step);
    if (isDone && at < person.links.length) newLabel = undefined;
    return isDone;
  }

  async function addLink(): Promise<void> {
    newLabel = "";
    isUnfinished = false;
    await tick();
    await sheet.focus(`contact-label-${String(person.links.length)}`);
  }
</script>

{#snippet detail(of: "name" | "email" | "phone" | "place")}
  <Ink
    name="contact-{of}"
    label={t[of]}
    placeholder={t[of]}
    text={person[of]}
    turn={sheet.turn}
    write={(text: string, step: string) => write(of, text, step)}
    onenter={() => sheet.go(1)}
  />
{/snippet}

<section aria-label={t.contact}>
  <Row {sheet} questions={sheet.original.details}>
    <div class="grid gap-1 pl-2.5">
      <div class="text-name font-semibold">{@render detail("name")}</div>
      <div class="flex flex-wrap items-baseline gap-x-4 gap-y-1">
        {@render detail("email")}
        {@render detail("phone")}
        {@render detail("place")}
        <div class={["-ml-1", person.country === "" && "text-text-3"]}>
          <Select
            label={t.country}
            labelHidden
            quiet
            {options}
            value={person.country}
            onselect={(country: string) => void write("country", country)}
          />
        </div>
      </div>
      {#each links as link, at (at)}
        <div
          class="flex flex-wrap items-baseline gap-x-3"
          onfocusout={({ currentTarget, relatedTarget }) => {
            const isInside = relatedTarget instanceof Node && currentTarget.contains(relatedTarget);
            if (at === person.links.length) isUnfinished = !isInside && newLabel?.trim() !== "";
          }}
        >
          <Ink
            name="contact-label-{at}"
            label={t.link.label}
            placeholder={t.link.label}
            text={link.label}
            turn={sheet.turn}
            write={(label: string, step: string) => writeLink(at, { label }, step)}
            onenter={() => sheet.go(1)}
          />
          <span class="text-text-2">
            <Ink
              name="contact-url-{at}"
              label={t.link.url}
              placeholder={t.link.url}
              text={link.url}
              turn={sheet.turn}
              removes
              write={(url: string, step: string) => writeUrl(at, url, step)}
              onenter={() => sheet.go(1)}
            />
          </span>
          <span class="text-note" role="alert">
            {#if badLink === at}
              {t.badLink}
            {:else if isUnfinished && at === person.links.length}
              {t.linkWaits}
            {/if}
          </span>
        </div>
      {/each}
      {#if newLabel === undefined}
        <button
          type="button"
          class="-ml-1 min-h-6 justify-self-start rounded-control px-1 text-note text-text-3 hover:bg-hover"
          onclick={() => void addLink()}
        >
          {t.link.add}
        </button>
      {/if}
    </div>
  </Row>
</section>
