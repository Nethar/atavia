// Texty importu GEDCOM.
import { localized, pluralCs, pluralPl } from "$lib/i18n";

export const tx = localized({
  cs: {
    menu: "Nový rodokmen z GEDCOM…",
    menuTitle: "Načíst rodokmen z jiného programu (GEDCOM 5.5, 5.5.1, 7.0, GEDZIP)",
    title: "Import GEDCOM",
    allFiles: "Všechny soubory",
    loaded: (people: number, warnings: number) =>
      `${pluralCs(people, "Načtena", "Načteny", "Načteno")} ${people} ${pluralCs(people, "osoba", "osoby", "osob")}.${warnings ? ` Upozornění: ${warnings} (Rodokmen → Údaje o rodokmenu).` : ""}`,
    intro:
      "Načte rodokmen z jiného programu ve formátu GEDCOM (verze 5.5, 5.5.1 i 7.0, také balíček GEDZIP s fotkami). Otevře se jako nový rodokmen; původní soubor zůstane beze změny.",
    mediaAsLinks: "fotky a soubory jen jako odkazy na soubory na disku",
    keepIds: "převzít identifikátory osob ze souboru",
    marriedSurnames: "vdaným ženám, které mají v souboru jen rodné příjmení, doplnit příjmení po manželovi",
    loading: "Načítám…",
    busy: "Načítám rodokmen, u velkých souborů to může chvíli trvat…",
    choose: "Vybrat soubor…",
  },
  sk: {
    menu: "Nový rodokmeň z GEDCOM…",
    menuTitle: "Načítať rodokmeň z iného programu (GEDCOM 5.5, 5.5.1, 7.0, GEDZIP)",
    title: "Import GEDCOM",
    allFiles: "Všetky súbory",
    loaded: (people, warnings) =>
      `${pluralCs(people, "Načítaná", "Načítané", "Načítaných")} ${people} ${pluralCs(people, "osoba", "osoby", "osôb")}.${warnings ? ` Upozornenia: ${warnings} (Rodokmeň → Údaje o rodokmeni).` : ""}`,
    intro:
      "Načíta rodokmeň z iného programu vo formáte GEDCOM (verzie 5.5, 5.5.1 aj 7.0, aj balík GEDZIP s fotografiami). Otvorí sa ako nový rodokmeň; pôvodný súbor zostane bez zmeny.",
    mediaAsLinks: "fotografie a súbory len ako odkazy na súbory na disku",
    keepIds: "prevziať identifikátory osôb zo súboru",
    marriedSurnames: "vydatým ženám, ktoré majú v súbore len rodné priezvisko, doplniť priezvisko po manželovi",
    loading: "Načítavam…",
    busy: "Načítavam rodokmeň, pri veľkých súboroch to môže chvíľu trvať…",
    choose: "Vybrať súbor…",
  },
  en: {
    menu: "New family tree from GEDCOM…",
    menuTitle: "Load a family tree from another program (GEDCOM 5.5, 5.5.1, 7.0, GEDZIP)",
    title: "Import GEDCOM",
    allFiles: "All files",
    loaded: (people, warnings) =>
      `Loaded ${people} ${people === 1 ? "person" : "people"}.${warnings ? ` Warnings: ${warnings} (Tree → Tree details).` : ""}`,
    intro:
      "Loads a family tree from another program in GEDCOM format (versions 5.5, 5.5.1 and 7.0, as well as GEDZIP packages with photos). It opens as a new tree; the original file stays unchanged.",
    mediaAsLinks: "keep photos and files as links to files on disk",
    keepIds: "keep the person IDs from the file",
    marriedSurnames: "fill in the husband’s surname for married women who only have a birth surname in the file",
    loading: "Loading…",
    busy: "Loading the family tree, large files can take a while…",
    choose: "Choose file…",
  },
  de: {
    menu: "Neuer Stammbaum aus GEDCOM…",
    menuTitle: "Stammbaum aus einem anderen Programm einlesen (GEDCOM 5.5, 5.5.1, 7.0, GEDZIP)",
    title: "GEDCOM-Import",
    allFiles: "Alle Dateien",
    loaded: (people, warnings) =>
      `${people} ${people === 1 ? "Person" : "Personen"} eingelesen.${warnings ? ` Hinweise: ${warnings} (Stammbaum → Angaben zum Stammbaum).` : ""}`,
    intro:
      "Liest einen Stammbaum aus einem anderen Programm im GEDCOM-Format ein (Version 5.5, 5.5.1 und 7.0, auch GEDZIP-Pakete mit Fotos). Er wird als neuer Stammbaum geöffnet; die ursprüngliche Datei bleibt unverändert.",
    mediaAsLinks: "Fotos und Dateien nur als Verweise auf Dateien auf der Festplatte",
    keepIds: "Kennungen der Personen aus der Datei übernehmen",
    marriedSurnames: "verheirateten Frauen, für die nur der Geburtsname in der Datei steht, den Nachnamen des Ehemanns ergänzen",
    loading: "Wird eingelesen…",
    busy: "Stammbaum wird eingelesen, große Dateien können etwas dauern…",
    choose: "Datei wählen…",
  },
  fr: {
    menu: "Nouvel arbre depuis un GEDCOM…",
    menuTitle: "Importer un arbre d’un autre logiciel (GEDCOM 5.5, 5.5.1, 7.0, GEDZIP)",
    title: "Import GEDCOM",
    allFiles: "Tous les fichiers",
    loaded: (people, warnings) =>
      `${people} ${people > 1 ? "personnes importées" : "personne importée"}.${warnings ? ` Avertissements : ${warnings} (Arbre → Informations sur l’arbre).` : ""}`,
    intro:
      "Importe un arbre d’un autre logiciel au format GEDCOM (versions 5.5, 5.5.1 et 7.0, ainsi que les paquets GEDZIP avec photos). Il s’ouvre comme un nouvel arbre ; le fichier d’origine reste inchangé.",
    mediaAsLinks: "photos et fichiers seulement comme liens vers les fichiers du disque",
    keepIds: "reprendre les numéros des personnes du fichier",
    marriedSurnames: "compléter le nom du mari pour les femmes mariées dont le fichier n’indique que le nom de naissance",
    loading: "Importation…",
    busy: "Importation de l’arbre, les gros fichiers peuvent prendre un moment…",
    choose: "Choisir un fichier…",
  },
  pl: {
    menu: "Nowe drzewo z GEDCOM…",
    menuTitle: "Wczytaj drzewo z innego programu (GEDCOM 5.5, 5.5.1, 7.0, GEDZIP)",
    title: "Import GEDCOM",
    allFiles: "Wszystkie pliki",
    loaded: (people, warnings) =>
      `Wczytano ${people} ${pluralPl(people, "osobę", "osoby", "osób")}.${warnings ? ` Uwagi: ${warnings} (Drzewo → Informacje o drzewie).` : ""}`,
    intro:
      "Wczytuje drzewo z innego programu w formacie GEDCOM (wersje 5.5, 5.5.1 i 7.0, także pakiet GEDZIP ze zdjęciami). Otworzy się jako nowe drzewo; oryginalny plik pozostanie bez zmian.",
    mediaAsLinks: "zdjęcia i pliki tylko jako odnośniki do plików na dysku",
    keepIds: "przejmij identyfikatory osób z pliku",
    marriedSurnames: "zamężnym kobietom, które mają w pliku tylko nazwisko rodowe, uzupełnij nazwisko po mężu",
    loading: "Wczytywanie…",
    busy: "Wczytywanie drzewa, duże pliki mogą chwilę potrwać…",
    choose: "Wybierz plik…",
  },
  pt: {
    menu: "Nova árvore a partir de GEDCOM…",
    menuTitle: "Abrir uma árvore de outro programa (GEDCOM 5.5, 5.5.1, 7.0, GEDZIP)",
    title: "Importar GEDCOM",
    allFiles: "Todos os ficheiros",
    loaded: (people, warnings) =>
      `${people} ${people === 1 ? "pessoa importada" : "pessoas importadas"}.${warnings ? ` Avisos: ${warnings} (Árvore → Dados da árvore).` : ""}`,
    intro:
      "Importa uma árvore de outro programa no formato GEDCOM (versões 5.5, 5.5.1 e 7.0, também o pacote GEDZIP com fotografias). Abre-se como nova árvore; o ficheiro original fica inalterado.",
    mediaAsLinks: "fotografias e ficheiros só como ligações a ficheiros no disco",
    keepIds: "manter os identificadores das pessoas do ficheiro",
    marriedSurnames: "preencher o apelido do marido nas mulheres casadas que só têm no ficheiro o apelido de nascimento",
    loading: "A importar…",
    busy: "A importar a árvore, ficheiros grandes podem demorar um pouco…",
    choose: "Escolher ficheiro…",
  },
});
