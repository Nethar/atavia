<script lang="ts">
  // Uvítání při prvním spuštění: poděkování, jak začít, starší rodokmeny a kontakt pro zpětnou vazbu.
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/Modal.svelte";
  import { openHelp } from "../help/help";
  import { tx } from "./texts";
  import { isPortable } from "../portable/portable";

  let { onclose }: { onclose: () => void } = $props();

  // adresa poskládaná až tady, aby ji nesbíraly roboty z kódu na webu
  const email = ["atavia", "nethar.cz"].join("@");
  const ANCESTRY1 = "https://atavia.nethar.cz/ancestry1.html";
</script>

<Modal title={tx().title} {onclose}>
  <div class="welcome">
    <img src="/favicon.svg" alt="" width="56" height="56" />
    <div>
      <p><strong>{tx().thanks}</strong></p>
      <p>{tx().intro}</p>
      <p>{tx().copy}</p>
      <p>
        {tx().feedback}
        <button class="link" onclick={() => openUrl(`mailto:${email}`).catch(() => null)}>{email}</button>.
      </p>
      <p>{#if !isPortable}{tx().backups}{" "}{tx().updates}{:else}{tx().updates}{/if}</p>
      <p>
        <button class="link" onclick={() => openHelp("")}>{tx().help}</button>
        ·
        <button class="link" onclick={() => openUrl(ANCESTRY1).catch(() => null)}>{tx().ancestry1}</button>
      </p>
      <p class="sign">{tx().wish}<br />{tx().sign}</p>
    </div>
  </div>
  {#snippet footer()}
    <button class="primary" onclick={onclose}>{tx().start}</button>
  {/snippet}
</Modal>

<style>
  .welcome { display: flex; gap: 1rem; align-items: flex-start; max-width: 34rem; }
  p { margin: 0.45rem 0; }
  .sign { margin-top: 0.9rem; font-style: italic; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font: inherit; text-decoration: underline; cursor: pointer; }
  .link:hover { background: transparent; }
</style>
