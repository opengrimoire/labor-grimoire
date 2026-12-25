<script lang="ts">
  import type { CvView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Offers from "./Offers.svelte";

  interface Props {
    view: CvView;
    /** Puts something on the CV. */
    onkeep: (id: string) => void;
  }

  const { view, onkeep }: Props = $props();
  const t = $derived(words.t.jobs.sheet);

  const names = $derived(new Map([...view.lines, ...view.others].map((thing) => [thing.id, thing.text])));
  const offers = $derived(
    view.others.map(({ id, text, entry, is_left_out: isLeftOut }) => ({
      id,
      text,
      lang: view.language,
      about: [entry === null ? "" : (names.get(entry) ?? ""), isLeftOut ? t.leftOut : ""]
        .filter(Boolean)
        .join(". "),
    })),
  );
</script>

<!-- What the profile has and this CV does not, so that nothing seems lost. -->
<Offers label={t.others} {offers} action={words.t.jobs.keep} ontake={onkeep} />
