// Jazyk pro první spuštění podle jazyka počítače.

/** První z jazyků počítače, který program umí („de-AT“ → de); jinak angličtina. */
export function pickLanguage<L extends string>(system: readonly string[], known: readonly L[]): L | "en" {
  for (const tag of system) {
    const code = tag.slice(0, 2).toLowerCase();
    const found = known.find((k) => k === code && /^[a-z]{2}([-_.@]|$)/i.test(tag));
    if (found) return found;
  }
  return "en";
}
