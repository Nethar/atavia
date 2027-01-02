// Texty zvýraznění příbuzných v seznamu osob.
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    title: "Barvy příbuzných v seznamu osob",
    toggle: "Zvýraznit příbuzné vybrané osoby",
    color: (label: string) => `Barva: ${label}`,
    resetColors: "výchozí barvy",
    /** Popisky barev (množné číslo). */
    groups: { parent: "rodiče", partner: "partneři", sibling: "sourozenci", child: "děti", grandparent: "prarodiče", grandchild: "vnoučata" } as Record<string, string>,
    /** Bublina u osoby v seznamu (jednotné číslo). */
    single: { parent: "rodič", partner: "partner", sibling: "sourozenec", child: "dítě", grandparent: "prarodič", grandchild: "vnouče" } as Record<string, string>,
  },
  sk: {
    title: "Farby príbuzných v zozname osôb",
    toggle: "Zvýrazniť príbuzných vybranej osoby",
    color: (label) => `Farba: ${label}`,
    resetColors: "predvolené farby",
    groups: { parent: "rodičia", partner: "partneri", sibling: "súrodenci", child: "deti", grandparent: "starí rodičia", grandchild: "vnúčatá" },
    single: { parent: "rodič", partner: "partner", sibling: "súrodenec", child: "dieťa", grandparent: "starý rodič", grandchild: "vnúča" },
  },
  en: {
    title: "Colours of relatives in the list of people",
    toggle: "Highlight the selected person's relatives",
    color: (label) => `Colour: ${label}`,
    resetColors: "default colours",
    groups: { parent: "parents", partner: "partners", sibling: "siblings", child: "children", grandparent: "grandparents", grandchild: "grandchildren" },
    single: { parent: "parent", partner: "partner", sibling: "sibling", child: "child", grandparent: "grandparent", grandchild: "grandchild" },
  },
  de: {
    title: "Farben der Verwandten in der Personenliste",
    toggle: "Verwandte der gewählten Person hervorheben",
    color: (label) => `Farbe: ${label}`,
    resetColors: "Standardfarben",
    groups: { parent: "Eltern", partner: "Partner", sibling: "Geschwister", child: "Kinder", grandparent: "Großeltern", grandchild: "Enkel" },
    single: { parent: "Elternteil", partner: "Partner", sibling: "Geschwister", child: "Kind", grandparent: "Großelternteil", grandchild: "Enkelkind" },
  },
  fr: {
    title: "Couleurs des parents dans la liste des personnes",
    toggle: "Mettre en évidence la parenté de la personne choisie",
    color: (label) => `Couleur : ${label}`,
    resetColors: "couleurs par défaut",
    groups: { parent: "parents", partner: "conjoints", sibling: "frères et sœurs", child: "enfants", grandparent: "grands-parents", grandchild: "petits-enfants" },
    single: { parent: "parent", partner: "conjoint", sibling: "frère ou sœur", child: "enfant", grandparent: "grand-parent", grandchild: "petit-enfant" },
  },
  pl: {
    title: "Kolory krewnych na liście osób",
    toggle: "Wyróżnij krewnych zaznaczonej osoby",
    color: (label) => `Kolor: ${label}`,
    resetColors: "domyślne kolory",
    groups: { parent: "rodzice", partner: "partnerzy", sibling: "rodzeństwo", child: "dzieci", grandparent: "dziadkowie", grandchild: "wnuki" },
    single: { parent: "rodzic", partner: "partner", sibling: "rodzeństwo", child: "dziecko", grandparent: "dziadek lub babcia", grandchild: "wnuk lub wnuczka" },
  },
  pt: {
    title: "Cores dos parentes na lista de pessoas",
    toggle: "Destacar os parentes da pessoa selecionada",
    color: (label) => `Cor: ${label}`,
    resetColors: "cores predefinidas",
    groups: { parent: "pais", partner: "cônjuges", sibling: "irmãos", child: "filhos", grandparent: "avós", grandchild: "netos" },
    single: { parent: "pai/mãe", partner: "cônjuge", sibling: "irmão/irmã", child: "filho/filha", grandparent: "avô/avó", grandchild: "neto/neta" },
  },
});
