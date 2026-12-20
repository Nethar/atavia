<script lang="ts">
  // Vytvoření dotazníku pro příbuzné: osoba, okruh příbuzných, kdo dotazník posílá.
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import type { FeatureProps } from "../types";
  import { questionnaireHtml, type Questionnaire, type Sender } from "./template";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  type Scope = "family" | "ancestors" | "descendants";
  const SCOPES: Scope[] = ["family", "ancestors", "descendants"];
  const KEY = "questionnaireSender";

  function loadSender(): Sender {
    try {
      const s = JSON.parse(localStorage.getItem(KEY) ?? "{}");
      return { name: String(s.name ?? ""), email: String(s.email ?? "") };
    } catch {
      return { name: "", email: "" };
    }
  }

  const initial = untrack(() => app.selected);
  let person = $state<number | null>(initial);
  let picking = $state(initial === null);
  let scope = $state<Scope>((localStorage.getItem("questionnaireScope") as Scope) || "family");
  const sender = $state<Sender>(loadSender());
  let data = $state<Questionnaire | null>(null);
  let error = $state("");
  let busy = $state(false);
  let done = $state(false);

  const personName = $derived.by(() => {
    const p = app.people.find((x) => x.id === person);
    return p ? `${p.given} ${p.surname}`.trim() : "";
  });

  $effect(() => {
    const id = person;
    const sc = scope;
    data = null;
    if (id === null) return;
    invoke<Questionnaire>("questionnaire_data", { person: id, scope: sc })
      .then((q) => {
        if (person === id && scope === sc) data = q;
      })
      .catch((e) => (error = errorText(e)));
  });

  async function store() {
    if (!data) return;
    error = "";
    localStorage.setItem(KEY, JSON.stringify(sender));
    localStorage.setItem("questionnaireScope", scope);
    // Testy ovládání podstrčí cestu, nativní okno uložení se v nich ovládat nedá.
    const hook = window as unknown as { __questionnaireSave?: string };
    const path =
      hook.__questionnaireSave ??
      (await save({
        defaultPath: `${tx().fileName}-${(personName || "rodokmen").replace(/[\\/:*?"<>|]+/g, "")}.html`,
        filters: [{ name: tx().fileFilter, extensions: ["html"] }],
      }));
    if (!path) return;
    busy = true;
    try {
      await invoke("questionnaire_save", { path, html: questionnaireHtml(data, sender) });
      done = true;
    } catch (e: any) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().title} {onclose}>
  {#if done}
    <p><strong>{tx().saved}</strong></p>
    <p>{tx().savedNext}</p>
  {:else}
    <p class="intro">{tx().intro}</p>
    <div class="row">
      <span class="label">{tx().person}:</span>
      <strong>{personName || "–"}</strong>
      <button class="link" onclick={() => (picking = !picking)}>{tx().change}</button>
    </div>
    {#if picking}
      <PersonPicker people={app.people} bind:selected={person} onpick={() => (picking = false)} />
    {/if}
    {#if person === null}<p class="hint">{tx().noPerson}</p>{/if}

    <fieldset>
      <legend>{tx().scope}</legend>
      {#each SCOPES as s (s)}
        <label class="check"><input type="radio" bind:group={scope} value={s} /> {tx().scopes[s]}</label>
      {/each}
      {#if data}<p class="hint">{tx().count(data.persons.length)}</p>{/if}
    </fieldset>

    <label>{tx().from} <input bind:value={sender.name} autocomplete="name" /></label>
    <p class="hint">{tx().fromHint}</p>
    <label>{tx().email} <input type="email" bind:value={sender.email} autocomplete="email" /></label>
    <p class="hint">{tx().emailHint}</p>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}

  {#snippet footer()}
    {#if done}
      <button class="primary" onclick={onclose}>{tx().close}</button>
    {:else}
      <button class="primary" onclick={store} disabled={!data || busy}>{tx().save}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .intro { margin-top: 0; }
  .row { display: flex; gap: 0.5rem; align-items: baseline; margin-bottom: 0.4rem; }
  .label { color: var(--muted); }
  fieldset { border: 1px solid var(--border); border-radius: 6px; margin: 0.8rem 0; padding: 0.4rem 0.8rem 0.6rem; }
  label { display: flex; flex-direction: column; gap: 0.2rem; margin-top: 0.6rem; }
  label.check { flex-direction: row; align-items: center; gap: 0.4rem; margin-top: 0.3rem; }
  .hint { color: var(--muted); font-size: 0.85rem; margin: 0.2rem 0 0; }
  .error { color: var(--danger, #c33); }
  button.link { background: none; border: none; color: var(--accent); padding: 0; cursor: pointer; text-decoration: underline; }
</style>
