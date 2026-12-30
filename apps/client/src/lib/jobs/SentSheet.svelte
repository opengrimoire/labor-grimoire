<script lang="ts">
  import type { Language, SentView } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    view: SentView;
    paper: "cv" | "letter" | "form";
    /** Language of the documents. */
    language: Language;
  }

  const { view, paper, language }: Props = $props();
  const t = $derived(words.t.jobs);
  const names = $derived(view.files.filter((file) => file.document === paper).map((file) => file.name));
  const text = $derived(paper === "cv" ? view.cv : view.letter);
  const nothing = $derived.by(() => {
    if (paper === "form") return t.sent.noAnswers;
    if (paper === "letter") return t.sent.noLetter;
    return names.length === 0 ? t.sent.noCv : t.sent.unreadCv;
  });
</script>

<!-- The arrows scroll it, so the keyboard has to reach it. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  role="region"
  aria-label={t.sides[paper]}
  tabindex="0"
  class="h-full min-h-0 overflow-auto p-5 -outline-offset-2"
>
  <div class="mx-auto grid max-w-[50rem] gap-4 rounded-page border border-rule bg-card px-8 py-6">
    {#if names.length > 0}
      <ul class="text-text-2">
        {#each names as name (name)}
          <li class="wrap-anywhere">{name}</li>
        {/each}
      </ul>
      {#if view.has_old_files}<p class="max-w-prose text-text-2">{t.sent.oldFiles}</p>{/if}
    {/if}
    {#if paper === "form" && view.answers.length > 0}
      <dl class="grid gap-3">
        <!-- A form can ask two things with the same words. -->
        {#each view.answers as { section, question, answer }, at (at)}
          <div class="grid gap-0.5">
            {#if section !== "" && section !== view.answers[at - 1]?.section}
              <dt class="pt-2 font-semibold wrap-anywhere">{section}</dt>
            {/if}
            <dt class="wrap-anywhere text-text-2">{question}</dt>
            <dd class="wrap-anywhere whitespace-pre-wrap">{answer}</dd>
          </div>
        {/each}
      </dl>
    {:else if paper !== "form" && text !== null}
      <p lang={language} class="max-w-prose wrap-anywhere whitespace-pre-wrap">{text}</p>
    {:else}
      <p class="max-w-prose text-text-2">{nothing}</p>
    {/if}
  </div>
</div>
