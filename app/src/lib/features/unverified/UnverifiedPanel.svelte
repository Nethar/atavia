<script lang="ts">
  // Údaje k ověření z celého rodokmenu. Přehled je v levém sloupci, klik ukáže kartu osoby.
  import { invoke } from "@tauri-apps/api/core";
  import Panel from "$lib/Panel.svelte";
  import { t } from "$lib/i18n";
  import { displayName, eventLabel, lifespan } from "$lib/labels";
  import type { PersonRef } from "$lib/types";
  import { errorText } from "$lib/util";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";

  /** Jádro: atavia_core::research::UnverifiedEvent. */
  interface UnverifiedEvent {
    event: number;
    kind: string;
    date: string;
    place: string;
    description: string;
    /** Co a proč ověřit. */
    note: string;
    people: PersonRef[];
  }

  let { app, onclose }: FeatureProps = $props();

  let events = $state<UnverifiedEvent[] | null>(null);
  let error = $state("");

  $effect(() => {
    void app.version;
    invoke<UnverifiedEvent[]>("unverified_events")
      .then((e) => (events = e))
      .catch((e) => (error = errorText(e)));
  });

  const line = (e: UnverifiedEvent) => [e.date, e.place, e.description].filter(Boolean).join(", ");
  /** U sňatku se ukáže karta toho z partnerů, který je už vybraný, jinak prvního. */
  const target = (e: UnverifiedEvent) => (e.people.find((p) => p.id === app.selected) ?? e.people[0]).id;
</script>

<Panel title={tx().title} {onclose}>
  {#if error}
    <p class="error">{error}</p>
  {:else if events}
    {#if events.length === 0}
      <p class="ok">{tx().empty}</p>
      <p class="muted">{tx().emptyHow}</p>
    {:else}
      <p>{tx().count(events.length)}</p>
      <ul class="items">
        {#each events as e (e.event)}
          <li>
            <button onclick={() => app.go(target(e))} title={tx().showCard}>
              {#each e.people as p (p.id)}
                <span class="who">
                  <span class="sex {p.sex}"></span>
                  {displayName(p)} <span class="muted small">{lifespan(p)}</span>
                </span>
              {/each}
              <span class="msg"><span class="kind small">{eventLabel(e.kind) || e.kind}</span>{line(e)}</span>
              {#if e.note}<span class="note small muted">{e.note}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
      <p class="muted small">{tx().how}</p>
    {/if}
  {/if}
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Panel>

<style>
  .items { list-style: none; margin: 0 0 0.75rem; padding: 0; border: 1px solid var(--border); border-radius: 0.4rem; }
  .items button {
    width: 100%; text-align: left; border: none; border-radius: 0; background: transparent; padding: 0.4rem 0.6rem;
    display: flex; flex-direction: column; gap: 0.1rem;
  }
  .items li + li button { border-top: 1px solid var(--border); }
  .items button:hover { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .who { display: flex; align-items: center; gap: 0.4rem; font-weight: 600; }
  .msg { font-size: 0.9rem; }
  .kind { display: inline-block; padding: 0 0.35rem; margin-right: 0.4rem; border-radius: 0.3rem; background: var(--warn-bg); color: var(--warn-ink); }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .muted { color: var(--muted); font-weight: normal; }
  .small { font-size: 0.8rem; }
  .ok { color: var(--ok); }
  .error { color: var(--danger); }
</style>
