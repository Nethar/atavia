<script lang="ts">
  import { t } from "$lib/i18n";
  // Textové shrnutí osoby nebo svatby (jako v Ancestry 1): uložit, zkopírovat, vytisknout.
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "./Modal.svelte";
  import { errorText, escapeXml, safeFileName } from "$lib/util";

  let {
    title,
    person,
    family = null,
    fileName,
    onclose,
    onerror,
  }: {
    title: string;
    person: number;
    family?: number | null;
    fileName: string;
    onclose: () => void;
    onerror: (message: string) => void;
  } = $props();

  let text = $state("");
  let copied = $state(false);

  $effect(() => {
    invoke<string | null>("summary_text", { person, family })
      .then((t) => (text = t ?? ""))
      .catch((e) => onerror(errorText(e)));
  });

  const safe = () => safeFileName(fileName, t().dialogs.summaryFile, " ");

  async function saveFile() {
    const path = await save({ defaultPath: `${safe()}.txt`, filters: [{ name: t().dialogs.textFilter, extensions: ["txt"] }] });
    if (!path) return;
    await invoke("save_text", { path, text }).catch((e) => onerror(errorText(e)));
  }

  async function copy() {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  /** Tisk přes PDF: text jako jedna stránka A4. */
  async function print() {
    const lines = text.split("\n");
    const lh = 15;
    const height = 40 + lines.length * lh;
    const body = lines
      .map((l, i) => {
        const indent = (l.match(/^ */)?.[0].length ?? 0) * 3;
        const bold = i === 0 ? ' font-weight="bold" font-size="15"' : "";
        return `<text x="${20 + indent}" y="${30 + i * lh}"${bold} xml:space="preserve">${escapeXml(l.trim())}</text>`;
      })
      .join("");
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="555" height="${height}" font-family="Noto Sans" font-size="11" fill="#111">${body}</svg>`;
    await invoke("print_svg", {
      svg,
      options: { paper: "A4", orientation: "portrait", layout: "fit", margin_mm: 15, title: "" },
    }).catch((e) => onerror(errorText(e)));
  }
</script>

<Modal {title} {onclose} wide>
  <textarea readonly value={text} rows="22"></textarea>
  {#snippet footer()}
    <button onclick={copy}>{copied ? t().dialogs.copied : t().dialogs.copy}</button>
    <button onclick={saveFile}>{t().dialogs.saveFile}</button>
    <button onclick={print}>{t().dialogs.print}</button>
    <span style="flex: 1"></span>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    font-size: 0.85rem;
    line-height: 1.45;
    resize: vertical;
  }
</style>
