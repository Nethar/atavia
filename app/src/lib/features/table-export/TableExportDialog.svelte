<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Export osob do tabulky XLSX nebo CSV (náhrada „Export TXT pro Excel“ z Ancestry 1).
  // Volba sloupců a jejich pořadí, výběr podle skupin, náhled a zapamatované nastavení.
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import type { FeatureProps } from "../types";
  import GroupFilter from "../web-export/GroupFilter.svelte";
  import { emptySelection, loadSettings, safeFileName, saveSettings } from "../web-export/types";
  import type { ColumnInfo, TableOptions, TablePreview, TableSettings } from "./types";
  import { takePeople } from "../search/handOver";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  const KEY = "atavia.tableExport";
  const settings = $state<TableSettings>(
    loadSettings<TableSettings>(KEY, {
      columns: null,
      selection: emptySelection(),
      header: true,
      format: "xlsx",
      delimiter: "semicolon",
      dateFormat: "plain",
    }),
  );

  /** Osoby z podrobného hledání; uložený výběr podle skupin pro ně neplatí. */
  let people = $state.raw<number[] | null>(takePeople());

  let available = $state<ColumnInfo[]>([]);
  /** Vybrané sloupce v pořadí, v jakém budou v tabulce. */
  let chosen = $state<string[]>([]);
  let preview = $state<TablePreview | null>(null);
  let error = $state("");
  let busy = $state(false);

  invoke<ColumnInfo[]>("table_export_columns")
    .then((cols) => {
      available = cols;
      const known = new Set(cols.map((c) => c.column));
      chosen = settings.columns?.filter((c) => known.has(c)) ?? cols.filter((c) => c.default).map((c) => c.column);
    })
    .catch((e) => (error = errorText(e)));

  const label = (col: string) => available.find((c) => c.column === col)?.label ?? col;
  const options = (): TableOptions => ({ columns: chosen, selection: people ? emptySelection() : settings.selection, people, header: settings.header, iso_dates: settings.dateFormat === "iso" });

  // náhled se obnoví po každé změně výběru; starší odpověď už nepřepíše novější
  let request = 0;
  let loading = $state(false);
  $effect(() => {
    const opts = $state.snapshot(options());
    void app.version;
    if (!available.length) return;
    const mine = ++request;
    loading = true;
    invoke<TablePreview>("table_export_preview", { options: opts })
      .then((p) => {
        if (mine === request) preview = p;
      })
      .catch((e) => {
        if (mine === request) error = errorText(e);
      })
      .finally(() => {
        if (mine === request) loading = false;
      });
  });

  function toggle(col: string, on: boolean) {
    if (on) {
      // nový sloupec se zařadí podle pořadí v nabídce
      const order = available.map((c) => c.column);
      chosen = [...chosen, col].sort((a, b) => order.indexOf(a) - order.indexOf(b));
    } else {
      chosen = chosen.filter((c) => c !== col);
    }
  }

  function move(col: string, delta: number) {
    const i = chosen.indexOf(col);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= chosen.length) return;
    const next = [...chosen];
    [next[i], next[j]] = [next[j], next[i]];
    chosen = next;
  }

  const setAll = () => (chosen = available.map((c) => c.column));
  const setDefault = () => (chosen = available.filter((c) => c.default).map((c) => c.column));

  async function exportTable() {
    error = "";
    const ext = settings.format;
    const path = await save({
      defaultPath: `${safeFileName(app.tree?.name ?? "")}.${ext}`,
      filters: [
        ext === "xlsx"
          ? { name: tx().xlsxFilter, extensions: ["xlsx"] }
          : ext === "txt"
            ? { name: tx().txtFilter, extensions: ["txt"] }
            : { name: tx().csvFilter, extensions: ["csv"] },
      ],
    });
    if (!path) return;
    busy = true;
    try {
      const count = await invoke<number>("table_export_save", {
        options: options(),
        // TXT jako v Ancestry 1: text s údaji oddělenými tabulátory
        format: ext === "txt" ? "csv" : ext,
        delimiter: ext === "txt" ? "tab" : settings.delimiter,
        sheetName: app.tree?.name ?? tx().sheet,
        path,
      });
      saveSettings(KEY, { ...$state.snapshot(settings), columns: chosen });
      app.notify(tx().saved(count));
      onclose();
    } catch (e: any) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().title} {onclose} wide>
  <div class="layout">
    <div class="side">
      <fieldset>
        <legend>{tx().columns}</legend>
        <div class="quick">
          <button class="link" onclick={setDefault}>{tx().defaults}</button>
          <button class="link" onclick={setAll}>{tx().all}</button>
          <button class="link" onclick={() => (chosen = [])}>{tx().none}</button>
        </div>
        <div class="cols">
          {#each available as c (c.column)}
            <label><input type="checkbox" checked={chosen.includes(c.column)}
              onchange={(e) => toggle(c.column, e.currentTarget.checked)} /> {c.label}</label>
          {/each}
        </div>
      </fieldset>
    </div>

    <div class="main">
      <div class="row">
        <label>{tx().format}
          <select bind:value={settings.format}>
            <option value="xlsx">Excel (XLSX)</option>
            <option value="csv">CSV</option>
            <option value="txt">{tx().txtOption}</option>
          </select>
        </label>
        {#if settings.format === "csv"}
          <label>{tx().delimiter}
            <select bind:value={settings.delimiter}>
              <option value="semicolon">{tx().semicolon}</option>
              <option value="comma">{tx().comma}</option>
              <option value="tab">{tx().tab}</option>
              <option value="space">{tx().space}</option>
            </select>
          </label>
        {/if}
        <label>{tx().dateFormat}
          <select bind:value={settings.dateFormat}>
            <option value="plain">{tx().datePlain}</option>
            <option value="iso">{tx().dateIso}</option>
          </select>
        </label>
        <label class="check"><input type="checkbox" bind:checked={settings.header} /> {tx().header}</label>
      </div>

      {#if chosen.length}
        <div class="order" aria-label={tx().order}>
          {#each chosen as col, i (col)}
            <span class="chip">
              <button class="mini" title={tx().moveLeft} disabled={i === 0} onclick={() => move(col, -1)}>‹</button>
              {label(col)}
              <button class="mini" title={tx().moveRight} disabled={i === chosen.length - 1} onclick={() => move(col, 1)}>›</button>
            </span>
          {/each}
        </div>
      {/if}

      {#if people}
        <p class="found">{tx().onlyFound(people.length)} <button class="link" onclick={() => (people = null)}>{tx().everyone}</button></p>
      {:else}
        <GroupFilter bind:selection={settings.selection} />
      {/if}

      <div class="preview">
        {#if preview && chosen.length}
          <p class="note">{tx().preview(preview.table.rows.length, preview.total)}</p>
          <div class="scroll">
            <table>
              <thead><tr>{#each preview.table.header as h, i (i)}<th>{h}</th>{/each}</tr></thead>
              <tbody>
                {#each preview.table.rows as r, i (i)}
                  <tr>{#each r as v, j (j)}<td>{v}</td>{/each}</tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if !chosen.length}
          <p class="note">{tx().pickColumn}</p>
        {:else if loading}
          <p class="note">{tx().loading}</p>
        {/if}
      </div>
      {#if error}<p class="error">{error}</p>{/if}
    </div>
  </div>

  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <button class="primary" onclick={exportTable} disabled={busy || !chosen.length}>{busy ? tx().saving : tx().save}</button>
  {/snippet}
</Modal>

<style>
  .layout { display: grid; grid-template-columns: 14rem 1fr; gap: 1rem; min-height: 0; }
  .side fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.4rem 0.6rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  .quick { display: flex; flex-wrap: wrap; gap: 0.3rem; margin-bottom: 0.4rem; }
  .quick button { font-size: 0.75rem; padding: 0.1rem 0.45rem; }
  .cols { display: flex; flex-direction: column; gap: 0.15rem; max-height: 55vh; overflow-y: auto; }
  .cols label { display: flex; gap: 0.4rem; align-items: center; font-size: 0.9rem; }
  .main { display: flex; flex-direction: column; gap: 0.8rem; min-width: 0; }
  .row { display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: flex-end; }
  .row label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
  .row label.check { flex-direction: row; align-items: center; gap: 0.4rem; color: inherit; font-size: 0.9rem; }
  .order { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .chip { display: inline-flex; align-items: center; gap: 0.2rem; border: 1px solid var(--border); border-radius: 1rem; padding: 0.05rem 0.25rem; font-size: 0.8rem; }
  .mini { border: none; background: transparent; padding: 0 0.2rem; font-size: 0.9rem; line-height: 1; }
  .mini:disabled { opacity: 0.25; }
  .scroll { overflow: auto; max-height: 40vh; border: 1px solid var(--border); border-radius: 0.4rem; }
  table { border-collapse: collapse; font-size: 0.8rem; white-space: nowrap; }
  th { position: sticky; top: 0; background: var(--panel); text-align: left; border-bottom: 1px solid var(--border); }
  th, td { padding: 0.2rem 0.5rem; }
  tbody tr:nth-child(even) { background: color-mix(in srgb, var(--border) 25%, transparent); }
  .note { margin: 0 0 0.3rem; font-size: 0.85rem; color: var(--muted); }
  .found { margin: 0; font-size: 0.9rem; }
  .error { margin: 0; color: var(--danger); }
  @media (max-width: 40rem) { .layout { grid-template-columns: 1fr; } }
</style>
