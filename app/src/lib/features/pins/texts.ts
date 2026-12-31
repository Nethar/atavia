// Texty připnutých osob: položka v nabídce osoby, nadpis oddílu a tlačítko v levém pruhu.
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    pin: "Připnout",
    unpin: "Odepnout",
    /** Nadpis oddílu nad seznamem a název pod ikonou v levém pruhu (nejvýš asi 10 znaků). */
    heading: "Připnuté",
    /** Bublina tlačítka v levém pruhu a název oddílu pro čtečky. */
    title: "Připnuté osoby",
    pinDone: (name: string) => `Připnuto: ${name}`,
    unpinDone: (name: string) => `Odepnuto: ${name}`,
  },
  sk: {
    pin: "Pripnúť",
    unpin: "Odopnúť",
    heading: "Pripnuté",
    title: "Pripnuté osoby",
    pinDone: (name: string) => `Pripnuté: ${name}`,
    unpinDone: (name: string) => `Odopnuté: ${name}`,
  },
  en: {
    pin: "Pin",
    unpin: "Unpin",
    heading: "Pinned",
    title: "Pinned people",
    pinDone: (name: string) => `Pinned: ${name}`,
    unpinDone: (name: string) => `Unpinned: ${name}`,
  },
  de: {
    pin: "Anpinnen",
    unpin: "Lösen",
    heading: "Angepinnt",
    title: "Angepinnte Personen",
    pinDone: (name: string) => `Angepinnt: ${name}`,
    unpinDone: (name: string) => `Gelöst: ${name}`,
  },
  pl: {
    pin: "Przypnij",
    unpin: "Odepnij",
    heading: "Przypięte",
    title: "Przypięte osoby",
    pinDone: (name: string) => `Przypięto: ${name}`,
    unpinDone: (name: string) => `Odpięto: ${name}`,
  },
  fr: {
    pin: "Épingler",
    unpin: "Désépingler",
    heading: "Épinglés",
    title: "Personnes épinglées",
    pinDone: (name: string) => `Personne épinglée : ${name}`,
    unpinDone: (name: string) => `Personne désépinglée : ${name}`,
  },
  pt: {
    pin: "Fixar",
    unpin: "Desafixar",
    heading: "Fixadas",
    title: "Pessoas fixadas",
    pinDone: (name: string) => `Pessoa fixada: ${name}`,
    unpinDone: (name: string) => `Pessoa desafixada: ${name}`,
  },
});
