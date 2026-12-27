<script lang="ts">
  import { t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import { canSave, onLeave, treeEpoch } from "$lib/leave";
  import { tx as nameTx } from "$lib/features/tree-name/texts";
  import { treeFile } from "$lib/readOnly.svelte";
  import type { Edited, UiError } from "$lib/types";
  import { errorText } from "$lib/util";

  /** Údaje o rodokmenu: název, autor, vytvořeno, spolupracovali, další údaje. */
  type TreeInfo = { name: string; author: string; created: string; coworkers: string; note: string };

  let {
    version,
    onedited,
    onname,
    onerror,
  }: {
    /** Mění se po každé úpravě (i po Zpět), aby se údaje načetly znovu. */
    version: number;
    onedited: (edited: Edited<unknown>) => void;
    /** Uložený název; prázdný, když ho rodokmen nemá. */
    onname: (name: string) => void;
    onerror: (message: string) => void;
  } = $props();

  const FIELDS: { key: keyof TreeInfo; label: string; multiline?: boolean; placeholder?: string }[] = [
    { key: "name", get label() { return t().dialogs.infoName; }, get placeholder() { return t().dialogs.infoNamePlaceholder; } },
    { key: "author", get label() { return t().dialogs.infoAuthor; } },
    { key: "created", get label() { return t().dialogs.infoCreated; }, get placeholder() { return t().dialogs.infoCreatedPlaceholder; } },
    { key: "coworkers", get label() { return t().dialogs.infoCoworkers; }, multiline: true },
    { key: "note", get label() { return t().dialogs.infoNote; }, multiline: true },
  ];

  let info = $state<TreeInfo | null>(null);
  let draft = $state<TreeInfo | null>(null);
  let saving = $state(false);

  $effect(() => {
    version;
    invoke<TreeInfo>("tree_info")
      .then((i) => {
        info = i;
        onname(i.name);
      })
      .catch((e) => onerror(errorText(e)));
  });

  // Jako okna s úpravami: změna se uloží sama, když uživatel úpravu opustí (tlačítko
  // Hotovo, Esc, Ctrl+Enter, klik mimo údaje, zmizení panelu), jako jeden krok Zpět.
  // Přechod mezi políčky ani psaní neukládá.
  /** Údaje naposledy uložené; jiné údaje ve formuláři = neuložená změna. */
  let savedJson = "";
  const dirty = () => !!draft && JSON.stringify($state.snapshot(draft)) !== savedJson;

  function startEdit() {
    if (!info) return;
    draft = { ...info };
    savedJson = JSON.stringify(draft);
  }

  let finishAfter = false;
  let formEl = $state<HTMLFormElement>();
  /** Rodokmen, jehož údaje panel ukazuje (po výměně rodokmenu se už neukládá). */
  const epoch = treeEpoch();
  async function save(finish = false) {
    if (!draft || !canSave(epoch)) return;
    if (saving) {
      finishAfter ||= finish;
      return;
    }
    if (!dirty()) {
      if (finish) draft = null;
      return;
    }
    saving = true;
    const sent = $state.snapshot(draft);
    try {
      const edited = await trackSave(
        () => ({ title: t().dialogs.treeInfoTitle, lines: [] }),
        () => invoke<Edited<null>>("set_tree_info", { info: sent }),
      );
      savedJson = JSON.stringify(sent);
      onname(sent.name.trim());
      if (finish) draft = null;
      onedited(edited as Edited<unknown>);
    } catch (e) {
      onerror(errorText(e));
    } finally {
      saving = false;
      if (finishAfter) {
        finishAfter = false;
        save(true);
      }
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape" || (e.key === "Enter" && (e.metaKey || e.ctrlKey))) {
      e.preventDefault();
      save(true);
    }
  }

  // před zavřením nebo výměnou rodokmenu a před koncem programu
  const offLeave = onLeave(() => save());

  // rozepsaná změna, když panel zmizí (otevření osoby, zavření rodokmenu …)
  onDestroy(() => {
    offLeave();
    if (dirty() && !saving) save();
  });
</script>

<div class="tree-info">
  <h2>
    {t().dialogs.treeInfoTitle}
    {#if info && !draft && !treeFile.readOnly}<button class="link" onclick={startEdit}>{t().dialogs.edit}</button>{/if}
  </h2>
  {#if draft}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <form
      onsubmit={(e) => {
        e.preventDefault();
        save(true);
      }}
      onkeydown={keydown}
      bind:this={formEl}
      onfocusout={() =>
        setTimeout(() => {
          // kurzor přešel jinam než do dalšího políčka údajů
          if (!formEl?.contains(document.activeElement)) save();
        }, 150)}
    >
      {#each FIELDS as f}
        <label>
          <span>{f.label}</span>
          {#if f.multiline}
            <textarea rows="3" bind:value={draft[f.key]} placeholder={f.placeholder ?? ""}></textarea>
          {:else}
            <input bind:value={draft[f.key]} placeholder={f.placeholder ?? ""} />
          {/if}
        </label>
        {#if f.key === "name"}<p class="small muted name-note">{nameTx().note}</p>{/if}
      {/each}
      <div class="buttons">
        <button type="submit" class="primary">{t().common.done}</button>
      </div>
    </form>
  {:else if info}
    {@const filled = FIELDS.filter((f) => info![f.key].trim())}
    {#if filled.length}
      <table>
        <tbody>
          {#each filled as f}
            <tr>
              <td>{f.label}</td>
              <td><span class="value">{info[f.key]}</span>
                {#if f.key === "name"}<p class="small muted name-note">{nameTx().note}</p>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="small muted">{t().dialogs.infoEmpty}</p>
    {/if}
  {/if}
</div>

<style>
  h2 {
    display: flex;
    align-items: baseline;
    gap: 0.75rem;
  }
  .link {
    font-size: 0.8rem;
    font-weight: normal;
  }
  form {
    display: grid;
    gap: 0.5rem;
    max-width: 36rem;
  }
  label {
    display: grid;
    grid-template-columns: 8rem 1fr;
    gap: 0.5rem;
    align-items: start;
  }
  label span {
    padding-top: 0.3rem;
  }
  textarea {
    resize: vertical;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  .value {
    white-space: pre-wrap;
  }
  .small {
    font-size: 0.85rem;
  }
  .name-note {
    margin: 0.15rem 0 0;
    max-width: 36rem;
  }
  form .name-note {
    margin: 0 0 0 8.5rem;
  }
  .muted {
    opacity: 0.7;
  }
  table td:first-child {
    padding-right: 1rem;
    opacity: 0.7;
    vertical-align: top;
  }
</style>
