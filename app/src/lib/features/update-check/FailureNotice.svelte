<script lang="ts">
  // Srozumitelná chyba aktualizace: co se stalo, rada stáhnout verzi ručně, tlačítko na stránku
  // Stažení a technický text schovaný pod Podrobnostmi (dá se označit a zkopírovat).
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { tx } from "./texts";
  import { isPortable, openPortablePage } from "../portable/portable";
  import { tx as portableTx } from "../portable/texts";
  import { webPage } from "$lib/webPage";
  import type { UpdateFailure } from "./failure";

  let { failure }: { failure: UpdateFailure } = $props();
</script>

<p class="failure">{tx()[failure.kind]}</p>
<p>{isPortable ? portableTx().updateHint : tx().manual}</p>
<p><button onclick={() => (isPortable ? openPortablePage() : openUrl(webPage("stazeni.html")))}>{tx().openDownload}</button></p>
{#if failure.detail}
  <details class="small">
    <summary>{tx().details}</summary>
    <pre>{failure.detail}</pre>
  </details>
{/if}

<style>
  p { margin: 0.4rem 0; }
  details { margin-top: 0.6rem; }
  summary { cursor: pointer; color: var(--muted, inherit); }
  pre {
    white-space: pre-wrap;
    word-break: break-word;
    user-select: text;
    -webkit-user-select: text;
    max-height: 10rem;
    overflow: auto;
    margin: 0.4rem 0 0;
    padding: 0.4rem 0.5rem;
    border-radius: 4px;
    background: var(--bg-soft, rgba(127, 127, 127, 0.12));
  }
</style>
