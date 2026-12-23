<script lang="ts">
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { t } from "$lib/i18n";
  // Výběr existující osoby z rodokmenu s hledáním. Dvojklik osobu rovnou potvrdí (`onpick`).
  import { lifespan } from "./labels";
  import type { PersonSummary } from "./types";

  let {
    people,
    exclude = [],
    selected = $bindable(null),
    onpick,
    showId = false,
  }: {
    people: PersonSummary[];
    exclude?: number[];
    selected?: number | null;
    /** Dvojklik na osobu: vybere ji a potvrdí (jako tlačítko pod seznamem). */
    onpick?: (id: number) => void;
    /** Ukázat za daty i ID osoby. */
    showId?: boolean;
  } = $props();

  let query = $state("");

  function fold(s: string): string {
    return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }

  const list = $derived.by(() => {
    const q = fold(query.trim());
    return people
      .filter((p) => !exclude.includes(p.id))
      .filter((p) => !q || fold(`${p.given} ${p.surname} ${p.birth_surname} ${p.birth ?? ""}`).includes(q))
      .slice(0, 200);
  });
</script>

<!-- svelte-ignore a11y_autofocus -->
<input type="search" bind:value={query} placeholder={t().list.searchPlaceholder} autofocus />
<ul>
  {#each list as p (p.id)}
    <li>
      <button
        class:active={selected === p.id}
        onclick={() => (selected = p.id)}
        ondblclick={() => {
          selected = p.id;
          onpick?.(p.id);
        }}
      >
        <span class="sex {p.sex}"></span>
        {[shownSurname(p), p.given].filter(Boolean).join(" ") || t().common.noName}
        <span class="muted">{lifespan(p)}{#if showId && p.ident}{" "}<span class="ident">{lifespan(p) ? "· " : ""}{t().list.id} {p.ident}</span>{/if}</span>
      </button>
    </li>
  {:else}
    <li class="muted">{t().dialogs.noMatch}</li>
  {/each}
</ul>

<style>
  input { width: 100%; box-sizing: border-box; }
  ul { list-style: none; margin: 0.5rem 0 0; padding: 0; height: 18rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  li button {
    width: 100%; text-align: left; border: none; border-radius: 0; background: transparent;
    display: flex; gap: 0.5rem; align-items: center; padding: 0.3rem 0.6rem;
  }
  li button:hover { background: color-mix(in srgb, var(--accent) 8%, transparent); }
  li button.active { background: color-mix(in srgb, var(--accent) 20%, transparent); }
  li.muted { padding: 0.5rem; }
  .muted { color: var(--muted); font-size: 0.85rem; margin-left: auto; }
  .ident { white-space: nowrap; }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); flex: none; }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
</style>
