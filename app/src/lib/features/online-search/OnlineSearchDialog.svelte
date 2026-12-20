<script lang="ts">
  // Kde hledat osobu online: archiv s digitalizovanými matrikami podle místa
  // narození a odkazy s vyplněným jménem a roky na rodopisné servery. Nic se
  // neodesílá samo, odkaz se jen otevře v prohlížeči.
  import { t } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/Modal.svelte";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";
  import { yearRange, type OnlineSearch } from "./types";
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
  const area = $derived(data ? [data.district, data.region].filter(Boolean).join(", ") : "");

  function open(url: string) {
    openUrl(url).catch((e) => (error = String(e)));
  }

  const siteLabel = (id: string) => (tx().sites as Record<string, { name: string; about: string }>)[id];
</script>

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
        {#if data.archive}
          <p>
            {tx().archiveFor(data.municipality, area)}
          </p>
          <p class="archive"><strong>{data.archive.name}</strong></p>
          <p class="hint">{tx().archiveHint(data.municipality, range)}</p>
          <button class="primary" onclick={() => open(data!.archive!.url)}>{tx().openRegisters}</button>
          <p class="muted small">{tx().borderHint}</p>
        {:else if data.country === "SK"}
          <p>{tx().slovakia(data.municipality)}</p>
        {:else if !data.place}
          <p class="muted">{tx().noPlace}</p>
        {:else}
          <p class="muted">{tx().unknownPlace(data.place)}</p>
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
