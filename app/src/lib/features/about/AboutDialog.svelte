<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // O programu: verze, autor, licence a odkazy (v Ancestry 1 „O programu“ a „Podpořte Ancestry“).
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/Modal.svelte";
  import { webPage } from "$lib/webPage";
  import type { AppInfo } from "$lib/types";
  import type { FeatureProps } from "../types";
  import SupportDialog from "../support/SupportDialog.svelte";
  import { tx as supportTx } from "../support/texts";
  import { isPortable } from "../portable/portable";
  import { tx as portableTx } from "../portable/texts";

  let { app, onclose }: FeatureProps = $props();
  let supporting = $state(false);
  let info = $state<AppInfo | null>(null);
  invoke<AppInfo>("app_info").then((i) => (info = i)).catch(() => null);

  const SOURCE = "https://github.com/nethar/atavia";
</script>

<Modal title={tx().title} {onclose}>
  <div class="about">
    <img src="/favicon.svg" alt="" width="56" height="56" />
    <div>
      <h3>Atavia 2</h3>
      <p class="muted small">{tx().version(info?.app_version ?? "…")}{#if isPortable}{" · "}{portableTx().label}{/if}</p>
      <p>{tx().about}</p>
      <p class="muted small">{tx().formerly}</p>
      <p class="small">{tx().license}</p>
      <p>
        <button class="link" onclick={() => openUrl(webPage())}>atavia.nethar.cz</button>
        ·
        <button class="link" onclick={() => openUrl(SOURCE)}>{tx().source}</button>
      </p>
    </div>
  </div>
  {#snippet footer()}
    <button onclick={() => (supporting = true)}>{supportTx().menu}</button>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>
{#if supporting}<SupportDialog {app} onclose={() => (supporting = false)} />{/if}

<style>
  .about { display: flex; gap: 1rem; align-items: flex-start; }
  h3 { margin: 0; }
  p { margin: 0.3rem 0; }
</style>
