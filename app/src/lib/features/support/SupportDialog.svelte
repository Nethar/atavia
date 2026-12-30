<script lang="ts">
  import { language, t } from "$lib/i18n";
  import { tx } from "./texts";
  // Podpořte Atavii: dobrovolný příspěvek QR platbou na účet autora a kontakt.
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { webPage } from "$lib/webPage";
  import type { FeatureProps } from "../types";
  import { firstRunHint, markShown } from "./reminder";

  let { onclose }: FeatureProps = $props();

  type Currency = "czk" | "eur";
  interface Payment {
    account: string;
    iban: string;
    bic: string | null;
    currency: Currency;
    qrSvg: string;
  }

  // adresa poskládaná až tady, aby ji nesbíraly roboty z kódu na webu
  const email = ["atavia", "nethar.cz"].join("@");
  /** Nabízené částky; null = částku zadá dárce v bance. */
  const AMOUNTS: Record<Currency, (number | null)[]> = {
    czk: [100, 200, 500, 1000, null],
    eur: [5, 10, 20, 50, null],
  };
  const DEFAULT_AMOUNT: Record<Currency, number> = { czk: 200, eur: 10 };

  // v češtině koruny a česká QR Platba, v ostatních jazycích eura a QR kód SEPA
  let currency = $state<Currency>(language() === "cs" ? "czk" : "eur");
  let amount = $state<number | null>(language() === "cs" ? DEFAULT_AMOUNT.czk : DEFAULT_AMOUNT.eur);

  function setCurrency(c: Currency) {
    currency = c;
    amount = DEFAULT_AMOUNT[c];
  }
  let payment = $state<Payment | null>(null);

  // Kolik program používáte: z čísel za celý program (soubor v datové složce).
  interface Usage {
    firstRun: number;
    minutes: number;
    persons: number;
    edits: number;
  }
  let usage = $state<Usage | null>(null);
  const summary = $derived.by(() => {
    if (!usage) return "";
    const months = Math.floor((Date.now() - usage.firstRun) / (30.44 * 24 * 3600 * 1000));
    const hours = Math.round(usage.minutes / 60);
    // údaje, které by vyšly malé, se nezmiňují
    return tx().usage(
      months >= 1 ? months : 0,
      hours >= 2 ? hours : 0,
      usage.persons >= 10 ? usage.persons : 0,
    );
  });

  // okno se ukázalo: další připomenutí až za tři měsíce
  onMount(() => {
    markShown();
    invoke<Usage | null>("support_usage", { firstRunHint: firstRunHint() })
      .then((u) => (usage = u))
      .catch(() => (usage = null));
  });

  $effect(() => {
    const c = currency;
    const a = amount;
    invoke<Payment | null>("support_payment", { currency: c, amount: a })
      .then((p) => (payment = p))
      .catch(() => (payment = null));
  });

  const qrSrc = $derived(payment ? `data:image/svg+xml;utf8,${encodeURIComponent(payment.qrSvg)}` : "");
</script>

<Modal title={tx().title} {onclose}>
  <div class="support">
    {#if summary}<p class="usage">{summary}</p>{/if}
    <p><strong>{tx().question}</strong></p>
    <p>{tx().text}</p>
    <p>{tx().costs}</p>
    <p>{tx().gift}</p>
    {#if payment}
      <div class="pay">
        <div class="qr">
          <img src={qrSrc} alt={tx().qrAlt} width="180" height="180" />
          <span class="muted small">{currency === "czk" ? tx().qrHint : tx().qrHintEur}</span>
        </div>
        <div class="details">
          <div class="amounts" role="group" aria-label={tx().currency}>
            <button class:active={currency === "czk"} aria-pressed={currency === "czk"} onclick={() => setCurrency("czk")}>Kč (CZK)</button>
            <button class:active={currency === "eur"} aria-pressed={currency === "eur"} onclick={() => setCurrency("eur")}>€ (EUR)</button>
          </div>
          <div class="amounts" role="group" aria-label={tx().amount}>
            {#each AMOUNTS[currency] as a (a)}
              <button class:active={amount === a} aria-pressed={amount === a} onclick={() => (amount = a)}>
                {a === null ? tx().anyAmount : currency === "czk" ? tx().czk(a) : tx().eur(a)}
              </button>
            {/each}
          </div>
          <dl>
            <dt>{tx().account}</dt><dd class="mono">{payment.account}</dd>
            <dt>IBAN</dt><dd class="mono">{payment.iban}</dd>
            {#if payment.bic}<dt>BIC (SWIFT)</dt><dd class="mono">{payment.bic}</dd>{/if}
            {#if currency === "eur"}<dt>{tx().beneficiary}</dt><dd>Martin Doležal</dd>{/if}
            <dt>{tx().message}</dt><dd>Atavia 2</dd>
          </dl>
        </div>
      </div>
    {/if}
    <p>{tx().recommend}</p>
    <p>
      {tx().writeTo}
      <button class="link" onclick={() => openUrl(`mailto:${email}?subject=Atavia%202`)}>{email}</button>{tx().thanks}
    </p>
    <p class="muted small">Martin „Nethar“ Doležal</p>
  </div>
  {#snippet footer()}
    <button onclick={() => openUrl(webPage("stazeni.html#testovani"))}>{tx().feedback}</button>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .support { max-width: 36rem; }
  p { margin: 0.5rem 0; }
  .usage { color: var(--muted, inherit); font-style: italic; }
  .pay {
    display: flex; gap: 1rem; align-items: flex-start; margin: 0.75rem 0; padding: 0.75rem;
    border: 1px solid var(--border); border-radius: var(--radius-lg, 8px); background: var(--panel);
  }
  .qr { display: flex; flex-direction: column; align-items: center; gap: 0.3rem; text-align: center; max-width: 180px; }
  .qr img { background: #fff; border-radius: 4px; }
  .details { flex: 1; min-width: 0; }
  .amounts { display: flex; flex-wrap: wrap; gap: 0.3rem; margin-bottom: 0.6rem; }
  .amounts button.active { background: var(--accent); color: var(--accent-ink); border-color: var(--accent); }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 0.2rem 0.6rem; margin: 0; font-size: 0.9rem; }
  dt { color: var(--muted, inherit); opacity: 0.8; }
  dd { margin: 0; overflow-wrap: anywhere; }
  .mono { font-variant-numeric: tabular-nums; user-select: all; }
</style>
