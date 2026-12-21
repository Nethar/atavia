// Texty volby „vztah dítěte k rodičům“ v nabídce pravého tlačítka u rodiče na kartě.
import { localized } from "$lib/i18n";

/** Vztahy dítěte k rodičům, jak je zapisuje jádro (`ChildRelation`). */
export const CHILD_RELATIONS = ["birth", "adopted", "step", "foster"] as const;

export const tx = localized({
  cs: {
    heading: "Vztah dítěte k rodičům",
    relations: { birth: "vlastní", adopted: "adoptivní", step: "nevlastní", foster: "pěstounský" },
    addOther: "Přidat další rodiče",
  },
  sk: {
    heading: "Vzťah dieťaťa k rodičom",
    relations: { birth: "vlastný", adopted: "adoptívny", step: "nevlastný", foster: "pestúnsky" },
    addOther: "Pridať ďalších rodičov",
  },
  en: {
    heading: "Child’s relationship to parents",
    relations: { birth: "birth", adopted: "adopted", step: "step", foster: "foster" },
    addOther: "Add another set of parents",
  },
  de: {
    heading: "Verhältnis des Kindes zu den Eltern",
    relations: { birth: "leiblich", adopted: "adoptiert", step: "Stiefkind", foster: "Pflegekind" },
    addOther: "Weitere Eltern hinzufügen",
  },
  pl: {
    heading: "Relacja dziecka z rodzicami",
    relations: { birth: "biologiczna", adopted: "adopcyjna", step: "przybrana", foster: "zastępcza" },
    addOther: "Dodaj innych rodziców",
  },
  fr: {
    heading: "Lien de l’enfant avec les parents",
    relations: { birth: "biologique", adopted: "adoptif", step: "par alliance", foster: "placement familial" },
    addOther: "Ajouter d’autres parents",
  },
  pt: {
    heading: "Relação da criança com os pais",
    relations: { birth: "biológica", adopted: "adotiva", step: "por afinidade", foster: "de acolhimento" },
    addOther: "Adicionar outros pais",
  },
});
