// Texty volby „vztah dítěte k rodičům“ v nabídce pravého tlačítka u rodiče na kartě.
import { localized } from "$lib/i18n";

/** Vztahy dítěte k rodičům, jak je zapisuje jádro (`ChildRelation`). */
export const CHILD_RELATIONS = ["birth", "adopted", "step", "foster"] as const;

export const tx = localized({
  cs: {
    heading: { father: "Vztah dítěte k otci", mother: "Vztah dítěte k matce" },
    /** Popisek u jména, liší-li se vztah k otci a k matce. */
    father: { adopted: "adoptivní otec", step: "nevlastní otec", foster: "pěstoun" } as Record<string, string>,
    mother: { adopted: "adoptivní matka", step: "nevlastní matka", foster: "pěstounka" } as Record<string, string>,
    relations: { birth: "vlastní", adopted: "adoptivní", step: "nevlastní", foster: "pěstounský" },
    addOther: "Přidat další rodiče",
  },
  sk: {
    heading: { father: "Vzťah dieťaťa k otcovi", mother: "Vzťah dieťaťa k matke" },
    father: { adopted: "adoptívny otec", step: "nevlastný otec", foster: "pestún" } as Record<string, string>,
    mother: { adopted: "adoptívna matka", step: "nevlastná matka", foster: "pestúnka" } as Record<string, string>,
    relations: { birth: "vlastný", adopted: "adoptívny", step: "nevlastný", foster: "pestúnsky" },
    addOther: "Pridať ďalších rodičov",
  },
  en: {
    heading: { father: "Child’s relationship to father", mother: "Child’s relationship to mother" },
    father: { adopted: "adoptive father", step: "stepfather", foster: "foster father" } as Record<string, string>,
    mother: { adopted: "adoptive mother", step: "stepmother", foster: "foster mother" } as Record<string, string>,
    relations: { birth: "birth", adopted: "adopted", step: "step", foster: "foster" },
    addOther: "Add another set of parents",
  },
  de: {
    heading: { father: "Verhältnis des Kindes zum Vater", mother: "Verhältnis des Kindes zur Mutter" },
    father: { adopted: "Adoptivvater", step: "Stiefvater", foster: "Pflegevater" } as Record<string, string>,
    mother: { adopted: "Adoptivmutter", step: "Stiefmutter", foster: "Pflegemutter" } as Record<string, string>,
    relations: { birth: "leiblich", adopted: "adoptiert", step: "Stiefkind", foster: "Pflegekind" },
    addOther: "Weitere Eltern hinzufügen",
  },
  pl: {
    heading: { father: "Relacja dziecka z ojcem", mother: "Relacja dziecka z matką" },
    father: { adopted: "ojciec adopcyjny", step: "ojczym", foster: "ojciec zastępczy" } as Record<string, string>,
    mother: { adopted: "matka adopcyjna", step: "macocha", foster: "matka zastępcza" } as Record<string, string>,
    relations: { birth: "biologiczna", adopted: "adopcyjna", step: "przybrana", foster: "zastępcza" },
    addOther: "Dodaj innych rodziców",
  },
  fr: {
    heading: { father: "Lien de l’enfant avec le père", mother: "Lien de l’enfant avec la mère" },
    father: { adopted: "père adoptif", step: "beau-père", foster: "père d’accueil" } as Record<string, string>,
    mother: { adopted: "mère adoptive", step: "belle-mère", foster: "mère d’accueil" } as Record<string, string>,
    relations: { birth: "biologique", adopted: "adoptif", step: "par alliance", foster: "placement familial" },
    addOther: "Ajouter d’autres parents",
  },
  pt: {
    heading: { father: "Relação da criança com o pai", mother: "Relação da criança com a mãe" },
    father: { adopted: "pai adotivo", step: "padrasto", foster: "pai de acolhimento" } as Record<string, string>,
    mother: { adopted: "mãe adotiva", step: "madrasta", foster: "mãe de acolhimento" } as Record<string, string>,
    relations: { birth: "biológica", adopted: "adotiva", step: "por afinidade", foster: "de acolhimento" },
    addOther: "Adicionar outros pais",
  },
});
