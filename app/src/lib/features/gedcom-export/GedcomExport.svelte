<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Export GEDCOM 5.5.1 nebo 7.0, s fotkami ve složce vedle souboru nebo v balíčku GEDZIP.
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import type { UiError } from "$lib/types";
  import type { FeatureProps } from "../types";
  import GroupFilter from "../web-export/GroupFilter.svelte";
  import { emptySelection } from "../web-export/types";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  const saved = (() => {
    try {
      return JSON.parse(localStorage.getItem("gedcom-export") ?? "{}");
    } catch {
      return {};
    }
  })();
  let version = $state<"V551" | "V70">(saved.version ?? "V551");
  let gedzip = $state<boolean>(saved.gedzip ?? false);
  let embedded = $state<boolean>(saved.embedded ?? true);
  let linked = $state<boolean>(saved.linked ?? true);
  let privateLiving = $state<boolean>(saved.privateLiving ?? false);
  let withoutResearch = $state<boolean>(saved.withoutResearch ?? false);
  // výběr osob se nepamatuje, aby příští export nebyl omylem neúplný
  let selection = $state(emptySelection());
  let busy = $state(false);
  let failed = $state("");

  async function run() {
    const name = app.tree?.name || tx().defaultName;
    const ext = gedzip ? "gdz" : "ged";
    // Testy ovládání podstrčí cestu, nativní okno uložení se v nich ovládat nedá.
    const hook = window as unknown as { __gedcomSave?: string };
    const path = hook.__gedcomSave ?? await save({
      defaultPath: `${name}.${ext}`,
      filters: [gedzip ? { name: tx().gedzipFilter, extensions: ["gdz"] } : { name: "GEDCOM", extensions: ["ged"] }],
    });
    if (!path) return;
    localStorage.setItem("gedcom-export", JSON.stringify({ version, gedzip, embedded, linked, privateLiving, withoutResearch }));
    busy = true;
    failed = "";
    try {
      const r = await invoke<{ people: number; families: number; files: number }>("gedcom_export", {
        path,
        options: { version, selection: $state.snapshot(selection), embedded_media: embedded, linked_media: linked, private_living: privateLiving, without_research: withoutResearch, media_dir: "" },
      });
      const files = r.files ? (gedzip ? tx().filesInPackage(r.files) : tx().filesBeside(r.files)) : "";
      app.notify(tx().saved(r.people, r.families, files));
      onclose();
    } catch (e) {
      failed = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().title} {onclose}>
  <p class="small">{tx().intro}</p>
  <fieldset>
    <legend>{tx().version}</legend>
    <label><input type="radio" bind:group={version} value="V551" /> {tx().v551}</label>
    <label><input type="radio" bind:group={version} value="V70" /> {tx().v70}</label>
  </fieldset>
  <GroupFilter bind:selection />
  <fieldset>
    <legend>{tx().media}</legend>
    <label><input type="checkbox" bind:checked={embedded} /> {tx().embedded}</label>
    <label><input type="checkbox" bind:checked={linked} /> {tx().linked}</label>
    <label><input type="checkbox" bind:checked={gedzip} /> {tx().gedzip}</label>
    <p class="muted small">{gedzip ? tx().gedzipHint : tx().folderHint}</p>
  </fieldset>
  <label><input type="checkbox" bind:checked={privateLiving} /> {tx().privateLiving}</label>
  <label><input type="checkbox" bind:checked={withoutResearch} /> {tx().withoutResearch}</label>
  {#if failed}<p class="error-text">{failed}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <button class="primary" onclick={run} disabled={busy}>{busy ? tx().saving : tx().save}</button>
  {/snippet}
</Modal>

<style>
  .error-text { color: var(--danger); }
  fieldset { border: 1px solid var(--border); border-radius: 0.45rem; margin: 0.6rem 0; padding: 0.4rem 0.7rem; }
  legend { font-size: 0.85rem; padding: 0 0.3rem; }
  label { display: block; margin: 0.3rem 0; }
</style>
