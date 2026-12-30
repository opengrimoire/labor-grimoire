<script lang="ts">
  import Page from "$lib/shell/Page.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Button from "$lib/ui/Button.svelte";
  import IntakeActions from "./IntakeActions.svelte";
  import PasteField from "./PasteField.svelte";
  import { profile } from "./store.svelte";
</script>

<!-- The profile while it is empty: a field that waits for a CV. -->
<Page title={words.t.navigation.profile}>
  <div class="mx-auto grid max-w-[46rem] content-start gap-3 pt-6">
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
</Page>
