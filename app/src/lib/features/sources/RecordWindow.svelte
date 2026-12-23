<script lang="ts">
  // Okno zápisu nad formulářem osoby nebo svazku (viz recordHost). Přesune se na konec
  // stránky, aby bylo nad kartou a psaní v něm kartu neukládalo.
  import RecordDialog from "./RecordDialog.svelte";
  import type { RecordHost } from "./recordHost.svelte";
  import { toBody } from "./state.svelte";

  let { host }: { host: RecordHost } = $props();

  const person = $derived(host.owner.person());
  const family = $derived(host.owner.family());
  const ids = $derived(host.owner.events().flatMap((e) => (e.id !== null ? [e.id] : [])));
</script>

{#if host.request}
  {@const r = host.request}
  <div class="window" use:toBody>
    <RecordDialog
      record={r.record}
      isNew={r.index === null}
      own={host.facts()}
      ownEvents={ids}
      ownGeneral={!!host.owner.general}
      people={person === null ? [] : [person]}
      {family}
      name={host.owner.name()}
      files={r.files}
      paths={r.paths}
      onsave={(result) => host.save(result)}
      onclose={() => (host.request = null)}
    />
  </div>
{/if}

<style>
  .window { display: contents; }
</style>
