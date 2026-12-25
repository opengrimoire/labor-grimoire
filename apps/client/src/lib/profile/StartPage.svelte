<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import IntakeActions from "./IntakeActions.svelte";
  import PasteField from "./PasteField.svelte";
  import { profile } from "./store.svelte";
</script>

<!-- The profile while it is empty: a sheet that waits for a CV. -->
<div class="grid max-w-[46rem] content-start gap-3 p-8 pl-12 max-sm:pl-8">
  <h1 class="sr-only">{words.t.navigation.profile}</h1>
  <PasteField rows={16} />
  <div class="flex flex-wrap items-center gap-2">
    <IntakeActions />
    <Button
      kind="quiet"
      onclick={() => {
        profile.start();
      }}
    >
      {words.t.start.without}
    </Button>
  </div>
</div>
