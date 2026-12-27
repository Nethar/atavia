<script lang="ts">
  // Okno funkce: hned (`component`), nebo až po načtení jeho kódu (`load`).
  import type { Component } from "svelte";
  import type { AppApi, Feature, FeatureProps } from "./types";
  import Guard from "./diagnostics/Guard.svelte";
  import { errorText } from "$lib/util";

  let { feature, app, onclose }: { feature: Feature; app: AppApi; onclose: () => void } = $props();

  let View = $state<Component<FeatureProps> | null>(null);

  $effect(() => {
    const f = feature;
    if (f.component) {
      View = f.component;
      return;
    }
    View = null;
    let current = true;
    f.load?.()
      .then((m) => {
        if (current) View = m.default;
      })
      .catch((e) => {
        if (!current) return;
        app.error(errorText(e));
        onclose();
      });
    return () => {
      current = false;
    };
  });
</script>

{#if View}
  <Guard part="window" where={`okno ${feature.id}`} key={feature} float={!feature.panel} {onclose}>
    <View {app} {onclose} />
  </Guard>
{/if}
