<script lang="ts">
  import type { CvLine, CvView, JobChange, JobRequirement, Side } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Note, { type NoteAction } from "$lib/ui/Note.svelte";
  import { isKept, moved, reasonText } from "./reasons";

  interface Props {
    line: CvLine;
    view: CvView;
    /** The requirements that the line answers. */
    requirements: readonly JobRequirement[];
    change: (changes: readonly JobChange[]) => void;
    /** Shows a requirement in the posting. */
    onrequirement: (id: string) => void;
    /** Asks for other words for lines of the profile. */
    onreword?: (facts: readonly string[]) => void;
  }

  const { line, view, requirements, change, onrequirement, onreword }: Props = $props();
  const t = $derived(words.t.jobs.sheet);
  const { id } = $derived(line);

  const actions = $derived.by((): NoteAction[] => {
    const decide = (decision: "keep" | "leave_out" | "automatic") => (): void => {
      change([{ change: "decide", id, decision }]);
    };
    const move = (label: string, by: Side): NoteAction[] => {
      const changes = moved(view, id, by);
      return changes
        ? [
            {
              label,
              onselect: () => {
                change(changes);
              },
            },
          ]
        : [];
    };
    return [
      { label: t.leaveOut, onselect: decide("leave_out") },
      isKept(line)
        ? { label: t.automatic, onselect: decide("automatic") }
        : { label: t.keep, onselect: decide("keep") },
      ...move(t.up, "up"),
      ...move(t.down, "down"),
      ...(onreword
        ? [
            {
              label: words.t.help.ask.reword,
              onselect: () => {
                onreword([id]);
              },
            },
          ]
        : []),
    ];
  });
</script>

{#snippet details()}
  {#if requirements.length > 0}
    <ul aria-label={t.answers} class="max-h-24 overflow-y-auto">
      {#each requirements as requirement (requirement.id)}
        <li>
          <button
            type="button"
            class="-ml-1 line-clamp-2 min-h-6 rounded-control px-1 text-left text-body wrap-anywhere hover:bg-hover"
            onclick={() => {
              onrequirement(requirement.id);
            }}
          >
            {requirement.text}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<Note selected {details} {actions}>
  {requirements.length > 0 ? `${t.answers}.` : ""}
  {reasonText(t, line)}
</Note>
