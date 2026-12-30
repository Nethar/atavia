// Texty volby „Země, kde pátrám“ (Nastavení → Ostatní, události časové osy).
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    title: "Země, kde pátrám",
    names: { CZ: "Česko", SK: "Slovensko" },
    hint: "Podle nich časová osa ukáže historické události. Archivy u osoby se řídí obcí, na tomto výběru nezáleží.",
  },
  sk: {
    title: "Krajiny, kde pátram",
    names: { CZ: "Česko", SK: "Slovensko" },
    hint: "Podľa nich časová os ukáže historické udalosti. Archívy pri osobe sa riadia obcou, na tomto výbere nezáleží.",
  },
  en: {
    title: "Countries I research",
    names: { CZ: "Czechia", SK: "Slovakia" },
    hint: "The timeline shows historical events for these countries. Archives offered for a person depend on the place, not on this choice.",
  },
  de: {
    title: "Länder, in denen ich forsche",
    names: { CZ: "Tschechien", SK: "Slowakei" },
    hint: "Danach richten sich die historischen Ereignisse der Zeitleiste. Die Archive bei einer Person richten sich nach dem Ort, nicht nach dieser Auswahl.",
  },
  pl: {
    title: "Kraje moich poszukiwań",
    names: { CZ: "Czechy", SK: "Słowacja" },
    hint: "Według nich oś czasu pokazuje wydarzenia historyczne. Archiwa przy osobie zależą od miejscowości, nie od tego wyboru.",
  },
  fr: {
    title: "Pays de mes recherches",
    names: { CZ: "Tchéquie", SK: "Slovaquie" },
    hint: "La chronologie affiche les événements historiques de ces pays. Les archives proposées pour une personne dépendent du lieu, pas de ce choix.",
  },
  pt: {
    title: "Países onde pesquiso",
    names: { CZ: "Chéquia", SK: "Eslováquia" },
    hint: "A cronologia mostra os acontecimentos históricos destes países. Os arquivos indicados para uma pessoa dependem do local, não desta escolha.",
  },
});
