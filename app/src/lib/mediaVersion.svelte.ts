// Obsah fotky se může změnit pod stejným číslem (výměna snímku souborem GEDCOM, její Zpět).
// Okno by dál ukazovalo starý obrázek z paměti; adresa s jiným číslem verze ho načte znovu.
const media = $state({ version: 0 });

export const mediaVersion = () => media.version;

/** Obrázky se vyměnily. */
export function mediaReplaced() {
  media.version++;
}

/** Zpět nebo Znovu mohlo výměnu vrátit. Bez výměny se nic znovu nenačítá. */
export function mediaMayDiffer() {
  if (media.version) media.version++;
}
