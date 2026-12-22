<script lang="ts">
  // Záloha do složky: rodokmen, GEDCOM, tabulky a srovnané fotky a výřezy z matrik.
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";
  import CloseSave from "$lib/CloseSave.svelte";
  import Modal from "$lib/Modal.svelte";
  import { errorText } from "$lib/util";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";

  let { app, onclose }: FeatureProps = $props();

  interface Report {
    dir: string;
    people: number;
    families: number;
    media_files: number;
    written: number;
    removed: number;
    missing: string[];
  }

  /** Složka se pamatuje pro každý rodokmen zvlášť (podle cesty k souboru). */
  const KEY = "folder-export";
  // klíč se vezme jednou při otevření okna
  const treeKey = untrack(() => app.tree?.path ?? app.tree?.name ?? "");
  const remembered = (): Record<string, string> => {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? "{}");
    } catch {
      return {};
    }
  };
  let dir = $state<string>(remembered()[treeKey] ?? "");
  let target = $state("");
  let busy = $state(false);
  let failed = $state("");
  let report = $state<Report | null>(null);

  async function updateTarget() {
    target = dir ? await invoke<string>("folder_export_target", { dir }).catch(() => dir) : "";
  }
  updateTarget();

  async function choose() {
    // Testy ovládání podstrčí složku, nativní okno výběru se v nich ovládat nedá.
    const hook = window as unknown as { __folderExportDir?: string };
    const path = hook.__folderExportDir ?? (await open({ directory: true, title: tx().chooseTitle, defaultPath: dir || undefined }));
    if (typeof path !== "string") return;
    dir = path;
    report = null;
    await updateTarget();
  }

  async function run() {
    if (!dir) await choose();
    if (!dir) return;
    busy = true;
    failed = "";
    report = null;
    try {
      const r = await invoke<Report>("folder_export_save", { dir });
      report = r;
      // příště rovnou do složky se zálohou
      const all = remembered();
      all[treeKey] = r.dir;
      localStorage.setItem(KEY, JSON.stringify(all));
      dir = r.dir;
      target = r.dir;
      app.notify(tx().notify(r.dir));
    } catch (e) {
      failed = errorText(e);
    } finally {
      busy = false;
    }
  }

  /** Cesta pro zobrazení: iCloud Drive a domovská složka zkráceně (celá je v bublině). */
  function shortPath(p: string): string {
    return p
      .replace(/^\/Users\/[^/]+\/Library\/Mobile Documents\/com~apple~CloudDocs/, "iCloud Drive")
      .replace(/^\/(Users|home)\/[^/]+(?=\/|$)/, "~");
  }

  const openFolder = () => invoke("folder_export_open", { dir: report?.dir ?? target }).catch((e) => (failed = errorText(e)));
</script>

<Modal title={tx().title} {onclose}>
  <p>{tx().intro}</p>
  <ul class="small">
    {#each tx().items as item}<li>{item}</li>{/each}
  </ul>
  <p class="muted small">{tx().again}</p>
  <div class="folder">
    <span>{tx().folder}:</span>
    <code class="path" data-testid="folder-export-dir" title={dir}>{dir ? shortPath(dir) : tx().noFolder}</code>
    <button onclick={choose} disabled={busy}>{tx().choose}</button>
  </div>
  {#if target && target !== dir}<p class="muted small">{tx().subfolder(shortPath(target))}</p>{/if}
  {#if busy}
    <p class="muted" role="status">{tx().saving}</p>
  {:else if report}
    <p class="ok" data-testid="folder-export-done">
      {tx().done(report.media_files, report.written)}{report.removed ? tx().removed(report.removed) : ""}
    </p>
    {#if report.missing.length}
      <p class="small">{tx().missing(report.missing.length)}</p>
      <ul class="small missing">
        {#each report.missing.slice(0, 20) as m}<li><code>{m}</code></li>{/each}
        {#if report.missing.length > 20}<li>…</li>{/if}
      </ul>
    {/if}
  {:else if !failed}
    <!-- místo pro výsledek, ať se tlačítka po uložení neposunou -->
    <p aria-hidden="true">&nbsp;</p>
  {/if}
  {#if failed}<p class="error-text">{failed}</p>{/if}
  {#snippet footer()}
    {#if report}<button onclick={openFolder}>{tx().open}</button>{/if}
    <CloseSave done={!!report} save={tx().save} onsave={run} {onclose} disabled={busy} />
  {/snippet}
</Modal>

<style>
  ul { margin: 0.2rem 0 0.5rem 1.2rem; padding: 0; }
  .folder { display: flex; align-items: baseline; gap: 0.5rem; margin: 0.6rem 0; }
  .folder button { flex: none; align-self: center; }
  /* celá cesta, dlouhá se zalomí kdekoli */
  .path { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .ok { color: var(--ok, inherit); }
  .missing { max-height: 8rem; overflow: auto; }
  .error-text { color: var(--danger); }
</style>
