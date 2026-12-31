<script lang="ts">
  // Kde hledat osobu online: archiv s digitalizovanými matrikami pro každé
  // místo narození, sňatku a úmrtí a odkazy s vyplněným jménem a roky na rodopisné servery. Nic se
  // neodesílá samo, odkaz se jen otevře v prohlížeči.
  import { t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/Modal.svelte";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";
  import { yearRange, type OnlineSearch, type RegisterEvent, type RegisterPlace } from "./types";
  import { eventLabel } from "$lib/labels";
  import { errorText } from "$lib/util";

  let { app, onclose }: FeatureProps = $props();

  let data = $state<OnlineSearch | null>(null);
  let error = $state("");

  $effect(() => {
    const person = app.selected;
    void app.version;
    if (person === null) {
      data = null;
      return;
    }
    invoke<OnlineSearch | null>("online_search", { person })
      .then((d) => (data = d))
      .catch((e) => (error = errorText(e)));
  });

  const range = $derived(data ? yearRange(data) : null);
  const name = $derived(data ? `${data.given} ${data.birth_surname || data.surname}`.trim() : "");
  // jediné místo s narozením nadpis nepotřebuje, je v prvním řádku okna
  const headings = $derived(
    !!data && (data.registers.length > 1 || !data.registers[0]?.events.some((e) => e.kind === "birth")),
  );
  const anyArchive = $derived(!!data?.registers.some((r) => r.archive?.url && (r.country === "CZ" || r.country === "SK")));

  const area = (r: RegisterPlace) => [r.district, r.region].filter(Boolean).join(", ");

  /** Nadpis místa: „Úmrtí – Jesenec“, víc událostí „Sňatek · Úmrtí – Jesenec“. */
  function heading(r: RegisterPlace) {
    const kinds = [...new Set(r.events.map((e) => eventLabel(e.kind)))];
    return `${kinds.join(" · ")} – ${r.municipality || r.place}`;
  }

  /** Co v knihách hledat; samotné narození bez roku není třeba připomínat. */
  function records(r: RegisterPlace) {
    if (r.events.length === 1 && r.events[0].kind === "birth" && !r.events[0].years) return [];
    return [...new Set(r.events.map((e) => tx().records[e.kind](e.years)))];
  }

  // na Slovensku vedou zápisy od 1. 10. 1895 státní matriky; rok 1895 může být v obou
  const CIVIL = 1895;
  const beforeCivil = (e: RegisterEvent) => !e.years || e.years[0] <= CIVIL;
  const inCivil = (e: RegisterEvent) => !!e.years && e.years[1] >= CIVIL;
  const slovakRegisters = $derived(data?.links.find((l) => l.id === "familysearch-sk")?.url ?? "");

  // polské úřady předávají narození archivům po 100 letech, sňatky a úmrtí po 80
  const atOffice = (e: RegisterEvent) => !!e.years && e.years[1] >= new Date().getFullYear() - (e.kind === "birth" ? 100 : 80);

  // Rakousko zavedlo matriční úřady 1. 1. 1939, Prusko 1. 10. 1874 a celé Německo 1. 1. 1876
  const until = (year: number) => (e: RegisterEvent) => !e.years || e.years[0] <= year;
  const since = (year: number) => (e: RegisterEvent) => !!e.years && e.years[1] >= year;
  const catholic = (r: RegisterPlace) => r.portals.filter((p) => p.id.startsWith("matricula-"));

  function open(url: string) {
    openUrl(url).catch((e) => (error = String(e)));
  }

  const siteLabel = (id: string) => (tx().sites as Record<string, { name: string; about: string }>)[id];
</script>

{#snippet portals(r: RegisterPlace)}
  <div class="buttons">
    {#each r.portals as p (p.id)}
      <button class="primary" onclick={() => open(p.url)}>{p.name}</button>
    {/each}
  </div>
{/snippet}

<Modal title={tx().title} {onclose}>
  <div class="online">
    {#if !data}
      <p class="muted">{tx().noPerson}</p>
    {:else}
      <p class="who">
        <strong>{name || tx().noName}</strong>{#if range}, {tx().born(range[0], range[1])}{/if}{#if data.place}, {data.place}{/if}
      </p>

      <section>
        <h4>{tx().registers}</h4>
        {#each data.registers as r, i (i)}
          <div class="place">
            {#if headings}<h5>{heading(r)}</h5>{/if}
            {#if r.country === "SK"}
              {@const church = r.events.filter(beforeCivil)}
              {#if church.length}
                <p>{tx().slovakia(r.municipality, records({ ...r, events: church }))}</p>
                {#if slovakRegisters}<button class="primary" onclick={() => open(slovakRegisters)}>{tx().openRegisters}</button>{/if}
              {/if}
              {#if r.events.some(inCivil)}<p>{tx().slovakiaCivil(r.municipality, r.archive?.name ?? "")}</p>{/if}
            {:else if r.country === "PL"}
              {@const found = records(r)}
              <p>{tx().poland(r.municipality, area(r))}{#if r.partition}{" "}{tx().partitions[r.partition]}{/if}</p>
              {#if found.length}<p class="hint">{tx().polandRecords(found)}</p>{/if}
              {#if r.events.some(atOffice)}<p class="hint">{tx().polandOffice}</p>{/if}
              <div class="buttons">
                {#each r.events as e, n (n)}
                  {#if e.index_url}
                    {@const url = e.index_url}
                    <button class="primary" onclick={() => open(url)}>{tx().geneteka(eventLabel(e.kind).toLowerCase())}</button>
                  {/if}
                {/each}
                {#if r.archive}{@const url = r.archive.url}<button onclick={() => open(url)}>{tx().polishScans}</button>{/if}
              </div>
              <p class="muted small">{tx().genetekaHint}</p>
            {:else if r.country === "AT"}
              {@const burgenland = r.region === "Burgenland"}
              {@const church = r.events.filter(until(1938))}
              {#if church.length}
                {@const found = records({ ...r, events: church })}
                <p>{burgenland ? tx().burgenland(r.municipality) : tx().austria(r.municipality, area(r))}</p>
                {#if found.length}<p class="hint">{tx().polandRecords(found)}</p>{/if}
                {@render portals(r)}
                {#if r.portals.length > 1 && !burgenland}<p class="muted small">{tx().dioceses}</p>{/if}
                {#if !burgenland}<p class="muted small">{tx().austriaProtestant}</p>{/if}
              {/if}
              {#if burgenland && r.events.some(since(1895))}<p class="hint">{tx().burgenlandCivil}</p>{/if}
              {#if r.events.some(since(1938))}<p class="hint">{tx().austriaCivil}</p>{/if}
            {:else if r.country === "DE"}
              {@const found = records(r)}
              <p>{tx().germany(r.municipality, area(r), catholic(r).length > 0)}</p>
              {#if found.length}<p class="hint">{tx().polandRecords(found)}</p>{/if}
              {@render portals(r)}
              {#if catholic(r).length > 1}<p class="muted small">{tx().dioceses}</p>{/if}
              {#if r.events.some(since(1874))}<p class="hint">{tx().germanyCivil}</p>{/if}
            {:else if r.archive}
              {@const url = r.archive.url}
              <p>{tx().archiveFor(r.municipality, area(r))}</p>
              <p class="archive"><strong>{r.archive.name}</strong></p>
              <p class="hint">{tx().archiveHint(r.municipality, records(r))}</p>
              <button class="primary" onclick={() => open(url)}>{tx().openRegisters}</button>
            {:else}
              <p class="muted">{tx().unknownPlace(r.place)}</p>
            {/if}
          </div>
        {:else}
          <p class="muted">{tx().noPlace}</p>
        {/each}
        {#if anyArchive}
          <p class="muted small">{tx().viewingFree} {tx().borderHint}</p>
        {/if}
      </section>

      {#if data.links.length}
        <section>
          <h4>{tx().sitesHeading}</h4>
          <ul>
            {#each data.links as link (link.id)}
              {@const label = siteLabel(link.id)}
              {#if label}
                <li>
                  <button class="link" onclick={() => open(link.url)}>{label.name}</button>
                  <span class="muted">{label.about}</span>
                </li>
              {/if}
            {/each}
          </ul>
          <p class="muted small">{tx().privacy}</p>
        </section>
      {/if}
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .online { display: flex; flex-direction: column; gap: 0.75rem; max-width: 36rem; }
  section { display: flex; flex-direction: column; gap: 0.35rem; align-items: flex-start; }
  h4 { margin: 0.25rem 0 0; font-size: 0.95rem; }
  .place { display: flex; flex-direction: column; gap: 0.35rem; align-items: flex-start; }
  .place + .place { margin-top: 0.6rem; }
  .buttons { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  h5 { margin: 0; font-size: 0.92rem; }
  p { margin: 0; line-height: 1.45; }
  .who { font-size: 1rem; }
  .hint { font-size: 0.92rem; }
  .small { font-size: 0.82rem; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.4rem; }
  li { display: flex; gap: 0.6rem; align-items: baseline; flex-wrap: wrap; }
  .link { min-width: 8.5rem; text-align: left; }
  .muted { color: var(--muted); }
  .error { color: var(--danger-ink); }
</style>
