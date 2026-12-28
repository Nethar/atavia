<script lang="ts">
  // Okno z karty osoby (KinDialog) otevřené z nabídky: první je vybraná osoba, obě jdou změnit.
  import { untrack } from "svelte";
  import KinDialog from "$lib/KinDialog.svelte";
  import type { FeatureProps } from "../types";

  let { app, onclose }: FeatureProps = $props();

  const selected = untrack(() => app.selected);
  const person = selected === null ? null : { id: selected };
</script>

<KinDialog {person} people={app.people} tab="relation" onselect={app.go} onsaveview={app.saveView} {onclose} />
