<script lang="ts">
  // Kdo je na fotce, jedním řádkem: jedno nebo dvě jména, u více lidí „Jan Novák a 6 dalších“.
  import { personsFirst, type Entry } from "./gallery";
  import { gx } from "./galleryTexts";
  import Marked from "./Marked.svelte";
  import { tx } from "./texts";

  let { entry, words }: { entry: Entry; words: string[] } = $props();

  // dvě jména se vejdou obě, u více lidí je vidět jen první, a to má být hledané
  const persons = $derived(entry.persons.length > 2 ? personsFirst(entry.persons, words) : entry.persons);
  const text = $derived.by(() => {
    if (!persons.length) return entry.m.citations ? tx().citationTag(entry.m.citations) : tx().notUsed;
    if (persons.length > 2) return `${persons[0].name} ${gx().andMore(persons.length - 1)}`;
    return persons.map((p) => p.name).join(", ") + (persons.length === 1 && entry.m.portraits ? ` · ${tx().portraitTag}` : "");
  });
</script>

<span title={persons.map((p) => p.name).join(", ") || undefined}><Marked {text} {words} /></span>
