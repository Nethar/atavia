// Klíče řádků seznamu, které se nikdy neopakují. Svelte při dvou stejných klíčích v {#each … (klíč)}
// skončí chybou a seznam nevykreslí; tady druhá stejná položka dostane klíč náhradní, takže se
// ukážou obě. Modul nemá závislosti, aby šel testovat.

/**
 * Obalí `getKey`. Svelte klíče počítá vždy pro celý seznam od začátku (index 0, 1, 2 …), při vývoji
 * někdy dvakrát pro tentýž index. `onRepeat` se zavolá jednou, při první opakované položce.
 */
export function uniqueKeys<V>(getKey: (value: V, index: number) => unknown, onRepeat: () => void): (value: V, index: number) => unknown {
  /** Kolikrát se klíč v tomto průchodu už objevil. */
  let seen = new Map<unknown, number>();
  /** Náhradní klíče: zůstávají stejné i při dalším překreslení, aby se řádky nevytvářely znovu. */
  const spare = new Map<unknown, object[]>();
  let last = -1;
  let lastKey: unknown;
  let reported = false;
  return (value, index) => {
    const key = getKey(value, index);
    if (index === last && index !== 0) return lastKey;
    if (index === 0) seen = new Map();
    last = index;
    const times = seen.get(key) ?? 0;
    seen.set(key, times + 1);
    if (times === 0) return (lastKey = key);
    if (!reported) {
      reported = true;
      onRepeat();
    }
    let keys = spare.get(key);
    if (!keys) spare.set(key, (keys = []));
    return (lastKey = keys[times - 1] ??= {});
  };
}
