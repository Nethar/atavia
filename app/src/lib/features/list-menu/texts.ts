// Texty nad seznamem osob: rozbalení a sbalení rodin a odkazy do Nastavení v nabídce řazení.
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    /** Tlačítka nad seznamem osob; rodina = nadpis s příjmením a lidé pod ním. */
    openAll: "Rozbalit vše",
    closeAll: "Sbalit vše",
    openAllTitle: "Ukázat všechny osoby pod jejich příjmením",
    closeAllTitle: "Ukázat jen příjmení s počtem osob; osoby se ukážou po klepnutí na příjmení",
    /** Odkazy dole v nabídce, otevřou Nastavení. */
    namesLink: "Jména žen…",
    colorsLink: "Barvy příbuzných…",
  },
  sk: {
    openAll: "Rozbaliť všetko",
    closeAll: "Zbaliť všetko",
    openAllTitle: "Ukázať všetky osoby pod ich priezviskom",
    closeAllTitle: "Ukázať len priezviská s počtom osôb; osoby sa ukážu po kliknutí na priezvisko",
    namesLink: "Mená žien…",
    colorsLink: "Farby príbuzných…",
  },
  en: {
    openAll: "Expand all",
    closeAll: "Collapse all",
    openAllTitle: "Show everyone under their surname",
    closeAllTitle: "Show only surnames with the number of people; click a surname to see its people",
    namesLink: "Women's names…",
    colorsLink: "Colours of relatives…",
  },
  de: {
    openAll: "Alle öffnen",
    closeAll: "Alle schließen",
    openAllTitle: "Alle Personen unter ihrem Nachnamen zeigen",
    closeAllTitle: "Nur Nachnamen mit der Zahl der Personen zeigen; ein Klick auf den Nachnamen zeigt die Personen",
    namesLink: "Frauennamen…",
    colorsLink: "Farben der Verwandten…",
  },
  pl: {
    openAll: "Rozwiń wszystko",
    closeAll: "Zwiń wszystko",
    openAllTitle: "Pokaż wszystkie osoby pod ich nazwiskiem",
    closeAllTitle: "Pokaż tylko nazwiska z liczbą osób; osoby pojawią się po kliknięciu nazwiska",
    namesLink: "Nazwiska kobiet…",
    colorsLink: "Kolory krewnych…",
  },
  fr: {
    openAll: "Tout déplier",
    closeAll: "Tout replier",
    openAllTitle: "Afficher toutes les personnes sous leur nom",
    closeAllTitle: "N’afficher que les noms avec le nombre de personnes ; cliquez sur un nom pour voir les personnes",
    namesLink: "Noms des femmes…",
    colorsLink: "Couleurs des parents…",
  },
  pt: {
    openAll: "Expandir tudo",
    closeAll: "Recolher tudo",
    openAllTitle: "Mostrar todas as pessoas sob o seu apelido",
    closeAllTitle: "Mostrar só os apelidos com o número de pessoas; clique num apelido para ver as pessoas",
    namesLink: "Nomes das mulheres…",
    colorsLink: "Cores dos parentes…",
  },
});
