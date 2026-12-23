<script lang="ts">
  // Okno zámku: zamknutí (heslo je nepovinné), odemknutí do zavření a vypnutí heslem.
  import Modal from "$lib/Modal.svelte";
  import type { TreeOverview, UiError } from "$lib/types";
  import { errorText } from "$lib/util";
  import { runLock } from "./lock.svelte";
  import { tx } from "./texts";

  let {
    mode,
    tree,
    onchanged,
    onsavecopy,
    onclose,
  }: {
    mode: "lock" | "unlock" | "remove";
    tree: TreeOverview;
    onchanged: (tree: TreeOverview, message: string) => void;
    onsavecopy: () => void;
    onclose: () => void;
  } = $props();

  let password = $state("");
  let repeat = $state("");
  let error = $state("");
  let busy = $state(false);

  const title = $derived({ lock: tx().toggle, unlock: tx().unlockTitle, remove: tx().removeTitle }[mode]);
  const button = $derived({ lock: tx().lock, unlock: tx().unlock, remove: tx().remove }[mode]);

  async function submit() {
    if (busy) return;
    error = "";
    if (mode === "lock" && password !== repeat) return void (error = tx().mismatch);
    busy = true;
    try {
      const done = { lock: tx().locked, unlock: tx().unlocked, remove: tx().removed }[mode];
      const next = await runLock(tree, mode, password || null);
      if (next) onchanged(next, done);
      onclose();
    } catch (e) {
      error = (e as UiError).code === "wrong_password" ? tx().wrong : errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<!-- před zamčením se uloží rozepsané úpravy, a to okna zavírá; tohle se zavře samo -->
<Modal {title} {onclose} keepOnLeave={busy}>
  <form
    id="lock-form"
    onsubmit={(e) => {
      e.preventDefault();
      submit();
    }}
  >
    {#if mode === "lock"}
      <p>{tx().intro}</p>
      <p class="note">{tx().warning}</p>
      <p class="small muted">{tx().encryptHint}</p>
      <label>
        {tx().password}
        <!-- svelte-ignore a11y_autofocus -->
        <input type="password" name="lock-new" bind:value={password} autocomplete="new-password" autofocus />
      </label>
      {#if password}
        <label>
          {tx().repeat}
          <input type="password" name="lock-repeat" bind:value={repeat} autocomplete="new-password" />
        </label>
      {/if}
    {:else}
      <p>{mode === "unlock" ? tx().unlockText : tx().removeText}</p>
      <label>
        {tx().enter}
        <!-- svelte-ignore a11y_autofocus -->
        <input type="password" name="lock-password" bind:value={password} autocomplete="off" autofocus />
      </label>
    {/if}
    {#if error}<p class="error-text" role="alert">{error}</p>{/if}
  </form>
  {#if mode !== "lock"}
    <details>
      <summary>{tx().forgot}</summary>
      <p class="small">{tx().forgotText}</p>
      <button
        onclick={() => {
          onclose();
          onsavecopy();
        }}>{tx().forgotSave}</button>
    </details>
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{tx().cancel}</button>
    <button type="submit" form="lock-form" class="primary" disabled={busy}>{button}</button>
  {/snippet}
</Modal>

<style>
  form { display: grid; gap: 0.5rem; max-width: 30rem; }
  form p { margin: 0; }
  label { display: grid; gap: 0.2rem; }
  .note { border-left: 4px solid var(--accent); padding: 0.3rem 0.75rem; }
  .small { font-size: 0.85rem; }
  .muted { color: var(--muted); }
  .error-text { color: var(--danger); }
  details { margin-top: 0.9rem; max-width: 30rem; }
  summary { cursor: pointer; }
</style>
