// Nalezené osoby předané jinému oknu (Hromadné úpravy, Export tabulky); okno si je vezme při otevření.
let people: number[] | null = null;

export const handOver = (ids: number[]) => (people = ids);

export function takePeople(): number[] | null {
  const taken = people;
  people = null;
  return taken;
}
