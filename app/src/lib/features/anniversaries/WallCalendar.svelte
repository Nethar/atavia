<script lang="ts">
  // Kalendář výročí na zeď: volby a vedle nich stránky, jak vyjdou z tiskárny.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import PdfPages from "../print-preview/PdfPages.svelte";
  import PreviewSplit from "../print-preview/PreviewSplit.svelte";
  import type { AppApi } from "../types";
  import {
    errorText,
    FILTER_KEYS,
    months,
    printPdf,
    savePdf,
    today,
    weekday,
    type Anniversary,
    type Block,
    type CalendarSettings,
    type PdfDocument,
    type Ymd,
  } from "./calendar";
  import { tx } from "./texts";

  let { app, settings, onclose }: { app: AppApi; settings: CalendarSettings; onclose: () => void } = $props();

  const now = today();
  let year = $state(now.month === 12 ? now.year + 1 : now.year);
  let pagePerMonth = $state(true);
  let working = $state(false);
  let error = $state("");

  async function calendarDoc(): Promise<PdfDocument> {
    // prázdné nebo desetinné pole roku
    const y = Math.min(9999, Math.max(1, Math.trunc(Number(year) || now.year)));
    const all = await invoke<Anniversary[]>("calendar_anniversaries", {
      date: { year: y, month: 1, day: 1 },
      scope: "year",
      filter: $state.snapshot(settings.calendarFilter),
    });
    const blocks: Block[] = [];
    for (let m = 1; m <= 12; m++) {
      const items = all.filter((a) => a.month === m && a.on);
      if (m > 1 && pagePerMonth) blocks.push({ type: "page_break" });
      blocks.push({ type: "heading", text: `${months()[m - 1][0].toUpperCase()}${months()[m - 1].slice(1)} ${y}` });
      if (!items.length) {
        blocks.push({ type: "note", text: tx().none });
        continue;
      }
      blocks.push({
        type: "table",
        columns: [
          { title: tx().columnDay, width: 1.1 },
          { title: tx().columnWho, width: 3.2 },
          { title: tx().columnWhat, width: 3 },
        ],
        rows: items.map((a) => {
          const on = a.on as Ymd;
          return [
            `${t().dates.numericShort(on.day, on.month)} ${weekday(on).slice(0, 2)}`,
            a.persons.map((p) => p.name).join(tx().and) + (a.living ? "" : " †"),
            `${a.label}${a.round ? " *" : ""}${a.approximate ? tx().approximately : ""}`,
          ];
        }),
      });
    }
    blocks.push({ type: "note", text: tx().legend });
    return {
      title: tx().calendarTitle(y),
      subtitle: app.tree?.name ?? "",
      blocks,
    };
  }

  /** Dokument, ze kterého se právě kreslí náhled; další stránky už se znovu nesestavují. */
  let shown: PdfDocument | null = null;

  async function load(from: number, count: number, scale: number) {
    if (from === 0 || !shown) shown = await calendarDoc();
    return invoke<ArrayBuffer>("calendar_pdf_pages", { doc: shown, from, count, scale });
  }

  async function calendarPdf(print: boolean) {
    working = true;
    error = "";
    try {
      const doc = await calendarDoc();
      if (print) await printPdf(app, doc);
      else await savePdf(app, doc, doc.title);
    } catch (e) {
      error = errorText(e);
    } finally {
      working = false;
    }
  }
</script>

<Modal title={tx().wallTitle} {onclose} huge>
  <PreviewSplit>
    <label>{tx().yearLabel} <input type="number" bind:value={year} min="1" max="9999" class="year" /></label>
    <label><input type="checkbox" bind:checked={pagePerMonth} /> {tx().pagePerMonth}</label>
    <fieldset>
      <legend>{tx().include}</legend>
      {#each FILTER_KEYS as key (key)}
        <label><input type="checkbox" bind:checked={settings.calendarFilter[key]} /> {tx().filters[key]}</label>
      {/each}
    </fieldset>
    <p class="muted">{tx().calendarIntro}</p>
    {#if error}<p class="error">{error}</p>{/if}
    {#snippet preview()}
      <PdfPages {load} key={JSON.stringify([year, pagePerMonth, settings.calendarFilter, app.version])} />
    {/snippet}
  </PreviewSplit>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
    <button onclick={() => calendarPdf(false)} disabled={working}>{tx().savePdf}</button>
    <button class="primary" data-print-key onclick={() => calendarPdf(true)} disabled={working}>{tx().print}</button>
  {/snippet}
</Modal>

<style>
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.4rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  label { display: flex; align-items: center; gap: 0.45rem; }
  p { margin: 0; }
  .year { width: 6rem; }
  .muted { color: var(--muted); font-size: 0.9rem; }
  .error { color: var(--danger); }
</style>
