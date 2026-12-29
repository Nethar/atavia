// Hledané slovo v textu; oba už bez diakritiky a malými písmeny. Písmena stačí část slova, číslo
// musí být celé: „2“ není v „Sytová 26“, ale je v „Sytová 2/15“. Stejné pravidlo má jádro
// (`crates/atavia-core/src/search/words.rs`).

const digits = (s: string, from: number, step: 1 | -1) => {
  let n = 0;
  for (let i = from; s[i] >= "0" && s[i] <= "9"; i += step) n++;
  return n;
};

/** Kde slovo je, od místa `from`; -1 = není. V datu (`inDate`) stačí začátek letopočtu: „18“ i „187“ najde 1872. */
export function wordAt(text: string, word: string, inDate = false, from = 0): number {
  let at = text.indexOf(word, from);
  if (at < 0 || !word) return -1;
  // delší řada číslic (telefon, číslo ID) se hledá i po částech
  const short = (n: number) => n >= 1 && n <= 4;
  const start = short(digits(word, 0, 1));
  const last = digits(word, word.length - 1, -1);
  // číslo přilepené k písmenům je označení („I12“, „osoba85“) a hledá se po částech jako písmena
  const code = /\p{L}/u.test(word[word.length - last - 1] ?? "");
  const end = short(last) && !code && !/^\d+\.[\d.]*$/.test(word);
  const yearStart = inDate && last === word.length;
  for (; at >= 0; at = text.indexOf(word, at + 1)) {
    const more = digits(text, at + word.length, 1);
    if (start && digits(text, at - 1, -1)) continue;
    if (!end || !more || (yearStart && last + more === 4)) return at;
  }
  return -1;
}

export const hasWord = (text: string, word: string, inDate = false) => wordAt(text, word, inDate) >= 0;

/**
 * Jsou v údajích osoby všechna slova? Krátké číslo vedle slova není den ani měsíc: u jména je to
 * začátek letopočtu („josef 18“), u místa číslo domu, které se v datech nehledá („Sytová 2“).
 */
export function hasAllWords(words: string[], name: string, place: string, dates: string): boolean {
  let atPlace: boolean | undefined;
  return words.every((w) => {
    if (hasWord(name, w) || hasWord(place, w)) return true;
    if (!/^\d{1,2}$/.test(w) || !words.some(isText)) return hasWord(dates, w, true);
    atPlace ??= words.some((x) => isText(x) && !hasWord(name, x) && hasWord(place, x));
    return !atPlace && new RegExp(`(^|\\D)${w}\\d{${4 - w.length}}(?!\\d)`).test(dates);
  });
}
const isText = (word: string) => /\p{L}/u.test(word);
