<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Import GEDCOM: soubor z jiného programu se převede na nový rodokmen a hned uloží.
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import { switchTree } from "$lib/leave";
  import type { TreeOverview, UiError } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { shrinkLoaded, type ImageSaving } from "../media/shrink.svelte";
  import { errorText } from "$lib/util";
  import { chooseTreeFile } from "$lib/treeFile";
  import { loadSurnameRules } from "../surname-rules/rules";

  let { app, onclose }: FeatureProps = $props();

  const saved = (() => {
    try {
      return JSON.parse(localStorage.getItem("gedcom-import") ?? "{}");
    } catch {
      return {};
    }
  })();
  let mediaAsLinks = $state<boolean>(saved.mediaAsLinks ?? false);
  let keepIds = $state<boolean>(saved.keepIds ?? true);
  let marriedSurnames = $state<boolean>(saved.marriedSurnames ?? true);
  let busy = $state(false);
  let failed = $state("");

  async function choose() {
    // testy ovládání předají cesty (soubor GEDCOM, nový rodokmen) rovnou, okna systému ovládat nejdou
    const preset = (globalThis as { __gedcomPick?: [string, string] }).__gedcomPick;
    const path = preset?.[0] ?? await open({
      multiple: false,
      directory: false,
      filters: [
        { name: "GEDCOM", extensions: ["ged", "gdz", "gedcom", "zip"] },
        { name: tx().allFiles, extensions: ["*"] },
      ],
    });
    if (typeof path !== "string") return;
    const saveTo = preset?.[1] ?? await chooseTreeFile("import", "", path);
    if (!saveTo) return;
    localStorage.setItem("gedcom-import", JSON.stringify({ mediaAsLinks, keepIds, marriedSurnames }));
    busy = true;
    failed = "";
    try {
      const options = {
        media_as_links: mediaAsLinks,
        keep_ids: keepIds,
        married_surnames: marriedSurnames,
        female_forms: loadSurnameRules().genderForms,
      };
      const shrink = await shrinkLoaded(() => invoke<ImageSaving[]>("gedcom_read", { path, options }));
      const tree = await switchTree(() => invoke<TreeOverview>("gedcom_import", { path, options, saveTo, shrink }));
      app.showTree(tree);
      const n = tree.report?.warnings.length ?? 0;
      app.notify(
        tx().loaded(tree.stats.people, n),
      );
      onclose();
    } catch (e) {
      failed = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().title} {onclose} keepOnLeave>
  <p class="small">
    {tx().intro}
  </p>
  <label><input type="checkbox" bind:checked={mediaAsLinks} disabled={busy} /> {tx().mediaAsLinks}</label>
  <label><input type="checkbox" bind:checked={keepIds} disabled={busy} /> {tx().keepIds}</label>
  <label><input type="checkbox" bind:checked={marriedSurnames} disabled={busy} /> {tx().marriedSurnames}</label>
  {#if busy}<p class="busy" role="status"><span class="spinner" aria-hidden="true"></span>{tx().busy}</p>{/if}
  {#if failed}<p class="error-text">{failed}</p>{/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <button class="primary" onclick={choose} disabled={busy}>{busy ? tx().loading : tx().choose}</button>
  {/snippet}
</Modal>

<style>
  .error-text { color: var(--danger); }
  label { display: block; margin: 0.35rem 0; }
  .busy { display: flex; align-items: center; gap: 0.5rem; font-weight: 600; }
  .spinner {
    width: 1rem; height: 1rem; border-radius: 50%;
    border: 2px solid var(--border, #888); border-top-color: var(--accent, #4a7bd0);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
