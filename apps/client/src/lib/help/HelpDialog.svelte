<script lang="ts">
  import { untrack } from "svelte";
  import { copy } from "$lib/app/copy";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Dialog from "$lib/ui/Dialog.svelte";
  import TextArea from "$lib/ui/TextArea.svelte";
  import { help, type HelpRequest } from "./help.svelte";
  import { sayServer, server } from "./server.svelte";

  interface Props {
    request: HelpRequest;
    /** Opens the settings, where the person connects the server of a model. */
    onsettings: () => void;
  }

  const { request, onsettings }: Props = $props();
  const t = $derived(words.t.help);

  let answer = $state("");
  /** Whether the text is on the clipboard, after the person asked for it. */
  let isCopied = $state<boolean>();
  let isPending = $state(false);

  const ready = $derived(server.view.state === "ready" ? server.view : undefined);
  const refusal = $derived.by(() => {
    if (!request.refusal) return undefined;
    return request.refusal === "no_answer" ? t.server.noAnswer : sayServer(t.server, request.refusal);
  });
  const status = $derived(request.isSending ? t.sending : isCopied === false ? t.uncopied : "");

  $effect(() => {
    untrack(() => void server.load());
  });

  async function read(text: string): Promise<void> {
    if (isPending) return;
    isPending = true;
    await help.read(text);
    isPending = false;
  }

  const close = (): void => {
    help.close();
  };
</script>

<Dialog title={t.titles[request.ask.task]} onclose={close}>
  {#if request.help}
    <div class="grid grid-cols-1 gap-4">
      <p>{ready ? t.sendThis(ready.server.host, ready.model.name) : t.copyThis}</p>
      {#if server.view.state === "key_missing"}
        <p>{t.lockedOut(server.view.server.host)}</p>
      {/if}
      {#if request.help.is_cut}<p>{t.cut}</p>{/if}
      <!-- The person sees all that leaves, and the keyboard can scroll it. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <pre
        role="region"
        aria-label={t.text}
        tabindex="0"
        class="max-h-48 overflow-y-auto border-y border-rule py-2 font-sans text-note wrap-anywhere whitespace-pre-wrap text-text-2 -outline-offset-2">{request
          .help.text}</pre>
      {#if refusal}<p role="alert">{refusal}</p>{/if}
      <TextArea
        label={t.answer}
        placeholder={t.paste}
        scrolls
        rows={ready ? 2 : 4}
        spellcheck={false}
        readonly={request.isSending}
        bind:value={answer}
        error={request.trouble && t.problems[request.trouble]}
        oninput={(event: Event & { currentTarget: HTMLTextAreaElement }) => {
          // A pasted answer is complete, so it needs no button.
          if (event instanceof InputEvent && event.inputType === "insertFromPaste")
            void read(event.currentTarget.value);
        }}
      />
      <p role="status" class="text-text-2 empty:-mt-4">{status}</p>
    </div>
  {:else if request.trouble}
    <p role="alert">{t.problems[request.trouble]}</p>
  {/if}
  {#snippet actions()}
    {#if request.isSending}
      <Button kind="quiet" onclick={() => void help.stop()}>{t.stop}</Button>
    {:else}
      <Button kind={request.help ? "quiet" : "main"} onclick={close}>{t.close}</Button>
    {/if}
    {#if request.help}
      {const { text } = $derived(request.help)}
      {#if refusal || server.view.state === "key_missing"}
        <Button onclick={onsettings}>{t.openSettings}</Button>
      {/if}
      <Button
        kind={answer === "" && !ready ? "main" : "plain"}
        onclick={() => void copy(text).then((isThere) => (isCopied = isThere))}
      >
        {isCopied ? t.copied : t.copy}
      </Button>
      {#if answer !== ""}
        <Button kind="main" pending={isPending} onclick={() => void read(answer)}>{t.read}</Button>
      {:else if ready}
        {const { server: to, model } = $derived(ready)}
        <Button kind="main" pending={request.isSending} onclick={() => void help.send(to.address, model.id)}>
          {t.sendTo(to.host)}
        </Button>
      {/if}
    {/if}
  {/snippet}
</Dialog>
