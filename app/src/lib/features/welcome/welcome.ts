// Uvítání: ukáže se jen při úplně prvním spuštění Atavie.
const KEY = "welcome.shown";

/** Ukázat uvítání? Jen jednou; v testech ovládání nikdy (nezapamatuje se ani tam). */
export function welcomeDue(automated: boolean): boolean {
  return !automated && localStorage.getItem(KEY) === null;
}

/** Uvítání se ukázalo: příště už ne. */
export function markWelcomeShown() {
  localStorage.setItem(KEY, new Date().toISOString().slice(0, 10));
}
