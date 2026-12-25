<script lang="ts">
  import type { Difference, Matter } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Note from "$lib/ui/Note.svelte";
  import { countryName } from "./countries";
  import { showDate, showPeriod } from "./dates";
  import type { Open } from "./original.svelte";
  import type { Sheet } from "./sheet.svelte";

  type Asked = Exclude<Matter, { readonly kind: "unplaced" }>;

  const { sheet, question }: { sheet: Sheet; question: Open<Asked> } = $props();
  const t = $derived(words.t.profile);
  const { original } = $derived(sheet);

  /** What a file says about a certificate, or about one or both dates. */
  function detailsOf(difference: Extract<Difference, { readonly field: "dates" | "certificate" }>): string {
    if (difference.field === "certificate") {
      const date = difference.date === null ? "" : showDate(difference.date, words.locale);
      return [difference.organization, date].filter((text) => text !== "").join(", ");
    }
    const { start, end } = difference;
    const { dates } = t;
    if (start !== null && end !== null) return showPeriod(start, end, words.locale, dates.present);
    if (start !== null) return `${dates.start}: ${showDate(start, words.locale)}`;
    return `${dates.end}: ${end === null || end === "current" ? dates.present : showDate(end, words.locale)}`;
  }

  function said(difference: Difference): string {
    switch (difference.field) {
      case "words":
        return `${t.file.saysIn[difference.language]} ${difference.text}`;
      case "level":
        return `${t.file.says} ${difference.level === "native" ? t.levels.native : difference.level}`;
      case "dates":
      case "certificate":
        return `${t.file.says} ${detailsOf(difference)}`;
      default:
        return `${t.file.says} ${difference.text}`;
    }
  }

  function textOf(matter: Asked): string {
    if (matter.kind === "differs") return said(matter.difference);
    const { detail, text } = matter;
    const label = detail === "name" ? t.file.name : detail === "link" ? t.file.link : t[detail];
    return `${label}: ${detail === "country" ? countryName(text, words.locale) : text}`;
  }

  async function answer(isUsed: boolean): Promise<void> {
    await (isUsed ? original.use(question) : original.leave([question]));
    await sheet.keepFocus();
  }
</script>

<!-- Something that a file says and the profile does not. -->
<div data-question={question.key}>
  <Note
    selected={original.isAt(question.key)}
    onselect={() => {
      original.ask(question);
    }}
    actions={[
      { label: t.file.use, onselect: () => void answer(true) },
      { label: t.file.leave, onselect: () => void answer(false) },
    ]}
  >
    <span class="wrap-anywhere">{textOf(question.matter)}</span>
  </Note>
</div>
