<script lang="ts">
  // Řádek na kartě osoby, když jsou si otec a matka pokrevně příbuzní (mají
  // společného předka). Klik otevře Příbuzní a vztahy s cestou mezi rodiči.
  import { invoke } from "@tauri-apps/api/core";
  import { displayName } from "$lib/labels";
  import { yearOf } from "$lib/util";
  import type { PersonRef } from "$lib/types";
  import { tx } from "./texts";

  interface ParentsKinship {
    father_is: string;
    mother_is: string;
    common_ancestors: PersonRef[];
    more: boolean;
  }

  let { father, mother, onopen }: {
    father: PersonRef;
    mother: PersonRef;
    onopen: () => void;
  } = $props();

  let kin = $state<ParentsKinship | null>(null);

  $effect(() => {
    const f = father.id;
    const m = mother.id;
    invoke<ParentsKinship | null>("parents_kinship", { father: f, mother: m })
      .then((k) => {
        if (f === father.id && m === mother.id) kin = k;
      })
      .catch(() => (kin = null));
  });

  const year = (p: PersonRef) => yearOf(p.birth);
  const named = (p: PersonRef) => (year(p) ? `${displayName(p)} (${year(p)})` : displayName(p));
</script>

{#if kin}
  <button class="parents-kin" onclick={onopen} title={tx().title}>
    {tx().line(kin.father_is, kin.mother_is, kin.common_ancestors.map(named), kin.more)}
  </button>
{/if}

<style>
  .parents-kin {
    display: block; width: 100%; text-align: left; margin-top: 0.4rem; padding: 0.3rem 0.5rem;
    border: none; border-radius: 0.35rem; font-size: 0.85rem;
    background: var(--warn-bg); color: var(--warn-ink);
  }
  .parents-kin:hover { text-decoration: underline; }
</style>
