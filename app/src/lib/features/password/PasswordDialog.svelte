<script lang="ts">
  // Heslo k rodokmenu: nastavení, změna a zrušení. Rodokmen se šifruje celý
  // (SQLCipher) i se zálohami; zapomenuté heslo nejde obnovit.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "$lib/Modal.svelte";
  import type { UiError } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  interface PasswordState {
    protected: boolean;
    saved: boolean;
  }

  let status = $state<PasswordState | null>(null);
  let current = $state("");
  let next = $state("");
  let repeat = $state("");
  let error = $state("");
  let busy = $state(false);
  let confirmingRemove = $state(false);

  invoke<PasswordState>("password_state")
    .then((s) => (status = s))
    .catch((e) => (error = errorText(e)));

  const tooShort = $derived(next.length > 0 && next.length < 8);

  async function apply(password: string | null) {
    error = "";
    if (password !== null) {
      if (!password) return void (error = tx().empty);
      if (password !== repeat) return void (error = tx().mismatch);
    }
    busy = true;
    try {
      const was = status?.protected ?? false;
      status = await invoke<PasswordState>("set_tree_password", {
        current: was ? current : null,
        password,
      });
      app.notify(password === null ? tx().doneRemoved : was ? tx().doneChanged : tx().doneSet);
      onclose();
    } catch (e) {
      const err = e as UiError;
      error = err.code === "wrong_password" ? tx().wrongCurrent : (err.message ?? String(e));
    } finally {
      busy = false;
      confirmingRemove = false;
    }
  }
</script>

<Modal title={tx().title} {onclose}>
  <div class="password-dialog">
    <p>{tx().intro}</p>
    <p class="warning" role="alert">{tx().warning}</p>
    {#if status}
      <p><strong>{status.protected ? tx().protectedNow : tx().unprotectedNow}</strong></p>
      {#if !status.saved}<p class="muted small">{tx().unsavedNote}</p>{/if}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          apply(next);
        }}
      >
        {#if status.protected}
          <label>
            {tx().current}
            <input type="password" name="current" bind:value={current} autocomplete="current-password" />
          </label>
        {/if}
        <label>
          {tx().newPassword}
          <input type="password" name="new" bind:value={next} autocomplete="new-password" />
        </label>
        <label>
          {tx().repeat}
          <input type="password" name="repeat" bind:value={repeat} autocomplete="new-password" />
        </label>
        {#if tooShort}<p class="muted small">{tx().short}</p>{/if}
        {#if error}<p class="error-text">{error}</p>{/if}
        <div class="actions">
          {#if status.protected}
            <button type="button" disabled={busy} onclick={() => (confirmingRemove = true)}>{tx().remove}</button>
          {/if}
          <button type="submit" class="primary" disabled={busy}>
            {status.protected ? tx().change : tx().set}
          </button>
        </div>
      </form>
      {#if confirmingRemove}
        <div class="confirm">
          <p>{tx().confirmRemove}</p>
          <button onclick={() => (confirmingRemove = false)}>{tx().cancel}</button>
          <button class="primary" disabled={busy} onclick={() => apply(null)}>{tx().remove}</button>
        </div>
      {/if}
    {:else if error}
      <p class="error-text">{error}</p>
    {/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{tx().close}</button>
  {/snippet}
</Modal>

<style>
  .password-dialog { max-width: 30rem; }
  .warning {
    border-left: 4px solid var(--danger);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    padding: 0.5rem 0.75rem;
  }
  form { display: grid; gap: 0.5rem; }
  label { display: grid; gap: 0.2rem; }
  .actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
  .confirm { margin-top: 0.75rem; padding: 0.5rem 0.75rem; border: 1px solid var(--border); }
</style>
