<script lang="ts">
  // Okno s událostmi osoby otevřené ze stromu kliknutím na řádek N nebo Z.
  // Ukládá se stejnou úpravou jako karta osoby. Uzamčená osoba otevře kartu.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import { displayName } from "$lib/labels";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import EventsWindow from "$lib/EventsWindow.svelte";
  import { treeFile } from "$lib/readOnly.svelte";
  import type { Edited, PersonCard, PersonData } from "$lib/types";
  import { errorText } from "$lib/util";

  let {
    person,
    kinds,
    onedited,
    onerror,
    oncard,
    onclose,
  }: {
    person: number;
    /** Události, na kterých se okno otevře rozbalené. */
    kinds: string[];
    onedited: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
    /** Osobu nejde upravit: ukázat její kartu. */
    oncard: (id: number) => void;
    onclose: () => void;
  } = $props();

  let card = $state.raw<PersonCard | null>(null);
  $effect(() => {
    const id = person;
    invoke<PersonCard | null>("person_card", { id })
      .then((c) => {
        if (c && !c.locked && !treeFile.readOnly) {
          card = c;
          return;
        }
        onclose();
        if (c) oncard(id);
      })
      .catch((e) => {
        onerror(errorText(e));
        onclose();
      });
  });

  async function save(data: PersonData) {
    let ok = false;
    try {
      onedited(await trackSave(
          () => ({ title: `${t().editor.events}: ${card ? displayName(card.person) : ""}`, lines: [] }),
          () => invoke<Edited<unknown>>("update_person", { id: person, data }),
        ));
      ok = true;
    } catch (e) {
      onerror(errorText(e));
    }
    // okno se zavře i po chybě (ukáže ji hláška), aby se nezaseklo
    onclose();
    return ok;
  }
</script>

{#if card}<EventsWindow {card} {kinds} onsave={save} {onclose} />{/if}
