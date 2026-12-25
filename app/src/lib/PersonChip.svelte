<script lang="ts">
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import { t } from "$lib/i18n";
  // Odkaz na příbuzného: kliknutím se přejde na jeho kartu.
  import { displayName, lifespan, mediaUrl, secondSurname } from "./labels";
  import { nameMode } from "./nameDisplay.svelte";
  import { personTitle } from "./personTitle";
  import { personClicked } from "./doubleClick";
  import type { PersonRef } from "./types";
  import { focusOf } from "./features/portrait-focus/focus.svelte";
  import { imageStyle } from "./features/portrait-focus/geometry";
  import Silhouette from "./Silhouette.svelte";
  import type { MenuItem } from "./ContextMenu.svelte";
  import { openPersonMenu } from "./personMenu.svelte";
  import { isDirectAncestor, youngDeathAge } from "./features/marks/marks.svelte";
  import { tx as marksTx } from "./features/marks/texts";
  import { cardYears } from "./features/card-edit/prefs.svelte";

  let {
    person,
    onselect,
    note = "",
    mark = "",
    ident = "",
    large = false,
    onremove,
    removeTitle = "Odpojit",
    menuItems,
  }: {
    person: PersonRef;
    onselect: (id: number) => void;
    note?: string;
    /** Upozornění hned za poznámkou („neověřeno“). */
    mark?: string;
    /** ID osoby, ukáže se za daty narození a úmrtí. */
    ident?: string;
    large?: boolean;
    onremove?: () => void;
    removeTitle?: string;
    /** Položky navíc na konci nabídky pravého tlačítka. */
    menuItems?: () => MenuItem[];
  } = $props();
  // zvýraznění (Nastavení › Karta osoby): přímý předek domovské osoby, dítě zemřelé v útlém věku
  const ancestor = $derived(isDirectAncestor(person.id));
  const youngAge = $derived(youngDeathAge(person.id));

  function click(e: MouseEvent) {
    // po kliku se překreslí karta nebo zavře okno: druhý klik dvojkliku nesmí otevřít někoho jiného
    personClicked(e);
    onselect(person.id);
  }
</script>

<span class="wrap" class:large>
<button class="chip {person.sex}" class:large class:ancestor class:young={!!youngAge} class:marked={!!mark} onclick={click} oncontextmenu={(e) => openPersonMenu(e, person.id, menuItems?.())} title={personTitle(person, [note, mark].filter(Boolean).join(" · "), ancestor && marksTx().ancestorTitle, youngAge && marksTx().young(youngAge, person.sex), t().dialogs.goToCard)}>
  {#if large}
    <span class="avatar">
      {#if person.portrait}<img src={mediaUrl(person.portrait)} style={imageStyle(1, focusOf(person))} alt="" use:hoverPreview={mediaUrl(person.portrait)} />{:else}<Silhouette sex={person.sex} />{/if}
    </span>
  {/if}
  <span class="text">
    <span class="name">{displayName(person)}{#if nameMode.birth && secondSurname(person)}{" "}<span class="second">{secondSurname(person)}</span>{/if}{#if youngAge}<span class="age" data-mark="young">{` (${youngAge})`}</span>{/if}</span>
    <!-- data narození a úmrtí lze vypnout (Nastavení › Karta osoby) -->
    {#if (cardYears() && lifespan(person)) || note || mark || ident}
      {@const rest = [cardYears() ? lifespan(person) : "", ident && `${t().list.id} ${ident}`].filter(Boolean).join(" · ")}
      {#if mark}
        <span class="meta marked"><span class="lead">{note}{note ? " · " : ""}<span class="mark">{mark}</span></span>{#if rest}<span>{rest}</span>{/if}</span>
      {:else}
        <span class="meta">{[note, rest].filter(Boolean).join(" · ")}</span>
      {/if}
    {/if}
  </span>
</button>
{#if onremove}
  <button class="remove" title={removeTitle} aria-label={removeTitle} onclick={onremove}>✕</button>
{/if}
</span>

<style>
  .wrap { position: relative; display: inline-flex; min-width: 0; }
  .wrap.large { display: flex; }
  .remove {
    position: absolute; top: -0.45rem; right: -0.45rem; width: 1.2rem; height: 1.2rem; padding: 0;
    border-radius: 50%; font-size: 0.65rem; line-height: 1; display: none;
    background: var(--panel); border: 1px solid var(--border); color: var(--muted); cursor: pointer;
  }
  .wrap:hover .remove { display: block; }
  .remove:hover { color: var(--danger); border-color: var(--danger); }
  .chip {
    display: inline-flex; align-items: center; gap: 0.5rem; text-align: left;
    padding: 0.35rem 0.6rem; border: 1px solid var(--border); border-left: 3px solid var(--unknown);
    border-radius: var(--radius-chip); background: var(--panel); box-shadow: var(--shadow-sm); color: inherit; font: inherit; cursor: pointer;
    min-width: 0;
  }
  .chip:hover { background: color-mix(in srgb, var(--accent) 8%, var(--panel)); border-color: color-mix(in srgb, var(--accent) 40%, var(--border)); }
  .chip.Male { border-left-color: var(--male); }
  .chip.Female { border-left-color: var(--female); }
  .chip.large { width: 100%; padding: 0.5rem 0.7rem; }
  .avatar {
    position: relative;
    flex: none; width: 2.4rem; height: 2.4rem; border-radius: 50%; overflow: hidden;
    background: color-mix(in srgb, var(--muted) 18%, var(--panel)); color: var(--unknown);
  }
  .chip.Male .avatar { color: var(--male); background: color-mix(in srgb, var(--male) 14%, var(--panel)); }
  .chip.Female .avatar { color: var(--female); background: color-mix(in srgb, var(--female) 14%, var(--panel)); }
  .avatar img { width: 100%; height: 100%; object-fit: cover; }
  .text { display: flex; flex-direction: column; min-width: 0; }
  .second { font-weight: 400; font-size: 0.85em; color: var(--muted); }
  .name { font-weight: 500; font-family: var(--font-name); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: 0.8rem; color: var(--muted); }
  /* upozornění zůstane vcelku za „otec“ a roky mohou přejít na druhý řádek; ten se vejde
     do okraje, takže box není vyšší než bez upozornění */
  .chip.large.marked { padding-top: 0.2rem; padding-bottom: 0.2rem; min-height: 3.5rem; }
  .meta.marked { display: flex; flex-wrap: wrap; column-gap: 0.5em; font-size: 0.75rem; }
  .lead { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mark { color: var(--warn-ink); }
  .chip.ancestor { background: color-mix(in srgb, var(--ancestor-mark, #c0392b) 9%, var(--panel)); border-top-color: color-mix(in srgb, var(--ancestor-mark, #c0392b) 45%, var(--border)); border-right-color: color-mix(in srgb, var(--ancestor-mark, #c0392b) 45%, var(--border)); border-bottom-color: color-mix(in srgb, var(--ancestor-mark, #c0392b) 45%, var(--border)); }
  .chip.young { font-size: 0.85em; padding: 0.25rem 0.5rem; color: var(--muted); }
  .chip.young .name { font-weight: 400; }
  .age { font-weight: 400; }
</style>
