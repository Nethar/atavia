<script lang="ts">
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { t } from "$lib/i18n";
  // Výběr existující osoby z rodokmenu s hledáním. Dvojklik osobu rovnou potvrdí (`onpick`).
  // Seznam má vždy všechny osoby, u velkého rodokmenu se kreslí jen viditelné řádky.
  import { focusList, listKeys } from "./features/person-fields/listKeys";
  import { lifespan } from "./labels";
  import { matches, searchWords } from "./peopleList";
  import { VirtualRows } from "./virtualRows.svelte";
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
  let listEl = $state<HTMLElement | null>(null);

  const rows = $derived.by(() => {
    const words = searchWords(query);
    const skip = new Set(exclude);
    return people.filter((p) => !skip.has(p.id) && matches(p, words)).map((p) => ({ person: p, key: `p${p.id}` }));
  });
  const virt = new VirtualRows(() => rows, () => false);
  const name = (p: PersonSummary) => [shownSurname(p), p.given].filter(Boolean).join(" ") || t().common.noName;
  const items = () => rows.map(({ person }) => ({ id: person.id, name: name(person) }));

  /** Po změně hledání začíná seznam znovu nahoře. */
  function toTop() {
    listEl?.scrollTo({ top: 0 });
    virt.scrollTop = 0;
  }
</script>

<!-- svelte-ignore a11y_autofocus -->
<input
  type="search"
  bind:value={query}
  placeholder={t().list.searchPlaceholder}
  autofocus
  oninput={toTop}
  onkeydown={(e) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      focusList(listEl);
    }
  }}
/>
<ul
  bind:this={listEl}
  use:virt.attach
  use:listKeys={{
    select: (id) => (selected = id),
    items: virt.offsets ? items : undefined,
    selected: () => selected,
    reveal: (id) => virt.reveal(listEl, `p${id}`),
  }}
>
  {#if virt.range.top}<li class="spacer" aria-hidden="true" style:height="{virt.range.top}px"></li>{/if}
  {#each virt.visible as { person: p, key } (key)}
    <li use:virt.measure={key}>
      <button
        data-id={p.id}
        data-name={name(p)}
        class:active={selected === p.id}
        onclick={() => (selected = p.id)}
        ondblclick={() => {
          selected = p.id;
          onpick?.(p.id);
        }}
      >
        <span class="sex {p.sex}"></span>
        {name(p)}
        <span class="muted">{lifespan(p)}{#if showId && p.ident}{" "}<span class="ident">{lifespan(p) ? "· " : ""}{t().list.id} {p.ident}</span>{/if}</span>
      </button>
    </li>
  {:else}
    <li class="muted">{t().dialogs.noMatch}</li>
  {/each}
  {#if virt.range.bottom}<li class="spacer" aria-hidden="true" style:height="{virt.range.bottom}px"></li>{/if}
</ul>

<style>
  input { width: 100%; box-sizing: border-box; }
  ul { list-style: none; margin: 0.5rem 0 0; padding: 0; height: 18rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  li button {
    margin: 0; width: 100%; text-align: left; border: none; border-radius: 0; background: transparent;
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
