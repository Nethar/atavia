// Texty přehledu Co mi v rodokmenu chybí (nabídka Přehledy).
import { localized, pluralCs, pluralPl } from "$lib/i18n";

const born = (year: number | null, place: string, word: string) =>
  [year !== null ? `${word} ${year}` : "", place].filter(Boolean).join(", ");

export const tx = localized({
  cs: {
    /** Položka nabídky Přehledy. */
    menu: "Co mi chybí",
    menuTitle: "Jak úplný je vývod vybrané osoby po generacích, kde linie předků končí a komu chybí datum, místo nebo pramen",
    title: "Co mi v rodokmenu chybí",
    noPerson: "Nejdřív vyberte v seznamu osobu, jejíž předky chcete projít.",
    rootLine: (name: string, n: number) =>
      `Předkové osoby ${name}: ${n} ${pluralCs(n, "známý", "známí", "známých")}`,
    useSelected: "Pro vybranou osobu",
    useSelectedTitle: "Projít předky osoby, která je teď vybraná",
    generation: (g: number) =>
      g === 1 ? "Rodiče" : g === 2 ? "Prarodiče" : g === 3 ? "Praprarodiče" : `${g}. generace`,
    generationShort: (g: number) => (g === 0 ? "výchozí osoba" : `${g}. generace předků`),
    listLabel: "Co zobrazit",
    lists: {
      ends: "Kde linie končí",
      no_birth_date: "Bez data narození",
      no_birth_place: "Bez místa narození",
      no_death_date: "Bez data úmrtí",
      no_sources: "Bez pramene",
      no_birth_source: "Narození bez pramene",
      no_marriage_source: "Svatba bez pramene",
      no_death_source: "Úmrtí bez pramene",
      no_source_image: "Pramen bez obrázku",
      repeated: "Opakovaní předci",
    },
    missingBoth: "chybí otec i matka",
    missingFather: "chybí otec",
    missingMother: "chybí matka",
    tip: (year: number | null, place: string, archive: string | null) => {
      const b = born(year, place, "nar.");
      if (archive) return `Rodiče hledejte v matrikách: ${archive}${b ? ` (${b})` : ""}.`;
      if (b) return `${b}.`;
      return "Doplňte datum a místo narození, pak půjde poradit, kde hledat.";
    },
    noEnds: "Všechny linie pokračují až do nejvzdálenější sledované generace.",
    /** Opakovaný předek: na kolika místech vývodu je a ve které generaci nejdřív. */
    repeatedItem: (slots: number, g: number) => `${slots}× ve vývodu, poprvé v ${g}. generaci`,
    noRepeated: "Žádný předek se ve vývodu neopakuje.",
    /** Souhrn pod tabulkou generací (jen když se někdo opakuje). */
    collapse: (pct: number, repeated: number, known: number) =>
      `Ztráta předků: ${pct} % (${repeated} z ${known} ${pluralCs(known, "známého místa", "známých míst", "známých míst")} ve vývodu obsadili opakovaní předci)`,
    /** Bublina čísla ↻ v tabulce generací. */
    repeatedTitle: (n: number) => `Opakovaně: ${n}`,
    allFilled: "Tento údaj mají všichni předkové vyplněný.",
    /** Prázdný seznam bez pramene u narození, svatby nebo úmrtí. */
    allSourced: "Pramen tu nikomu nechybí.",
    /** Prázdný seznam Pramen bez obrázku. */
    allImages: "Všechny zápisy z pramenů mají obrázek.",
    /** U osoby v seznamu: pramen má jen u celé osoby, ne u té události. */
    generalSource: "má obecný pramen",
    /** Zápis bez obrázku je u celé osoby (vedle názvů událostí). */
    wholePerson: "celá osoba",
    showCard: "Ukázat kartu osoby",
    hint: "Opakovaný předek (sňatky mezi příbuznými) se ve vývodu počítá na každém svém místě. Kde hledat matriky ukáže i tlačítko Hledat online na kartě osoby.",
  },
  sk: {
    menu: "Čo mi chýba",
    menuTitle: "Aký úplný je vývod vybranej osoby po generáciách, kde línie predkov končia a komu chýba dátum, miesto alebo prameň",
    title: "Čo mi v rodokmeni chýba",
    noPerson: "Najprv vyberte v zozname osobu, ktorej predkov chcete prejsť.",
    rootLine: (name: string, n: number) =>
      `Predkovia osoby ${name}: ${n} ${pluralCs(n, "známy", "známi", "známych")}`,
    useSelected: "Pre vybranú osobu",
    useSelectedTitle: "Prejsť predkov osoby, ktorá je teraz vybraná",
    generation: (g: number) =>
      g === 1 ? "Rodičia" : g === 2 ? "Starí rodičia" : g === 3 ? "Prastarí rodičia" : `${g}. generácia`,
    generationShort: (g: number) => (g === 0 ? "východisková osoba" : `${g}. generácia predkov`),
    listLabel: "Čo zobraziť",
    lists: {
      ends: "Kde línie končia",
      no_birth_date: "Bez dátumu narodenia",
      no_birth_place: "Bez miesta narodenia",
      no_death_date: "Bez dátumu úmrtia",
      no_sources: "Bez prameňa",
      no_birth_source: "Narodenie bez prameňa",
      no_marriage_source: "Sobáš bez prameňa",
      no_death_source: "Úmrtie bez prameňa",
      no_source_image: "Prameň bez obrázka",
      repeated: "Opakovaní predkovia",
    },
    missingBoth: "chýba otec aj matka",
    missingFather: "chýba otec",
    missingMother: "chýba matka",
    tip: (year: number | null, place: string, archive: string | null) => {
      const b = born(year, place, "nar.");
      if (archive) return `Rodičov hľadajte v matrikách: ${archive}${b ? ` (${b})` : ""}.`;
      if (b) return `${b}.`;
      return "Doplňte dátum a miesto narodenia, potom sa dá poradiť, kde hľadať.";
    },
    noEnds: "Všetky línie pokračujú až do najvzdialenejšej sledovanej generácie.",
    repeatedItem: (slots: number, g: number) => `${slots}× vo vývode, prvýkrát v ${g}. generácii`,
    noRepeated: "Žiadny predok sa vo vývode neopakuje.",
    collapse: (pct: number, repeated: number, known: number) =>
      `Strata predkov: ${pct} % (${repeated} z ${known} ${pluralCs(known, "známeho miesta", "známych miest", "známych miest")} vo vývode obsadili opakovaní predkovia)`,
    repeatedTitle: (n: number) => `Opakovane: ${n}`,
    allFilled: "Tento údaj majú všetci predkovia vyplnený.",
    allSourced: "Prameň tu nikomu nechýba.",
    allImages: "Všetky zápisy z prameňov majú obrázok.",
    generalSource: "má všeobecný prameň",
    wholePerson: "celá osoba",
    showCard: "Ukázať kartu osoby",
    hint: "Opakovaný predok (sobáše medzi príbuznými) sa vo vývode počíta na každom svojom mieste. Kde hľadať matriky ukáže aj tlačidlo Hľadať online na karte osoby.",
  },
  en: {
    menu: "What's missing",
    menuTitle: "How complete the selected person's pedigree is by generation, where ancestral lines end and who lacks a date, place or source",
    title: "What's missing in my tree",
    noPerson: "First select the person whose ancestors you want to review.",
    rootLine: (name: string, n: number) => `Ancestors of ${name}: ${n} known`,
    useSelected: "For selected person",
    useSelectedTitle: "Review the ancestors of the person selected now",
    generation: (g: number) =>
      g === 1 ? "Parents" : g === 2 ? "Grandparents" : g === 3 ? "Great-grandparents" : `Generation ${g}`,
    generationShort: (g: number) => (g === 0 ? "starting person" : `ancestor generation ${g}`),
    listLabel: "Show",
    lists: {
      ends: "Where lines end",
      no_birth_date: "No birth date",
      no_birth_place: "No birthplace",
      no_death_date: "No death date",
      no_sources: "No source",
      no_birth_source: "Birth without a source",
      no_marriage_source: "Marriage without a source",
      no_death_source: "Death without a source",
      no_source_image: "Source without an image",
      repeated: "Repeated ancestors",
    },
    missingBoth: "father and mother missing",
    missingFather: "father missing",
    missingMother: "mother missing",
    tip: (year: number | null, place: string, archive: string | null) => {
      const b = born(year, place, "b.");
      if (archive) return `Look for the parents in the parish registers of: ${archive}${b ? ` (${b})` : ""}.`;
      if (b) return `${b}.`;
      return "Add the date and place of birth to get a hint on where to search.";
    },
    noEnds: "All lines continue up to the furthest generation reviewed.",
    repeatedItem: (slots: number, g: number) => `${slots}× in the pedigree, first in generation ${g}`,
    noRepeated: "No ancestor appears more than once in the pedigree.",
    collapse: (pct: number, repeated: number, known: number) =>
      `Pedigree collapse: ${pct} % (${repeated} of ${known} known positions are taken by repeated ancestors)`,
    repeatedTitle: (n: number) => `Repeated: ${n}`,
    allFilled: "All ancestors have this filled in.",
    allSourced: "No one is missing a source here.",
    allImages: "All source records have an image.",
    generalSource: "has a general source",
    wholePerson: "whole person",
    showCard: "Show the person's card",
    hint: "An ancestor who appears more than once (marriages between relatives) is counted in every position. The Search online button on the person card also shows where the registers are.",
  },
  de: {
    menu: "Was mir fehlt",
    menuTitle: "Wie vollständig die Ahnentafel der gewählten Person je Generation ist, wo Ahnenlinien enden und wem Datum, Ort oder Quelle fehlen",
    title: "Was in meinem Stammbaum fehlt",
    noPerson: "Wählen Sie zuerst die Person, deren Vorfahren Sie durchgehen möchten.",
    rootLine: (name: string, n: number) => `Vorfahren von ${name}: ${n} bekannt`,
    useSelected: "Für gewählte Person",
    useSelectedTitle: "Die Vorfahren der jetzt gewählten Person durchgehen",
    generation: (g: number) =>
      g === 1 ? "Eltern" : g === 2 ? "Großeltern" : g === 3 ? "Urgroßeltern" : `${g}. Generation`,
    generationShort: (g: number) => (g === 0 ? "Ausgangsperson" : `${g}. Vorfahrengeneration`),
    listLabel: "Anzeigen",
    lists: {
      ends: "Wo Linien enden",
      no_birth_date: "Ohne Geburtsdatum",
      no_birth_place: "Ohne Geburtsort",
      no_death_date: "Ohne Sterbedatum",
      no_sources: "Ohne Quelle",
      no_birth_source: "Geburt ohne Quelle",
      no_marriage_source: "Heirat ohne Quelle",
      no_death_source: "Tod ohne Quelle",
      no_source_image: "Quelle ohne Bild",
      repeated: "Mehrfach vorkommende Vorfahren",
    },
    missingBoth: "Vater und Mutter fehlen",
    missingFather: "Vater fehlt",
    missingMother: "Mutter fehlt",
    tip: (year: number | null, place: string, archive: string | null) => {
      const b = born(year, place, "geb.");
      if (archive) return `Die Eltern in den Kirchenbüchern suchen: ${archive}${b ? ` (${b})` : ""}.`;
      if (b) return `${b}.`;
      return "Ergänzen Sie Geburtsdatum und -ort, dann gibt es einen Hinweis, wo man sucht.";
    },
    noEnds: "Alle Linien reichen bis zur entferntesten erfassten Generation.",
    repeatedItem: (slots: number, g: number) => `${slots}× in der Ahnentafel, zuerst in Generation ${g}`,
    noRepeated: "Kein Vorfahr kommt in der Ahnentafel mehrfach vor.",
    collapse: (pct: number, repeated: number, known: number) =>
      `Ahnenschwund: ${pct} % (${repeated} von ${known} bekannten Plätzen sind mit mehrfach vorkommenden Vorfahren besetzt)`,
    repeatedTitle: (n: number) => `Mehrfach: ${n}`,
    allFilled: "Diese Angabe haben alle Vorfahren ausgefüllt.",
    allSourced: "Hier fehlt niemandem eine Quelle.",
    allImages: "Alle Quelleneinträge haben ein Bild.",
    generalSource: "hat eine allgemeine Quelle",
    wholePerson: "ganze Person",
    showCard: "Personenkarte zeigen",
    hint: "Ein mehrfach vorkommender Vorfahre (Ahnenschwund) wird an jeder seiner Stellen gezählt. Wo die Kirchenbücher liegen, zeigt auch die Schaltfläche Online suchen auf der Personenkarte.",
  },
  pl: {
    menu: "Czego mi brakuje",
    menuTitle: "Jak kompletny jest wywód przodków wybranej osoby w każdym pokoleniu, gdzie kończą się linie i komu brakuje daty, miejsca lub źródła",
    title: "Czego brakuje w moim drzewie",
    noPerson: "Najpierw wybierz osobę, której przodków chcesz przejrzeć.",
    rootLine: (name: string, n: number) =>
      `Przodkowie osoby ${name}: ${n} ${pluralPl(n, "znany", "znanych", "znanych")}`,
    useSelected: "Dla wybranej osoby",
    useSelectedTitle: "Przejrzyj przodków osoby wybranej teraz",
    generation: (g: number) =>
      g === 1 ? "Rodzice" : g === 2 ? "Dziadkowie" : g === 3 ? "Pradziadkowie" : `${g}. pokolenie`,
    generationShort: (g: number) => (g === 0 ? "osoba wyjściowa" : `${g}. pokolenie przodków`),
    listLabel: "Pokaż",
    lists: {
      ends: "Gdzie kończą się linie",
      no_birth_date: "Bez daty urodzenia",
      no_birth_place: "Bez miejsca urodzenia",
      no_death_date: "Bez daty zgonu",
      no_sources: "Bez źródła",
      no_birth_source: "Urodzenie bez źródła",
      no_marriage_source: "Ślub bez źródła",
      no_death_source: "Zgon bez źródła",
      no_source_image: "Źródło bez obrazu",
      repeated: "Powtarzający się przodkowie",
    },
    missingBoth: "brak ojca i matki",
    missingFather: "brak ojca",
    missingMother: "brak matki",
    tip: (year: number | null, place: string, archive: string | null) => {
      const b = born(year, place, "ur.");
      if (archive) return `Rodziców szukaj w księgach metrykalnych: ${archive}${b ? ` (${b})` : ""}.`;
      if (b) return `${b}.`;
      return "Uzupełnij datę i miejsce urodzenia, wtedy podpowiemy, gdzie szukać.";
    },
    noEnds: "Wszystkie linie sięgają najdalszego przeglądanego pokolenia.",
    repeatedItem: (slots: number, g: number) => `${slots}× w wywodzie, po raz pierwszy w ${g}. pokoleniu`,
    noRepeated: "Żaden przodek nie powtarza się w wywodzie.",
    collapse: (pct: number, repeated: number, known: number) =>
      `Zanik przodków: ${pct} % (${repeated} z ${known} znanych miejsc w wywodzie zajmują powtarzający się przodkowie)`,
    repeatedTitle: (n: number) => `Powtórzenia: ${n}`,
    allFilled: "Wszyscy przodkowie mają to uzupełnione.",
    allSourced: "Nikomu nie brakuje tu źródła.",
    allImages: "Wszystkie zapisy ze źródeł mają obraz.",
    generalSource: "ma źródło ogólne",
    wholePerson: "cała osoba",
    showCard: "Pokaż kartę osoby",
    hint: "Przodek występujący wielokrotnie (małżeństwa między krewnymi) jest liczony na każdym swoim miejscu. Gdzie są księgi, pokaże też przycisk Szukaj online na karcie osoby.",
  },
  fr: {
    menu: "Ce qui me manque",
    menuTitle: "Degré de complétude de l'ascendance de la personne choisie par génération, où s'arrêtent les lignées et à qui il manque une date, un lieu ou une source",
    title: "Ce qui manque dans mon arbre",
    noPerson: "Sélectionnez d'abord la personne dont vous voulez parcourir l'ascendance.",
    rootLine: (name: string, n: number) => `Ascendants de ${name} : ${n} ${n > 1 ? "connus" : "connu"}`,
    useSelected: "Pour la personne choisie",
    useSelectedTitle: "Parcourir l'ascendance de la personne choisie maintenant",
    generation: (g: number) =>
      g === 1 ? "Parents" : g === 2 ? "Grands-parents" : g === 3 ? "Arrière-grands-parents" : `Génération ${g}`,
    generationShort: (g: number) => (g === 0 ? "personne de départ" : `génération d'ascendants ${g}`),
    listLabel: "Afficher",
    lists: {
      ends: "Où s'arrêtent les lignées",
      no_birth_date: "Sans date de naissance",
      no_birth_place: "Sans lieu de naissance",
      no_death_date: "Sans date de décès",
      no_sources: "Sans source",
      no_birth_source: "Naissance sans source",
      no_marriage_source: "Mariage sans source",
      no_death_source: "Décès sans source",
      no_source_image: "Source sans image",
      repeated: "Ancêtres répétés",
    },
    missingBoth: "père et mère manquants",
    missingFather: "père manquant",
    missingMother: "mère manquante",
    tip: (year: number | null, place: string, archive: string | null) => {
      const b = born(year, place, "naiss.");
      if (archive) return `Cherchez les parents dans les registres paroissiaux : ${archive}${b ? ` (${b})` : ""}.`;
      if (b) return `${b}.`;
      return "Ajoutez la date et le lieu de naissance pour savoir où chercher.";
    },
    noEnds: "Toutes les lignées remontent jusqu'à la génération la plus lointaine examinée.",
    repeatedItem: (slots: number, g: number) => `${slots}× dans l'ascendance, d'abord à la génération ${g}`,
    noRepeated: "Aucun ancêtre n'apparaît plusieurs fois dans l'ascendance.",
    collapse: (pct: number, repeated: number, known: number) =>
      `Implexe : ${pct} % (${repeated} des ${known} places connues sont occupées par des ancêtres répétés)`,
    repeatedTitle: (n: number) => `Répétés : ${n}`,
    allFilled: "Tous les ascendants ont cette donnée.",
    allSourced: "Aucune source ne manque ici.",
    allImages: "Tous les relevés de sources ont une image.",
    generalSource: "a une source générale",
    wholePerson: "personne entière",
    showCard: "Afficher la fiche de la personne",
    hint: "Un ancêtre qui apparaît plusieurs fois (implexe) est compté à chacune de ses places. Le bouton Rechercher en ligne de la fiche indique aussi où sont les registres.",
  },
  pt: {
    menu: "O que me falta",
    menuTitle: "Quão completa está a ascendência da pessoa escolhida por geração, onde terminam as linhas e a quem falta data, local ou fonte",
    title: "O que falta na minha árvore",
    noPerson: "Selecione primeiro a pessoa cujos antepassados quer rever.",
    rootLine: (name: string, n: number) => `Antepassados de ${name}: ${n} ${n === 1 ? "conhecido" : "conhecidos"}`,
    useSelected: "Para a pessoa escolhida",
    useSelectedTitle: "Rever os antepassados da pessoa escolhida agora",
    generation: (g: number) =>
      g === 1 ? "Pais" : g === 2 ? "Avós" : g === 3 ? "Bisavós" : `${g}.ª geração`,
    generationShort: (g: number) => (g === 0 ? "pessoa inicial" : `${g}.ª geração de antepassados`),
    listLabel: "Mostrar",
    lists: {
      ends: "Onde terminam as linhas",
      no_birth_date: "Sem data de nascimento",
      no_birth_place: "Sem local de nascimento",
      no_death_date: "Sem data de óbito",
      no_sources: "Sem fonte",
      no_birth_source: "Nascimento sem fonte",
      no_marriage_source: "Casamento sem fonte",
      no_death_source: "Óbito sem fonte",
      no_source_image: "Fonte sem imagem",
      repeated: "Antepassados repetidos",
    },
    missingBoth: "faltam pai e mãe",
    missingFather: "falta o pai",
    missingMother: "falta a mãe",
    tip: (year: number | null, place: string, archive: string | null) => {
      const b = born(year, place, "n.");
      if (archive) return `Procure os pais nos registos paroquiais: ${archive}${b ? ` (${b})` : ""}.`;
      if (b) return `${b}.`;
      return "Preencha a data e o local de nascimento para saber onde procurar.";
    },
    noEnds: "Todas as linhas chegam à geração mais distante analisada.",
    repeatedItem: (slots: number, g: number) => `${slots}× na árvore de costados, primeiro na geração ${g}`,
    noRepeated: "Nenhum antepassado aparece mais de uma vez na árvore de costados.",
    collapse: (pct: number, repeated: number, known: number) =>
      `Implexo: ${pct} % (${repeated} de ${known} posições conhecidas são ocupadas por antepassados repetidos)`,
    repeatedTitle: (n: number) => `Repetidos: ${n}`,
    allFilled: "Todos os antepassados têm este dado preenchido.",
    allSourced: "Não falta aqui nenhuma fonte.",
    allImages: "Todos os registos das fontes têm imagem.",
    generalSource: "tem uma fonte geral",
    wholePerson: "pessoa inteira",
    showCard: "Mostrar a ficha da pessoa",
    hint: "Um antepassado que aparece várias vezes (casamentos entre parentes) conta em cada posição. O botão Pesquisar online na ficha também mostra onde estão os registos.",
  },
});
