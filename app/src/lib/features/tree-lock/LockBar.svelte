<script lang="ts">
  // Pruh nad zamčeným rodokmenem s tlačítkem Odemknout a okno zámku.
  import type { TreeOverview } from "$lib/types";
  import { errorText } from "$lib/util";
  import LockDialog from "./LockDialog.svelte";
  import { lockDialog, runLock } from "./lock.svelte";
  import { tx } from "./texts";

  let {
    tree,
    onchanged,
    onsavecopy,
    onerror,
  }: {
    tree: TreeOverview;
    /** Rodokmen znovu načtený po změně zámku a zpráva pro uživatele. */
    onchanged: (tree: TreeOverview, message: string) => void;
    /** Uložit kopii bez zámku (zapomenuté heslo). */
    onsavecopy: () => void;
    onerror: (message: string) => void;
  } = $props();

  async function unlock() {
    if (tree.lock.password) {
      lockDialog.mode = "unlock";
      return;
    }
    try {
      const next = await runLock(tree, "unlock");
      if (next) onchanged(next, tx().unlocked);
    } catch (e) {
      onerror(errorText(e));
    }
  }
</script>

{#if tree.lock.locked && !tree.read_only}
  <div class="lock-bar">
    <span>🔒 {tx().bar}</span>
    <button onclick={unlock}>{tx().unlock}</button>
  </div>
{/if}
{#if lockDialog.mode}
  <LockDialog mode={lockDialog.mode} {tree} {onchanged} {onsavecopy} onclose={() => (lockDialog.mode = null)} />
{/if}

<style>
  .lock-bar {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.35rem 0.75rem;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
</style>
