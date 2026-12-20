// Texty domovské osoby: tlačítko 🏠 v horní liště a položka v nabídce osoby.
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    /** Bublina tlačítka 🏠; parametr je jméno domovské osoby. */
    goHome: (name: string) => `Domovská osoba: ${name}`,
    /** Bublina tlačítka 🏠, když domovská osoba není nastavená. */
    noHome: "Domovská osoba: nastavíte ji pravým tlačítkem na osobě (Nastavit jako domovskou osobu)",
    home: "Domovská osoba",
    set: "Nastavit jako domovskou osobu",
    unset: "Zrušit domovskou osobu",
    setDone: (name: string) => `Domovská osoba: ${name}`,
    unsetDone: "Domovská osoba zrušena",
  },
  sk: {
    goHome: (name: string) => `Domovská osoba: ${name}`,
    noHome: "Domovská osoba: nastavíte ju pravým tlačidlom na osobe (Nastaviť ako domovskú osobu)",
    home: "Domovská osoba",
    set: "Nastaviť ako domovskú osobu",
    unset: "Zrušiť domovskú osobu",
    setDone: (name: string) => `Domovská osoba: ${name}`,
    unsetDone: "Domovská osoba zrušená",
  },
  en: {
    goHome: (name: string) => `Home person: ${name}`,
    noHome: "Home person: right-click a person and choose Set as home person",
    home: "Home person",
    set: "Set as home person",
    unset: "Clear home person",
    setDone: (name: string) => `Home person: ${name}`,
    unsetDone: "Home person cleared",
  },
  de: {
    goHome: (name: string) => `Stammperson: ${name}`,
    noHome: "Stammperson: Rechtsklick auf eine Person und „Als Stammperson festlegen“ wählen",
    home: "Stammperson",
    set: "Als Stammperson festlegen",
    unset: "Stammperson entfernen",
    setDone: (name: string) => `Stammperson: ${name}`,
    unsetDone: "Stammperson entfernt",
  },
  pl: {
    goHome: (name: string) => `Osoba startowa: ${name}`,
    noHome: "Osoba startowa: kliknij osobę prawym przyciskiem i wybierz Ustaw jako osobę startową",
    home: "Osoba startowa",
    set: "Ustaw jako osobę startową",
    unset: "Usuń osobę startową",
    setDone: (name: string) => `Osoba startowa: ${name}`,
    unsetDone: "Usunięto osobę startową",
  },
  fr: {
    goHome: (name: string) => `Personne de référence : ${name}`,
    noHome: "Personne de référence : clic droit sur une personne, puis Définir comme personne de référence",
    home: "Personne de référence",
    set: "Définir comme personne de référence",
    unset: "Retirer la personne de référence",
    setDone: (name: string) => `Personne de référence : ${name}`,
    unsetDone: "Personne de référence retirée",
  },
  pt: {
    goHome: (name: string) => `Pessoa inicial: ${name}`,
    noHome: "Pessoa inicial: clique com o botão direito numa pessoa e escolha Definir como pessoa inicial",
    home: "Pessoa inicial",
    set: "Definir como pessoa inicial",
    unset: "Remover pessoa inicial",
    setDone: (name: string) => `Pessoa inicial: ${name}`,
    unsetDone: "Pessoa inicial removida",
  },
});
