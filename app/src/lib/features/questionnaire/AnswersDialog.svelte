<script lang="ts">
  // Odpovědi z dotazníku: vložení textu e-mailu nebo otevření souboru, přehled
  // navržených změn se zaškrtávátky a zapsání vybraných jedním krokem (jde vrátit).
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  interface ReviewItem {
    key: string;
    person: number | null;
    person_name: string;
    field: string;
    relation: string;
    current: string;
    was: string;
    new: string;
    conflict: boolean;
    blocked: boolean;
  }
  interface Review {
    respondent: string;
    tree: string;
    tree_matches: boolean;
    items: ReviewItem[];
    note: string;
  }
  interface Loaded {
    answers: unknown;
    review: Review;
  }

  let text = $state("");
  let loaded = $state<Loaded | null>(null);
  let chosen = $state<Record<string, boolean>>({});
  let error = $state("");
  let busy = $state(false);

  function show(l: Loaded) {
    loaded = l;
    chosen = Object.fromEntries(l.review.items.map((i) => [i.key, !i.blocked && !i.conflict]));
  }

  async function load(args: { text?: string; path?: string }) {
    error = "";
    try {
      show(await invoke<Loaded>("answers_review", args));
    } catch (e: any) {
      error = errorText(e);
    }
  }

  async function paste() {
    try {
      text = await navigator.clipboard.readText();
      if (text.trim()) await load({ text });
    } catch {
      // schránka nedostupná: text jde vložit do pole ručně
    }
  }

  async function openFile() {
    const hook = window as unknown as { __answersPick?: string };
    const path =
      hook.__answersPick ??
      (await open({ filters: [{ name: tx().answersFilter, extensions: ["txt", "json", "eml"] }] }));
    if (typeof path === "string") await load({ path });
  }

  /** Změny seskupené podle osoby (pořadí jako v odpovědích). */
  const groups = $derived.by(() => {
    const map = new Map<string, ReviewItem[]>();
    for (const i of loaded?.review.items ?? []) {
      const head = i.field === "new_person" ? `${tx().newPerson[i.relation] ?? i.relation} ${tx().ofPerson(i.person_name)}` : i.person_name;
      map.set(head, [...(map.get(head) ?? []), i]);
    }
    return [...map];
  });
  const count = $derived(Object.entries(chosen).filter(([, v]) => v).length);

  function all(on: boolean) {
    for (const i of loaded?.review.items ?? []) if (!i.blocked) chosen[i.key] = on;
  }

  async function apply() {
    if (!loaded) return;
    busy = true;
    error = "";
    try {
      const accepted = Object.entries(chosen).filter(([, v]) => v).map(([k]) => k);
      const edited = await invoke<Edited<number>>("answers_apply", {
        answers: loaded.answers,
        accepted,
        date: new Date().toLocaleDateString(document.documentElement.lang || "cs"),
      });
      app.applyEdited(edited);
      app.notify(tx().applied(edited.value));
      onclose();
    } catch (e: any) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().answersTitle} {onclose} wide>
  {#if !loaded}
    <p class="intro">{tx().answersIntro}</p>
    <textarea bind:value={text} rows="10" placeholder={tx().pastePlaceholder} aria-label={tx().pastePlaceholder}></textarea>
    <div class="tools">
      <button onclick={paste}>{tx().paste}</button>
      <button onclick={openFile}>{tx().openFile}</button>
    </div>
  {:else}
    <p class="who"><strong>{tx().respondent(loaded.review.respondent)}</strong></p>
    {#if !loaded.review.tree_matches}<p class="warn">{tx().otherTree(loaded.review.tree)}</p>{/if}
    {#if loaded.review.note}
      <p class="note"><span class="lbl">{tx().generalNote}:</span> {loaded.review.note}</p>
    {/if}
    {#if loaded.review.items.length === 0}
      <p>{tx().nothing}</p>
    {:else}
      <div class="tools">
        <button class="link" onclick={() => all(true)}>{tx().all}</button>
        <button class="link" onclick={() => all(false)}>{tx().none}</button>
      </div>
      <div class="list">
        {#each groups as [head, items] (head)}
          <section>
            <h3>{head}</h3>
            {#each items as i (i.key)}
              <label class="item" class:blocked={i.blocked} title={i.blocked ? tx().blocked : i.conflict ? tx().conflict : undefined}>
                <input type="checkbox" bind:checked={chosen[i.key]} disabled={i.blocked} />
                <span class="body">
                  {#if i.field === "new_person"}
                    <span class="new">{i.new}</span>
                  {:else}
                    <span class="field">{tx().fields[i.field] ?? i.field}:</span>
                    {#if i.field !== "note"}<span class="old">{i.was || "–"}</span> → {/if}<span class="new">{i.new || "–"}</span>
                    {#if i.conflict}<span class="conflict">⚠ {tx().current}: {i.current || "–"}</span>{/if}
                  {/if}
                  {#if i.blocked}<span class="conflict">{tx().blocked}</span>{/if}
                </span>
              </label>
            {/each}
          </section>
        {/each}
      </div>
      <p class="hint">{tx().sourceHint}</p>
    {/if}
  {/if}
  {#if error}<p class="error">{error}</p>{/if}

  {#snippet footer()}
    {#if !loaded}
      <button class="primary" onclick={() => load({ text })} disabled={!text.trim()}>{tx().read}</button>
    {:else}
      <button onclick={onclose}>{tx().close}</button>
      {#if loaded.review.items.length}
        <button class="primary" onclick={apply} disabled={busy || count === 0}>{tx().apply(count)}</button>
      {/if}
    {/if}
  {/snippet}
</Modal>

<style>
  .intro { margin-top: 0; }
  textarea { width: 100%; font: 0.85rem/1.4 ui-monospace, Menlo, Consolas, monospace; }
  .tools { display: flex; gap: 0.5rem; margin: 0.5rem 0; }
  .list { max-height: 55vh; overflow: auto; border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.3rem 0.8rem; }
  h3 { font-size: 0.95rem; margin: 0.7rem 0 0.3rem; }
  .item { display: flex; gap: 0.5rem; align-items: flex-start; padding: 0.2rem 0; }
  .item.blocked { opacity: 0.6; }
  .body { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .field { color: var(--muted); }
  .old { text-decoration: line-through; color: var(--muted); }
  .new { font-weight: 600; white-space: pre-wrap; }
  .conflict { color: var(--danger, #b33); font-size: 0.85rem; width: 100%; }
  .warn { color: var(--danger, #b33); }
  .lbl, .hint { color: var(--muted); }
  .hint { font-size: 0.85rem; }
  .error { color: var(--danger, #c33); }
  button.link { background: none; border: none; color: var(--accent); padding: 0; cursor: pointer; text-decoration: underline; }
</style>
