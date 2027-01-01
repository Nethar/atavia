<script lang="ts">
  // Přidání rodiče, partnera nebo dítěte přímo ze stromu: stejné okno a stejné úpravy jako
  // na kartě osoby (add_relative), takže funguje Zpět i historie změn.
  import { invoke } from "@tauri-apps/api/core";
  import RelativeDialog from "$lib/RelativeDialog.svelte";
  import { relativeRequest, type AddAction, type AddRequest } from "$lib/addRelative";
  import { parentAlone, sourceName } from "$lib/familyScope";
  import type { Edited, LinkCheck, PersonCard, PersonData, PersonSummary, RelativeSource, Warning } from "$lib/types";
  import { errorText } from "$lib/util";

  let {
    person,
    action,
    people,
    customLabels,
    onselect,
    onedited,
    onerror,
    onclose,
  }: {
    person: number;
    action: AddAction;
    people: PersonSummary[];
    customLabels: string[];
    onselect: (id: number) => void;
    /** Po přidání: změny rodokmenu a nová osoba. */
    onedited: (edited: Edited<unknown>, added: number) => void;
    onerror: (message: string) => void;
    onclose: () => void;
  } = $props();

  let request = $state<AddRequest | null>(null);
  $effect(() => {
    const id = person;
    const a = action;
    invoke<PersonCard | null>("person_card", { id })
      .then((card) => {
        if (!card) return onclose();
        anchorCard = card;
        const r = relativeRequest(card, a);
        if (typeof r === "string") {
          onerror(r);
          onclose();
        } else request = r;
      })
      .catch((e) => {
        onerror(errorText(e));
        onclose();
      });
  });

  let anchorCard: PersonCard | null = null;

  async function save(source: RelativeSource) {
    if (!request) return;
    // rodič osobě se sourozenci: jen jí, nebo i sourozencům
    const alone = anchorCard ? await parentAlone(anchorCard, request.relative, sourceName(source, people)) : false;
    if (alone === null) return;
    try {
      const edited = await invoke<Edited<number>>("add_relative", { anchor: person, relative: request.relative, source, alone });
      onedited(edited as Edited<unknown>, edited.value);
      onclose();
    } catch (e) {
      onerror(errorText(e));
    }
  }
</script>

{#if request}
  <RelativeDialog
    title={request.title}
    initial={request.initial}
    {people}
    exclude={[person]}
    {customLabels}
    check={(data: PersonData) => invoke<Warning[]>("check_person", { id: null, data, anchor: person, relative: request!.relative })}
    checkLink={(other) => invoke<LinkCheck>("check_link", { anchor: person, relative: request!.relative, other })}
    livedLongAgo={() => invoke<boolean>("relative_lived_long_ago", { anchor: person, relative: request!.relative, family: null })}
    {onselect}
    onsave={save}
    {onclose}
  />
{/if}
