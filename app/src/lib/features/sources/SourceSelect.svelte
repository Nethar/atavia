<script lang="ts">
  // Výběr pramene u citace: nahoře prameny, které k události sedí (druh, rok, obec),
  // pak naposledy použité, pak ostatní a „Nový pramen…“. Stejný v editoru události
  // i v okně „Obrázek jako pramen“.
  import { sourceLabel, sourcesState, suggest, type EventQuery, type Suggestions } from "./state.svelte";
  import { tx } from "./texts";

  let {
    value,
    event = null,
    onpick,
    onnew,
    onsuggest,
  }: {
    value: number | null;
    /** Událost, ke které se pramen vybírá (bez ní jen naposledy použité). */
    event?: EventQuery | null;
    onpick: (id: number) => void;
    onnew: () => void;
    /** Nabídnuté prameny (třeba pro výchozí výběr u nové citace). */
    onsuggest?: (s: Suggestions) => void;
  } = $props();

  let groups: Suggestions = $state({ fits: [], recent: [] });

  $effect(() => {
    const q: EventQuery = { kind: event?.kind ?? "", date: event?.date ?? "", place: event?.place ?? "" };
    void sourcesState.list;
    const t = setTimeout(async () => {
      const [s] = await suggest([q]);
      groups = s;
      onsuggest?.(s);
    }, 150);
    return () => clearTimeout(t);
  });

  const byId = (ids: number[]) => ids.map((id) => sourcesState.list.find((s) => s.id === id)).filter((s) => s !== undefined);
  const fits = $derived(byId(groups.fits));
  const recent = $derived(byId(groups.recent));
  const others = $derived(sourcesState.list.filter((s) => !groups.fits.includes(s.id) && !groups.recent.includes(s.id)));
  /** Celý název v bublině: ve výběru se dlouhý název nevejde. */
  const chosen = $derived(sourcesState.list.find((s) => s.id === value));
  const grouped = $derived(fits.length + recent.length > 0);
</script>

<select
  value={String(value ?? "")}
  onchange={(e) => {
    const v = e.currentTarget.value;
    if (v === "__new") {
      // výběr se vrátí na původní pramen, nový se vybere po založení
      e.currentTarget.value = String(value ?? "");
      onnew();
    } else if (v) onpick(Number(v));
  }}
  title={chosen ? sourceLabel(chosen) : tx().sources}
>
  {#if value === null || !sourcesState.list.some((s) => s.id === value)}<option value={String(value ?? "")}>{tx().choose}</option>{/if}
  {#if fits.length}
    <optgroup label={tx().groupFits}>
      {#each fits as s (s.id)}<option value={String(s.id)}>✓ {sourceLabel(s)}</option>{/each}
    </optgroup>
  {/if}
  {#if recent.length}
    <optgroup label={tx().groupRecent}>
      {#each recent as s (s.id)}<option value={String(s.id)}>{sourceLabel(s)}</option>{/each}
    </optgroup>
  {/if}
  {#if grouped && others.length}
    <optgroup label={tx().groupOther}>
      {#each others as s (s.id)}<option value={String(s.id)}>{sourceLabel(s)}</option>{/each}
    </optgroup>
  {:else}
    {#each others as s (s.id)}<option value={String(s.id)}>{sourceLabel(s)}</option>{/each}
  {/if}
  <option value="__new">{tx().newSource}</option>
</select>

<style>
  select { flex: 2; min-width: 0; }
</style>
