<script lang="ts">
  // Okno Svazek otevřené ze stromu kliknutím na svatbu: totéž okno a tytéž úpravy jako „upravit“
  // u partnera na kartě osoby. Uzamčený svazek a rodokmen jen pro čtení otevřou kartu.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import FamilyEditor from "$lib/FamilyEditor.svelte";
  import { treeFile } from "$lib/readOnly.svelte";
  import type { Edited, EventData, PersonCard, Union } from "$lib/types";
  import { errorText } from "$lib/util";

  let {
    family,
    people,
    onedited,
    onerror,
    oncard,
    onclose,
  }: {
    family: number;
    /** Partneři svazku (jeden, nebo oba). */
    people: number[];
    onedited: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
    /** Svazek nejde upravit: ukázat kartu osoby. */
    oncard: (id: number) => void;
    onclose: () => void;
  } = $props();

  let union = $state<Union | null>(null);
  $effect(() => {
    const id = family;
    Promise.all(people.map((p) => invoke<PersonCard | null>("person_card", { id: p })))
      .then((cards) => {
        const found = cards.flatMap((c) => c?.unions ?? []).find((u) => u.family_id === id);
        if (found && !treeFile.readOnly && !cards.some((c) => c?.locked)) {
          union = found;
          return;
        }
        onclose();
        if (people.length) oncard(people[0]);
      })
      .catch((e) => {
        onerror(errorText(e));
        onclose();
      });
  });

  async function save(kind: string, events: EventData[]) {
    let ok = false;
    try {
      onedited(await trackSave(
          () => ({ title: t().editor.union, lines: [] }),
          () => invoke<Edited<unknown>>("update_family", { family, kind, events }),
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

{#if union}<FamilyEditor {union} onsave={save} {onclose} />{/if}
