<script lang="ts">
  // Poznámka k události: jeden řádek, který roste s textem. Nabízí dřívější texty ze stejného
  // seznamu <datalist> jako jednořádková políčka (víceřádkové pole ho samo nepoužije).
  import { tick } from "svelte";

  let {
    value = $bindable(),
    list = "",
    placeholder = "",
    label = "",
    onfocus,
  }: { value: string; list?: string; placeholder?: string; label?: string; onfocus?: () => void } = $props();

  const LIMIT = 8;
  let field: HTMLTextAreaElement;
  let offers = $state<string[]>([]);
  let active = $state(-1);
  const listId = $props.id();

  function fold(s: string): string {
    return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }

  function suggest() {
    const typed = fold(value.trim());
    const options = (document.getElementById(list) as HTMLDataListElement | null)?.options;
    active = -1;
    // u víceřádkového textu už jde o vlastní poznámku
    if (!typed || !options || value.includes("\n")) {
      offers = [];
      return;
    }
    const found = [...options].map((o) => o.value).filter((v) => fold(v).includes(typed) && v !== value);
    offers = [...found.filter((v) => fold(v).startsWith(typed)), ...found.filter((v) => !fold(v).startsWith(typed))].slice(0, LIMIT);
  }

  async function pick(text: string) {
    value = text;
    offers = [];
    await tick();
    field.focus();
    field.setSelectionRange(text.length, text.length);
    // uložení karty čeká na změnu políčka jako při psaní
    field.dispatchEvent(new Event("input", { bubbles: true }));
    offers = [];
  }

  function onkeydown(e: KeyboardEvent) {
    if (!offers.length || e.isComposing || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    if (e.key === "ArrowDown") active = (active + 1) % offers.length;
    else if (e.key === "ArrowUp") active = active <= 0 ? offers.length - 1 : active - 1;
    else if (e.key === "Enter" && active >= 0) void pick(offers[active]);
    else if (e.key === "Escape") offers = [];
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  /** Výška podle textu, i po změně šířky karty. */
  function grow(node: HTMLTextAreaElement, _text: string) {
    let width = 0;
    const fit = () => {
      node.style.height = "auto";
      node.style.height = `${node.scrollHeight + node.offsetHeight - node.clientHeight}px`;
    };
    const watch = new ResizeObserver(() => {
      if (node.clientWidth === width) return;
      width = node.clientWidth;
      fit();
    });
    watch.observe(node);
    fit();
    return { update: fit, destroy: () => watch.disconnect() };
  }
</script>

<div class="note-field">
  <textarea
    rows="1"
    bind:this={field}
    bind:value
    use:grow={value}
    {placeholder}
    aria-label={label || placeholder}
    aria-autocomplete="list"
    aria-controls={offers.length ? listId : undefined}
    {onfocus}
    oninput={suggest}
    onblur={() => (offers = [])}
    {onkeydown}
  ></textarea>
  {#if offers.length}
    <div class="offers" role="listbox" id={listId}>
      {#each offers as o, n (o)}
        <!-- mousedown: kurzor zůstane v políčku, takže se nabídka nezavře dřív, než se vybere -->
        <div role="option" tabindex="-1" aria-selected={n === active} class:active={n === active} onmousedown={(e) => { e.preventDefault(); void pick(o); }}>{o}</div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .note-field { position: relative; flex: 1; min-width: 0; display: flex; }
  textarea { flex: 1; min-width: 0; box-sizing: border-box; resize: none; max-height: 20rem; overflow-y: auto; }
  .offers {
    position: absolute; z-index: 30; top: 100%; left: 0; right: 0; max-height: 14rem; overflow-y: auto;
    background: var(--panel); border: 1px solid var(--border); border-radius: 0.35rem; box-shadow: 0 4px 14px rgb(0 0 0 / 18%);
  }
  .offers div { padding: 0.3rem 0.5rem; cursor: pointer; overflow-wrap: anywhere; }
  .offers div.active, .offers div:hover { background: color-mix(in srgb, var(--accent) 12%, transparent); }
</style>
