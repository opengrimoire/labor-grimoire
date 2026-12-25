<script lang="ts">
  import type { Difference, Matter } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Note from "$lib/ui/Note.svelte";
  import { countryName } from "./countries";
  import { showPeriod } from "./dates";
  import type { Open } from "./original.svelte";
  import type { Sheet } from "./sheet.svelte";

  type Asked = Exclude<Matter, { readonly kind: "unplaced" }>;

  const { sheet, question }: { sheet: Sheet; question: Open<Asked> } = $props();
  const t = $derived(words.t.profile);
  const { original } = $derived(sheet);

  function said(difference: Difference): string {
    if (difference.field === "words") return `${t.file.saysIn[difference.language]} ${difference.text}`;
    if (difference.field === "level") {
      return `${t.file.says} ${difference.level === "native" ? t.levels.native : difference.level}`;
    }
    if (difference.field !== "dates") return `${t.file.says} ${difference.text}`;
    return `${t.file.says} ${showPeriod(difference.start, difference.end, words.locale, t.dates.present)}`;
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
