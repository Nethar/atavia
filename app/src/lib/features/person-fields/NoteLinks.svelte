<script lang="ts">
  // Odkazy pod políčkem s poznámkou: adresa v políčku je jen text, tady jde otevřít.
  // Vidět jsou první tři, ostatní se rozbalí, ať karta s mnoha odkazy nenaroste.
  import { untrack } from "svelte";
  import { linksIn } from "$lib/linkify";
  import { openLink } from "./noteLinks";
  import { tx } from "./texts";

  let { text }: { text: string } = $props();

  const SHOWN = 3;
  let settled = $state(untrack(() => text));
  let open = $state(false);
  const links = $derived(linksIn(settled));

  // Při psaní se pod políčkem nic nemění, odkazy se přepočítají až po jeho opuštění. A to
  // o chvilku později: tlačítko pod políčkem, na které se zrovna kliká, by jinak uskočilo.
  $effect(() => {
    const next = text;
    const field = document.activeElement;
    if (!(field instanceof HTMLTextAreaElement) || field.value !== next) {
      settled = next;
      return;
    }
    let timer: ReturnType<typeof setTimeout> | undefined;
    const left = () => (timer = setTimeout(() => (settled = next), 250));
    field.addEventListener("blur", left, { once: true });
    return () => {
      field.removeEventListener("blur", left);
      clearTimeout(timer);
    };
  });
</script>

{#snippet row(link: { label: string; url: string })}
  <a href={link.url} title={link.url} onclick={(e) => { e.preventDefault(); openLink(link.url); }}><span aria-hidden="true">↗</span> {link.label}</a>
{/snippet}

{#if links.length}
  <div class="links" data-note-links>
    {#each links.slice(0, SHOWN) as link (link.url)}{@render row(link)}{/each}
    {#if links.length > SHOWN}
      <!-- details, ne tlačítko: rozbalí se i u uzamčené osoby, kde jsou tlačítka vypnutá -->
      <details bind:open>
        <summary>{open ? tx().lessLinks : tx().moreLinks(links.length - SHOWN)} {open ? "▴" : "▾"}</summary>
        {#if open}{#each links.slice(SHOWN) as link (link.url)}{@render row(link)}{/each}{/if}
      </details>
    {/if}
  </div>
{/if}

<style>
  .links { margin: -0.15rem 0 0.6rem; font-size: 0.85rem; line-height: 1.5; }
  a { display: block; width: fit-content; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--accent); text-decoration: none; }
  a:hover { text-decoration: underline; }
  details { display: flex; flex-direction: column; }
  summary { width: fit-content; list-style: none; cursor: pointer; color: var(--muted); }
  summary::-webkit-details-marker { display: none; }
  summary:hover { color: var(--ink); }
</style>
