<script lang="ts">
  // Pole data ve formulářích událostí. Datum se píše rukou (okolo, před, mezi …, jako
  // v Ancestry 1); tlačítko vedle otevře kalendář pro přesné datum. Když je v poli
  // kurzor, ukáže se pod ním, jak program datum pochopil, a štítky upřesnění, které
  // text samy přepíšou („1890“ → „okolo 1890“).
  import { invoke } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import DatePicker from "./DatePicker.svelte";
  import { tx } from "./texts";
  import { rowKeys } from "$lib/rowKeys";
  import { markAndJump } from "../unverified/jump";
  import { tx as verifyTx } from "../unverified/texts";
  import type { DateHint, DateKind } from "./types";

  let {
    value = $bindable(""),
    placeholder = "",
    bad = false,
    label = undefined,
    chips = true,
    unverified = $bindable(),
    onfocusout = undefined,
  }: {
    value?: string;
    placeholder?: string;
    /** Popis pole pro čtečky obrazovky (když nestačí placeholder). */
    label?: string;
    /** Štítky upřesnění (okolo, před …); u začátku a konce období se nenabízejí. */
    chips?: boolean;
    /** Událost ještě není ověřená v prameni; bez hodnoty se štítek „neověřené“ nenabízí. */
    unverified?: boolean;
    /** Kurzor opustil pole i jeho kalendář. */
    onfocusout?: () => void;
    /** Datum nedává smysl (kontrola rodokmenu ho zvýrazní). */
    bad?: boolean;
  } = $props();

  let open = $state(false);
  let focused = $state(false);
  let hint = $state<DateHint | null>(null);
  let input: HTMLInputElement;
  let field: HTMLSpanElement;

  const describe = (text: string) => invoke<DateHint>("date_hint", { text });

  /** Text, který už není rozepsaný: s jakým se do pole vstoupilo, nebo po delší pauze v psaní. */
  let settled = $state<string | null>(null);
  /** Naposledy nabídnuté štítky; při psaní zůstanou na místě, i když rozepsanému datu nerozumíme. */
  let lastVariants = $state<DateHint["variants"]>([]);

  $effect(() => {
    if (!focused) return;
    const text = value;
    let current = true;
    describe(text)
      .then((h) => {
        if (!current) return;
        hint = h;
        if (h.variants.length || !text.trim()) lastVariants = h.variants;
      })
      .catch(() => current && (hint = null));
    const timer = setTimeout(() => (settled = text), 2000);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  /** Datum se zdá chybné, ale uživatel ho ještě píše: chyba se zatím neukazuje. */
  const unfinished = $derived(!!hint?.problem && settled !== value);
  const variants = $derived(!chips ? [] : hint?.variants.length ? hint.variants : unfinished ? lastVariants : []);

  function focusIn() {
    if (focused) return;
    focused = true;
    settled = value;
    hint = null;
    lastVariants = [];
  }

  /** Upřesnění, které se při výběru z kalendáře zachová („před“ + vybraný den). */
  const KEEP: DateKind[] = ["about", "before", "after", "estimated", "calculated"];

  async function setText(text: string) {
    value = text;
    await tick();
    input.focus();
    input.setSelectionRange(text.length, text.length);
  }

  /** Kalendář otevřený z klávesnice si vezme kurzor (na vybraný den); myší zůstane, kde je. */
  async function togglePicker(e: MouseEvent) {
    open = !open;
    if (!open || e.detail > 0) return;
    await tick();
    (field.querySelector<HTMLElement>(".picker .day.selected") ?? field.querySelector<HTMLElement>(".picker .day"))?.focus();
  }
  function closePicker() {
    const inside = field.querySelector(".picker")?.contains(document.activeElement);
    open = false;
    if (inside) input.focus();
  }

  /** Zapnutí přesune kurzor do „Co ověřit“ (nabídka pod polem se tím zavře), vypnutí ho nechá v datu. */
  function toggleUnverified() {
    if (unverified) unverified = false;
    else markAndJump(() => (unverified = true));
  }

  async function picked(text: string) {
    open = false;
    const kind = hint?.kind;
    if (kind && KEEP.includes(kind)) {
      const h = await describe(text).catch(() => null);
      text = h?.variants.find((v) => v.kind === kind)?.text || text;
    } else if (kind === "between" && /\s$/.test(value)) {
      // „mezi 1885 a “ + vybraný den = konec rozmezí
      text = value + text;
    }
    await setText(text);
  }

  function focusOut(e: FocusEvent) {
    if (field.contains(e.relatedTarget as Node | null)) return;
    focused = false;
    onfocusout?.();
  }
</script>

<span class="datefield" use:rowKeys bind:this={field} onfocusin={focusIn} onfocusout={focusOut}>
  <input class="date" class:bad {placeholder} aria-label={label} bind:value bind:this={input} />
  <button
    type="button"
    class="date-pick"
    data-side
    tabindex="-1"
    title={tx().pick}
    aria-label={tx().pick}
    aria-expanded={open}
    onclick={togglePicker}
  >
    <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
      <rect x="1.5" y="2.5" width="13" height="12" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" />
      <path d="M1.5 6h13M5 1v3M11 1v3" stroke="currentColor" stroke-width="1.3" />
      <rect x="4" y="8.5" width="2" height="2" fill="currentColor" />
    </svg>
  </button>
  {#if open}
    <DatePicker
      {value}
      onpick={picked}
      onclose={closePicker}
    />
  {/if}
  {#if focused && !open && hint && (variants.length || unverified !== undefined || hint.meaning || (hint.problem && !unfinished))}
    <span class="hint" role="group" aria-label={tx().chips}>
      {#if variants.length || unverified !== undefined}
        <span class="chips">
          {#each variants as v (v.kind)}
            <button
              type="button"
              tabindex="-1"
              disabled={!hint.variants.length}
              class="chip"
              class:on={v.kind === hint.kind}
              onmousedown={(e) => e.preventDefault()}
              onclick={() => setText(v.text)}>{(tx().kind as Record<string, string>)[v.kind]}</button
            >
          {/each}
          {#if unverified !== undefined}
            <!-- samostatný přepínač: jde spojit s každým upřesněním -->
            <button
              type="button"
              tabindex="-1"
              class="chip verify"
              class:on={unverified}
              title={verifyTx().hint}
              aria-pressed={unverified}
              onmousedown={(e) => e.preventDefault()}
              onclick={toggleUnverified}>{verifyTx().mark}</button
            >
          {/if}
        </span>
      {/if}
      {#if unfinished}
        <span class="meaning">…</span>
      {:else if hint.problem}
        <span class="problem">{hint.problem}</span>
      {:else if hint.meaning}
        <span class="meaning"><span class="ok">✓</span> {tx().understood} {hint.meaning}</span>
      {/if}
    </span>
  {/if}
</span>

<style>
  .datefield { position: relative; display: flex; align-items: center; flex: 1; min-width: 0; }
  .datefield input { flex: 1; min-width: 0; width: 100%; }
  .bad { border-color: #d4a72c !important; }
  .date-pick {
    flex: none;
    border: none;
    background: transparent;
    color: var(--muted);
    padding: 0.2rem 0.3rem;
    margin-left: 0.1rem;
    display: inline-flex;
    align-items: center;
  }
  .date-pick:hover { color: var(--accent); }
  .hint {
    position: absolute;
    top: calc(100% + 0.2rem);
    left: 0;
    min-width: 100%;
    width: max-content;
    max-width: 22rem;
    z-index: 40;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius, 6px);
    box-shadow: var(--shadow-sm, 0 4px 16px rgba(0, 0, 0, 0.15));
    padding: 0.4rem 0.5rem;
    font-size: 0.82rem;
  }
  .chips { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .chip {
    border: 1px solid var(--border);
    background: transparent;
    color: inherit;
    border-radius: 999px;
    padding: 0.05rem 0.6rem;
    font-size: 0.8rem;
  }
  .chip:hover { border-color: var(--accent); }
  .chip.on { border-color: var(--accent); color: var(--accent); font-weight: 600; }
  .chip.verify { margin-left: 0.4rem; }
  .chip.verify:first-child { margin-left: 0; }
  .chip.verify.on { background: var(--warn-bg); border-color: var(--warn-ink); color: var(--warn-ink); }
  .meaning { color: var(--muted); }
  .ok { color: var(--ok); }
  .problem { color: var(--danger); }
</style>
