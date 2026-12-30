<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  import { tx as stx } from "../search/texts";
  import { tx as dtx } from "../duplicates/texts";
  // Kontrola celého rodokmenu (v Ancestry 1 „Kontrola rodokmenu“): seznam rozporů,
  // klik přejde na kartu osoby. Po každé úpravě rodokmenu se seznam sám obnoví.
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, untrack } from "svelte";
  import Panel from "$lib/Panel.svelte";
  import { displayName, lifespan } from "$lib/labels";
  import type { FeatureProps } from "../types";
  import { ISSUE_KINDS, errorText, type NotLivingReport, type TreeIssue } from "../search/api";
  import { announceDeleted } from "$lib/deleted.svelte";
  import type { Edited } from "$lib/types";
  import { LIMITS_CHANGED } from "../check-limits/limits";
  import { checkFile, fileCheck } from "../file-check/state.svelte";
  import { tx as ftx } from "../file-check/texts";
  import { lastCheck, uniqueKeys } from "./state.svelte";

  let { app, onclose }: FeatureProps = $props();
  let busy = $state(false);
  let error = $state("");

  let running = false;
  let again = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(timer));

  /** Kontrola na pozadí; dosavadní seznam zatím zůstává, takže nic neblikne. */
  async function run() {
    if (running) {
      again = true;
      return;
    }
    running = true;
    const path = app.tree?.path;
    const started = performance.now();
    void checkFile();
    try {
      const issues = await invoke<TreeIssue[]>("check_tree");
      // mezitím otevřený jiný rodokmen: jeho kontrola následuje
      if (app.tree?.path === path) {
        lastCheck.issues = issues;
        lastCheck.path = path;
        // poslední upozornění vybraného druhu je vyřešené
        if (!issues.some((i) => i.kind === lastCheck.kind)) lastCheck.kind = "";
        error = "";
      }
    } catch (e) {
      error = errorText(e);
    } finally {
      running = false;
      lastCheck.cost = performance.now() - started;
      if (again) {
        again = false;
        refresh();
      }
    }
  }

  /** Běžný rodokmen se zkontroluje hned; velký, až když se chvíli nic nemění, aby kontrola nebrzdila psaní. */
  function refresh() {
    clearTimeout(timer);
    timer = setTimeout(run, lastCheck.cost < 200 ? 0 : Math.min(lastCheck.cost * 3, 3000));
  }

  $effect(() => {
    void app.version;
    const path = app.tree?.path;
    untrack(() => {
      if (lastCheck.path !== path) lastCheck.issues = null;
      refresh();
    });
  });
  $effect(() => {
    window.addEventListener(LIMITS_CHANGED, refresh);
    return () => window.removeEventListener(LIMITS_CHANGED, refresh);
  });

  const counts = $derived.by(() => {
    const c = new Map<string, number>();
    for (const i of lastCheck.issues ?? []) c.set(i.kind, (c.get(i.kind) ?? 0) + 1);
    return c;
  });
  const shown = $derived((lastCheck.issues ?? []).filter((i) => !lastCheck.kind || i.kind === lastCheck.kind));
  const keys = $derived(uniqueKeys(shown));
  const people = $derived(new Set((lastCheck.issues ?? []).map((i) => i.person.id)).size);

  // „asi už nežije“: odškrtnout „žijící“ jde všem najednou (uzamčené se nemění)
  const living = $derived((lastCheck.issues ?? []).filter((i) => i.kind === "living"));
  const fixable = $derived(living.filter((i) => !i.locked));
  const showFix = $derived(fixable.length > 0 && (!lastCheck.kind || lastCheck.kind === "living"));

  async function markNotLiving() {
    busy = true;
    error = "";
    try {
      const edited = await invoke<Edited<NotLivingReport>>("mark_not_living", { ids: fixable.map((i) => i.person.id) });
      app.applyEdited(edited);
      announceDeleted(tx().livingDone(edited.value.changed), edited, true);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  // přehled zůstává v levém sloupci, vpravo se jen ukáže karta
  function open(id: number) {
    app.go(id);
  }
</script>

<Panel title={tx().title} {onclose}>
  {#if error}
    <p class="error">{error}</p>
  {:else if lastCheck.issues}
    {#if fileCheck.report?.broken.length}
      <div class="fix">
        <span>{ftx().inCheck}</span>
        <button onclick={() => (fileCheck.open = true)}>{ftx().show}</button>
      </div>
    {/if}
    {#if lastCheck.issues.length === 0}
      <p class="ok">{tx().allOk}</p>
    {:else}
      <div class="row">
        <span>{tx().found(lastCheck.issues.length, people)}</span>
        <span class="spacer"></span>
        <select bind:value={lastCheck.kind} aria-label={tx().kindLabel}>
          <option value="">{tx().allKinds}</option>
          {#each ISSUE_KINDS as k (k)}
            {#if counts.get(k)}<option value={k}>{stx().issues[k]} ({counts.get(k)})</option>{/if}
          {/each}
        </select>
      </div>
      {#if showFix}
        <div class="fix">
          <span>
            {tx().livingFound(living.length)}
            {#if living.length > fixable.length}{tx().livingLocked(living.length - fixable.length)}{/if}
          </span>
          <button class="primary" onclick={markNotLiving} disabled={busy}>{tx().livingFix(fixable.length)}</button>
        </div>
      {/if}
      <ul class="issues">
        {#each shown as i, n (keys[n])}
          <li>
            <button onclick={() => open(i.person.id)} title={tx().showCard}>
              <span class="who">
                <span class="sex {i.person.sex}"></span>
                {displayName(i.person)} <span class="muted small">{lifespan(i.person)}</span>
              </span>
              <span class="msg"><span class="kind small">{stx().issues[i.kind]}</span> {i.message}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="more">
      <span>{tx().duplicatesHint}</span>
      <button onclick={() => app.openFeature("duplicates")}>{dtx().title}…</button>
    </div>
    <p class="muted small">{tx().hint}</p>
  {:else}
    <p class="muted">{tx().checking}</p>
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Panel>

<style>
  .row { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.5rem; }
  .spacer { flex: 1; }
  .fix {
    display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; margin-bottom: 0.5rem; padding: 0.5rem 0.6rem;
    border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent); border-radius: 0.4rem;
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .fix button { flex: none; max-width: 50%; }
  .more { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; margin-top: 0.75rem; padding-top: 0.6rem; border-top: 1px solid var(--border); font-size: 0.9rem; }
  .more button { flex: none; }
  .issues { list-style: none; margin: 0; padding: 0; max-height: 26rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  .issues button {
    width: 100%; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.4rem 0.6rem;
    display: flex; flex-direction: column; gap: 0.1rem;
  }
  .issues li + li button { border-top: 1px solid var(--border); }
  .issues button:hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .who { display: flex; align-items: center; gap: 0.4rem; font-weight: 600; }
  .msg { font-size: 0.9rem; }
  .kind { display: inline-block; padding: 0 0.35rem; margin-right: 0.3rem; border-radius: 0.3rem; background: var(--warn-bg); color: var(--warn-ink); }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .muted { color: var(--muted); font-weight: normal; }
  .small { font-size: 0.8rem; }
  .ok { color: var(--ok); }
  .error { color: var(--danger); }
</style>
