// Texty volby „Země, kde pátrám“ (Nastavení → Ostatní, události časové osy).
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    title: "Země, kde pátrám",
    names: { CZ: "Česko", SK: "Slovensko", PL: "Polsko", AT: "Rakousko", DE: "Německo" },
    hint: "Podle nich časová osa ukáže historické události a seznam obcí nabídne místa. Archivy u osoby se řídí obcí, na tomto výběru nezáleží.",
  },
  sk: {
    title: "Krajiny, kde pátram",
    names: { CZ: "Česko", SK: "Slovensko", PL: "Poľsko", AT: "Rakúsko", DE: "Nemecko" },
    hint: "Podľa nich časová os ukáže historické udalosti a zoznam obcí ponúkne miesta. Archívy pri osobe sa riadia obcou, na tomto výbere nezáleží.",
  },
  en: {
    title: "Countries I research",
    names: { CZ: "Czechia", SK: "Slovakia", PL: "Poland", AT: "Austria", DE: "Germany" },
    hint: "The timeline shows historical events and the place list offers places for these countries. Archives offered for a person depend on the place, not on this choice.",
  },
  de: {
    title: "Länder, in denen ich forsche",
    names: { CZ: "Tschechien", SK: "Slowakei", PL: "Polen", AT: "Österreich", DE: "Deutschland" },
    hint: "Danach richten sich die historischen Ereignisse der Zeitleiste und die Orte im Ortsverzeichnis. Die Archive bei einer Person richten sich nach dem Ort, nicht nach dieser Auswahl.",
  },
  pl: {
    title: "Kraje moich poszukiwań",
    names: { CZ: "Czechy", SK: "Słowacja", PL: "Polska", AT: "Austria", DE: "Niemcy" },
    hint: "Według nich oś czasu pokazuje wydarzenia historyczne, a wykaz miejscowości podpowiada miejsca. Archiwa przy osobie zależą od miejscowości, nie od tego wyboru.",
  },
  fr: {
    title: "Pays de mes recherches",
    names: { CZ: "Tchéquie", SK: "Slovaquie", PL: "Pologne", AT: "Autriche", DE: "Allemagne" },
    hint: "La chronologie affiche les événements historiques de ces pays et la liste des localités propose leurs lieux. Les archives proposées pour une personne dépendent du lieu, pas de ce choix.",
  },
  pt: {
    title: "Países onde pesquiso",
    names: { CZ: "Chéquia", SK: "Eslováquia", PL: "Polónia", AT: "Áustria", DE: "Alemanha" },
    hint: "A cronologia mostra os acontecimentos históricos destes países e a lista de localidades sugere os seus locais. Os arquivos indicados para uma pessoa dependem do local, não desta escolha.",
  },
});
