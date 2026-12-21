// Texty hledání osoby v zobrazeném stromu (Ctrl+F, lupa v liště stromu).
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    button: "Najít",
    title: "Najít ve stromu ({{Mod+F}})",
    menu: "Najít ve stromu…",
    placeholder: "Jméno nebo rok osoby ve stromu",
    none: "Ve zobrazeném stromu nikdo takový není",
    close: "Zavřít hledání",
  },
  sk: {
    button: "Nájsť",
    title: "Nájsť v strome ({{Mod+F}})",
    menu: "Nájsť v strome…",
    placeholder: "Meno alebo rok osoby v strome",
    none: "V zobrazenom strome nikto taký nie je",
    close: "Zavrieť hľadanie",
  },
  en: {
    button: "Find",
    title: "Find in tree ({{Mod+F}})",
    menu: "Find in tree…",
    placeholder: "Name or year of a person in the tree",
    none: "No one like that in the tree shown",
    close: "Close search",
  },
  de: {
    button: "Suchen",
    title: "Im Baum suchen ({{Mod+F}})",
    menu: "Im Baum suchen…",
    placeholder: "Name oder Jahr einer Person im Baum",
    none: "Im angezeigten Baum gibt es niemanden dieser Art",
    close: "Suche schließen",
  },
  pl: {
    button: "Znajdź",
    title: "Znajdź w drzewie ({{Mod+F}})",
    menu: "Znajdź w drzewie…",
    placeholder: "Imię lub rok osoby w drzewie",
    none: "W pokazanym drzewie nie ma takiej osoby",
    close: "Zamknij wyszukiwanie",
  },
  fr: {
    button: "Trouver",
    title: "Trouver dans l’arbre ({{Mod+F}})",
    menu: "Trouver dans l’arbre…",
    placeholder: "Nom ou année d’une personne de l’arbre",
    none: "Personne de tel dans l’arbre affiché",
    close: "Fermer la recherche",
  },
  pt: {
    button: "Procurar",
    title: "Procurar na árvore ({{Mod+F}})",
    menu: "Procurar na árvore…",
    placeholder: "Nome ou ano de uma pessoa da árvore",
    none: "Ninguém assim na árvore mostrada",
    close: "Fechar a pesquisa",
  },
});
