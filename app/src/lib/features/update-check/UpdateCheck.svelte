<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Ruční kontrola nové verze (v Ancestry 1 „Zkontrolovat nejnovější verzi“).
  // Program kontroluje i sám po spuštění; tady je kontrola na požádání s výsledkem.
  import { invoke } from "@tauri-apps/api/core";
  import type { Update } from "@tauri-apps/plugin-updater";
  import { checkUpdate } from "./offers";
  import { installNewest } from "./latest";
  import { describeFailure, takeReportedFailure, type UpdateFailure } from "./failure";
  import FailureNotice from "./FailureNotice.svelte";
  import { isPortable, openPortablePage } from "../portable/portable";
  import { tx as portableTx } from "../portable/texts";
  import { saveBeforeClosing } from "$lib/leave";
  import { relaunch } from "@tauri-apps/plugin-process";
  import Modal from "$lib/Modal.svelte";
  import type { AppInfo } from "$lib/types";
  import type { FeatureProps } from "../types";

  let { app, onclose }: FeatureProps = $props();

  let current = $state("");
  let status = $state<"checking" | "latest" | "available" | "failed">("checking");
  let update = $state<Update | null>(null);
  let failure = $state<UpdateFailure | null>(null);
  let progress = $state<string | null>(null);

  invoke<AppInfo>("app_info").then((i) => (current = i.app_version)).catch(() => null);
  // okno otevřelo hlavní okno kvůli chybě tlačítka Aktualizovat v horní liště
  const reported = takeReportedFailure();
  if (reported) {
    failure = reported;
    status = "failed";
  } else {
    checkUpdate()
      .then((u) => {
        update = u;
        status = u ? "available" : "latest";
      })
      .catch((e) => {
        failure = describeFailure("check", e);
        status = "failed";
      });
  }

  async function install() {
    if (!update) return;
    try {
      let total = 0;
      let done = 0;
      progress = t().toolbar.downloading;
      // instalace program ukončí (na Windows už během stahování): rozepsané se uloží předem
      await saveBeforeClosing("program");
      update = await installNewest(update, () => checkUpdate(), (e) => {
        if (e.event === "Started") {
          // při náhradní nabídce se stahuje znovu od začátku
          total = e.data.contentLength ?? 0;
          done = 0;
        } else if (e.event === "Progress") {
          done += e.data.chunkLength;
          if (total) progress = t().toolbar.downloadingPercent(Math.min(100, Math.round((done / total) * 100)));
        } else if (e.event === "Finished") progress = t().toolbar.installing;
      });
      await relaunch();
    } catch (e) {
      progress = null;
      failure = describeFailure("install", e);
      status = "failed";
    }
  }
</script>

<Modal title={tx().title} {onclose} keepOnLeave>
  <p class="muted small">{tx().installed(current || "…")}</p>
  {#if status === "checking"}
    <p>{tx().checking}</p>
  {:else if status === "latest"}
    <p>{tx().latest}</p>
  {:else if status === "available" && update}
    <p>{tx().available} <strong>{update.version}</strong>.</p>
    {#if update.body}<p class="notes small">{update.body}</p>{/if}
    <p class="small">{isPortable ? portableTx().updateHint : tx().installHint}</p>
  {:else if failure}
    <FailureNotice {failure} />
  {/if}
  {#snippet footer()}
    {#if status === "available"}
      <button onclick={onclose} disabled={!!progress}>{tx().later}</button>
      {#if isPortable}
        <button class="primary" onclick={openPortablePage}>{portableTx().openDownload}</button>
      {:else}
        <button class="primary" onclick={install} disabled={!!progress}>{progress ?? tx().update}</button>
      {/if}
    {:else}
      <button class="primary" onclick={onclose}>{t().common.close}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  p { margin: 0.4rem 0; }
  .notes { white-space: pre-wrap; max-height: 12rem; overflow: auto; }
</style>
