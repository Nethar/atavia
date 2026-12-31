<script lang="ts">
  // Oddíl Připnuté nad seznamem osob. Se seznamem se neposouvá, aby byl pořád po ruce;
  // delší má vlastní posuvník. Osoby zůstávají i na svém místě v seznamu.
  import Icon from "$lib/Icon.svelte";
  import { kinStyle, kinTitle, type kinOf } from "$lib/features/highlight/kin.svelte";
  import { lifespan, secondSurname } from "$lib/labels";
  import { personDrag } from "$lib/personDrag";
  import { openPersonMenu } from "$lib/personMenu.svelte";
  import type { PersonSummary } from "$lib/types";
  import { tx } from "./texts";

  let {
    people,
    selected,
    kin,
    compact,
    fullName,
    onselect,
  }: {
    people: PersonSummary[];
    selected: number | null;
    kin: ReturnType<typeof kinOf>;
    compact: boolean;
    fullName: (p: PersonSummary) => string;
    onselect: (id: number) => void;
  } = $props();
</script>

<section class:compact aria-label={tx().title} data-pinned>
  <div class="head"><Icon name="pin" size={14} /><span>{tx().heading}</span><span class="count">{people.length}</span></div>
  <ul>
    {#each people as p (p.id)}
      <li>
        <button data-id={p.id} class:active={p.id === selected} style={kinStyle(kin, p.id)} title={kinTitle(kin, p.id)} onclick={() => onselect(p.id)} oncontextmenu={(e) => openPersonMenu(e, p.id)} use:personDrag={p.id}>
          <span class="sex {p.sex}"></span>
          <span class="name">{fullName(p)}{#if secondSurname(p)}{" "}<span class="muted">{secondSurname(p)}</span>{/if}</span>
          <span class="dates muted">{lifespan(p)}</span>
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  /* v nízkém okně nesmí oddíl vytlačit seznam osob */
  section { flex: none; display: flex; flex-direction: column; max-height: 35%; margin-bottom: 0.2rem; border-block: 1px solid var(--border); background: var(--panel-2); }
  .head {
    flex: none; display: flex; align-items: center; gap: 0.35rem; padding: 0.4rem 1rem 0.15rem;
    font-size: 0.85rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.02em;
  }
  .count { margin-left: auto; color: var(--muted); font-weight: 600; }
  ul { list-style: none; margin: 0; padding: 0 0.4rem 0.3rem; overflow-y: auto; }
  button {
    width: 100%; margin: 1px 0; padding: 0.35rem 0.6rem; border: none; border-radius: var(--radius); background: transparent; text-align: left;
    display: grid; grid-template-columns: 0.6rem minmax(0, 1fr); column-gap: 0.5rem;
  }
  button:hover { background: var(--hover); }
  button.active { background: var(--selected); box-shadow: inset 3px 0 0 var(--accent); }
  .sex { width: 0.5rem; height: 0.5rem; margin-top: 0.35rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .name { font-family: var(--font-name); }
  .muted { color: var(--muted); font-size: 0.85rem; }
  .dates { grid-column: 2; }
  .compact button { grid-template-columns: 0.6rem minmax(0, 1fr) auto; align-items: baseline; margin: 0; padding: 0.1rem 0.5rem; }
  .compact .sex { align-self: center; margin-top: 0; }
  .compact .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .compact .dates { grid-column: 3; max-width: 12rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
