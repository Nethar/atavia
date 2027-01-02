<script lang="ts">
  // Vytvoření dotazníku pro příbuzné: osoba, okruh příbuzných, kdo dotazník posílá;
  // vedle voleb stránka, jak ji příbuzný uvidí.
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import PreviewSplit from "../print-preview/PreviewSplit.svelte";
  import type { FeatureProps } from "../types";
  import { questionnaireHtml, questionnairePreview, type Questionnaire, type Sender } from "./template";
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
  /** Stránka v náhledu; při změně osoby nebo okruhu tu předchozí zůstane, dokud není nová. */
  let page = $state("");
  let frame = $state<HTMLIFrameElement | null>(null);

  const personName = $derived.by(() => {
    const p = app.people.find((x) => x.id === person);
    return p ? `${p.given} ${p.surname}`.trim() : "";
  });

  $effect(() => {
    const id = person;
    const sc = scope;
    data = null;
    error = "";
    if (id === null) return;
    invoke<Questionnaire>("questionnaire_data", { person: id, scope: sc })
      .then((q) => {
        if (person !== id || scope !== sc) return;
        data = q;
        page = questionnairePreview(q, $state.snapshot(sender));
      })
      .catch((e) => {
        if (person !== id || scope !== sc) return;
        page = "";
        error = errorText(e);
      });
  });

  /** Promítne do náhledu jméno a e-mail. */
  function refresh() {
    if (data) frame?.contentWindow?.postMessage(questionnaireHtml(data, $state.snapshot(sender)), "*");
  }
  $effect(() => {
    void [sender.name, sender.email];
    const timer = setTimeout(refresh, 150);
    return () => clearTimeout(timer);
  });

  // Esc zmáčknutý v náhledu se do programu sám nedostane.
  function message(e: MessageEvent) {
    if (e.data === "questionnaire-escape" && frame && e.source === frame.contentWindow) onclose();
  }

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

<svelte:window onmessage={message} />

<Modal title={tx().title} {onclose} huge={!done}>
  {#if done}
    <p><strong>{tx().saved}</strong></p>
    <p>{tx().savedNext}</p>
  {:else}
    <PreviewSplit>
      <p class="intro">{tx().intro}</p>
      <div class="row">
        <span class="label">{tx().person}:</span>
        <strong>{personName || "–"}</strong>
        <button class="link" onclick={() => (picking = !picking)}>{tx().change}</button>
      </div>
      {#if picking}
        <PersonPicker people={app.people} bind:selected={person} onpick={() => (picking = false)} />
      {/if}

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
      {#if error}<p class="error">{error}</p>{/if}
      {#snippet preview()}
        <div class="preview">
          <p aria-hidden="true">{tx().preview}</p>
          {#if person !== null && page}
            <iframe bind:this={frame} srcdoc={page} sandbox="allow-scripts" title={tx().preview} onload={refresh}></iframe>
          {:else}
            <div class="empty">{#if person === null}{tx().noPerson}{/if}</div>
          {/if}
        </div>
      {/snippet}
    </PreviewSplit>
  {/if}

  {#snippet footer()}
    {#if done}
      <button class="primary" onclick={onclose}>{tx().close}</button>
    {:else}
      <button class="primary" onclick={store} disabled={!data || busy}>{tx().save}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .intro { margin: 0; }
  .row { display: flex; gap: 0.5rem; align-items: baseline; }
  .label { color: var(--muted); }
  fieldset { border: 1px solid var(--border); border-radius: 6px; margin: 0; padding: 0.4rem 0.8rem 0.6rem; }
  label { display: flex; flex-direction: column; gap: 0.2rem; }
  label.check { flex-direction: row; align-items: center; gap: 0.4rem; margin-top: 0.3rem; }
  .hint { color: var(--muted); font-size: 0.85rem; margin: -0.5rem 0 0; }
  fieldset .hint { margin-top: 0.3rem; }
  .preview { height: 100%; display: flex; flex-direction: column; gap: 0.5rem; }
  .preview p { margin: 0; color: var(--muted); font-size: 0.9rem; }
  iframe, .empty { flex: 1; min-height: 0; width: 100%; box-sizing: border-box; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); }
  .empty { display: grid; place-items: center; color: var(--muted); font-size: 0.9rem; }
  .error { color: var(--danger, #c33); }
  button.link { background: none; border: none; color: var(--accent); padding: 0; cursor: pointer; text-decoration: underline; }
</style>
