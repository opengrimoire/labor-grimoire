<script lang="ts">
  import { untrack } from "svelte";
  import type { Answer, SavedAnswer } from "$lib/backend";
  import { jobs } from "$lib/jobs/store.svelte";
  import { countryName } from "$lib/profile/countries";
  import { profile } from "$lib/profile/store.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Notice from "$lib/ui/Notice.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import AnswerLine from "./AnswerLine.svelte";
  import { library } from "./library.svelte";

  const t = $derived(words.t.answers);

  /** The questions are in the language of the interface, and for the country where the person lives. */
  const readFor = $derived([words.language, profile.view?.dossier.profile.person.country ?? ""].join(" "));

  // The extension of the browser can save an answer too.
  $effect(() => {
    if (readFor === "" || jobs.visits < 0) return;
    untrack(() => void library.load());
  });

  function write({ id }: SavedAnswer, value: Answer | null): Promise<boolean> {
    return library.answer(value === null ? { change: "remove", id } : { change: "write", id, value });
  }
</script>

{#snippet place(code: string | null)}
  {#if code !== null}<span class="text-text-2">{countryName(code, words.locale)}</span>{/if}
{/snippet}

{#if library.isUnread}
  <div class="pl-2.5" role="alert">
    <Notice>
      {t.unread}
      {#snippet actions()}<Button onclick={() => void library.load()}>{words.t.steps.again}</Button>{/snippet}
    </Notice>
  </div>
{:else if library.view}
  <ul aria-label={t.saved}>
    {#each library.view.answers as saved (saved.id)}
      <li>
        <AnswerLine
          question={saved.question}
          kind={saved.kind}
          value={saved.value}
          country={saved.country}
          lang={words.language}
          turn={library.steps.turn}
          text={saved.text}
          onanswer={(value: Answer | null) => write(saved, value)}
        >
          {#snippet about()}{@render place(saved.country)}{/snippet}
          {#snippet actions()}
            <Menu
              label={words.t.jobs.options}
              icon="more"
              items={[
                {
                  label: t.forget,
                  onselect: () => {
                    void write(saved, null);
                  },
                },
              ]}
            />
          {/snippet}
        </AnswerLine>
      </li>
    {/each}
    {#each library.view.offers as offer (offer.key)}
      <li>
        <AnswerLine
          question={offer.question}
          kind={offer.kind}
          value={null}
          country={offer.country}
          lang={words.language}
          turn={library.steps.turn}
          text=""
          onanswer={(value: Answer | null) =>
            value ? library.answer({ change: "add", key: offer.key, value }) : Promise.resolve(true)}
        >
          {#snippet about()}{@render place(offer.country)}{/snippet}
        </AnswerLine>
      </li>
    {/each}
  </ul>
{/if}
