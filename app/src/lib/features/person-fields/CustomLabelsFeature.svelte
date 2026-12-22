<script lang="ts">
  // Okno z nabídky Rodokmen: názvy vlastních údajů otevřeného rodokmenu.
  import type { FeatureProps } from "../types";
  import CustomLabelsDialog from "./CustomLabelsDialog.svelte";

  let { app, onclose }: FeatureProps = $props();
</script>

<CustomLabelsDialog labels={app.tree?.custom_labels ?? []} apply={(e) => app.applyEdited(e)} canMove {onclose} />
