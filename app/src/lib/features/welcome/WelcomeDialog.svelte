<script lang="ts">
  // Uvítání při prvním spuštění: nejdřív výběr jazyka, pak poděkování, jak začít, starší rodokmeny a kontakt pro zpětnou vazbu.
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/Modal.svelte";
  import { LANGUAGES, language } from "$lib/i18n";
  import { webPage } from "$lib/webPage";
  import { openHelp } from "../help/help";
  import { tx } from "./texts";
  import { isPortable } from "../portable/portable";
  import { tryLanguage } from "./welcome";

  let { askLanguage, onclose }: { askLanguage: boolean; onclose: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let choosing = $state(askLanguage);

  /** Uloží vybraný jazyk a pokračuje uvítáním; zavřením okna platí jazyk, který je vidět. */
  async function confirm() {
    await tryLanguage(language(), true);
    choosing = false;
  }
  async function close() {
    if (choosing) await tryLanguage(language(), true);
    onclose();
  }

  // adresa poskládaná až tady, aby ji nesbíraly roboty z kódu na webu
  const email = ["atavia", "nethar.cz"].join("@");
</script>

<Modal title={choosing ? tx().chooseLanguage : tx().title} onclose={close}>
  {#if choosing}
    <div class="choose">
      <img src="/favicon.svg" alt="" width="56" height="56" />
      <div class="languages" role="radiogroup" aria-label={tx().chooseLanguage}>
        {#each LANGUAGES as l (l.code)}
          <label class:on={language() === l.code} lang={l.code}>
            <input type="radio" name="welcome-language" value={l.code} checked={language() === l.code} onchange={() => tryLanguage(l.code)} />
            {l.name}
          </label>
        {/each}
      </div>
      <p class="hint">{tx().languageLater}</p>
    </div>
  {:else}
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
        <button class="link" onclick={() => openUrl(webPage("ancestry1.html")).catch(() => null)}>{tx().ancestry1}</button>
      </p>
      <p class="sign">{tx().wish}<br />{tx().sign}</p>
    </div>
  </div>
  {/if}
  {#snippet footer()}
    {#if choosing}<button class="primary" onclick={confirm}>{tx().next}</button>
    {:else}<button class="primary" onclick={close}>{tx().start}</button>{/if}
  {/snippet}
</Modal>

<style>
  .choose { display: grid; justify-items: center; gap: 1rem; width: min(30rem, 100%); margin: 0 auto; padding: 0.5rem 0; }
  .languages { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.6rem; width: 100%; }
  .languages label { display: flex; align-items: center; gap: 0.6rem; padding: 0.75rem 1rem; border: 1.5px solid var(--border); border-radius: 10px; font-size: 1.1rem; cursor: pointer; }
  .languages label:hover { border-color: var(--accent); }
  .languages label.on { border-color: var(--accent); background: var(--selected); font-weight: 600; }
  .languages label:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
  .hint { color: var(--muted); font-size: 0.9rem; }
  .welcome { display: flex; gap: 1rem; align-items: flex-start; max-width: 34rem; }
  p { margin: 0.45rem 0; }
  .sign { margin-top: 0.9rem; font-style: italic; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font: inherit; text-decoration: underline; cursor: pointer; }
  .link:hover { background: transparent; }
</style>
