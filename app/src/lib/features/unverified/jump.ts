// Zapnutí štítku „neověřené“ pod polem data přesune kurzor do řádku „Co ověřit“ pod událostí.
// Řádek se teprve vytvoří, a to i u událostí, které už značku mají (po rozbalení). Kurzor si proto
// vezme jen řádek, který vznikl právě zapnutím štítku.
import { tick } from "svelte";

let wanted = false;

/** Zapne značku (`turnOn`) a kurzor dá do řádku, který se tím ukáže. */
export async function markAndJump(turnOn: () => void) {
  wanted = true;
  turnOn();
  await tick();
  wanted = false;
}

/** Pro nově vytvořený řádek: má si vzít kurzor? */
export function takeJump(): boolean {
  const mine = wanted;
  wanted = false;
  return mine;
}
