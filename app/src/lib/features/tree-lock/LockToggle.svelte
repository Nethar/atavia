<script lang="ts">
  // Přepínač Zamknout rodokmen v Údajích o rodokmenu.
  import type { TreeOverview } from "$lib/types";
  import { errorText } from "$lib/util";
  import { lockDialog, runLock, type LockAction } from "./lock.svelte";
  import { tx } from "./texts";

  let {
    tree,
    onchanged,
    onerror,
  }: {
    tree: TreeOverview;
    onchanged: (tree: TreeOverview, message: string) => void;
    onerror: (message: string) => void;
  } = $props();

  async function run(action: LockAction, message: string) {
    try {
      const next = await runLock(tree, action);
      if (next) onchanged(next, message);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  function toggle() {
    if (!tree.lock.on) lockDialog.mode = "lock";
    else if (tree.lock.locked && tree.lock.password) lockDialog.mode = "remove";
    else run("remove", tx().removed);
  }
</script>

<div class="lock-toggle">
  <label>
    <!-- zaškrtnutí ukazuje skutečný stav, změní se až po dokončení akce -->
    <input
      type="checkbox"
      checked={tree.lock.on}
      disabled={tree.read_only}
      onclick={(e) => {
        e.preventDefault();
        toggle();
      }}
    />
    {tx().toggle}
  </label>
  <p class="small muted">
    {tx().hint}
    {#if tree.lock.on && tree.lock.password}{tx().withPassword}{/if}
  </p>
  {#if tree.lock.on && !tree.lock.locked && !tree.read_only}
    <p class="small">
      {tx().unlockedNow}
      <button onclick={() => run("relock", tx().locked)}>{tx().lockNow}</button>
    </p>
  {/if}
</div>

<style>
  .lock-toggle { margin: 0.9rem 0; }
  p { margin: 0.2rem 0 0 1.6rem; }
  .small { font-size: 0.85rem; }
  .muted { color: var(--muted); }
</style>
