// Otevření okna Fotky a soubory jen s jednou osobou (odkaz Galerie na kartě osoby).

let person: number | null = null;

/** Okno, které se teď otevře, ukáže jen soubory této osoby. */
export function requestGallery(id: number) {
  person = id;
}

/** Osoba z odkazu; platí jen pro jedno otevření, z nabídky se okno otevře se všemi soubory. */
export function takeGalleryRequest(): number | null {
  const id = person;
  person = null;
  return id;
}
