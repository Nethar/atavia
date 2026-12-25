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
    /** Popisek u dítěte na kartě rodiče: syn, dcera, neznámé pohlaví. */
    child: {
      adopted: ["adoptivní syn", "adoptivní dcera", "adoptivní dítě"],
      step: ["nevlastní syn", "nevlastní dcera", "nevlastní dítě"],
      foster: ["syn v pěstounské péči", "dcera v pěstounské péči", "dítě v pěstounské péči"],
    } as Record<string, string[]>,
    relations: { birth: "vlastní", adopted: "adoptivní", step: "nevlastní", foster: "pěstounský" },
    /** Slovo za „otec“ nebo „matka“ u rodiče, kterého zatím nepotvrzuje pramen, a jeho volba v nabídce. */
    unverified: "neověřeno",
    unverifiedChoice: "Neověřeno",
    addOther: "Přidat další rodiče",
    /** Řádek pod rodiči, je-li na místě otce jen adoptivní, nevlastní nebo pěstoun. */
    addOwnFather: "Přidat vlastního otce",
    ownFatherUnknown: "vlastní otec neznámý",
    ownFatherUnknownTitle: "Zapsat, že vlastní otec je neznámý, ne jen nevyplněný",
  },
  sk: {
    heading: { father: "Vzťah dieťaťa k otcovi", mother: "Vzťah dieťaťa k matke" },
    father: { adopted: "adoptívny otec", step: "nevlastný otec", foster: "pestún" } as Record<string, string>,
    mother: { adopted: "adoptívna matka", step: "nevlastná matka", foster: "pestúnka" } as Record<string, string>,
    child: {
      adopted: ["adoptívny syn", "adoptívna dcéra", "adoptívne dieťa"],
      step: ["nevlastný syn", "nevlastná dcéra", "nevlastné dieťa"],
      foster: ["syn v pestúnskej starostlivosti", "dcéra v pestúnskej starostlivosti", "dieťa v pestúnskej starostlivosti"],
    } as Record<string, string[]>,
    relations: { birth: "vlastný", adopted: "adoptívny", step: "nevlastný", foster: "pestúnsky" },
    unverified: "neoverené",
    unverifiedChoice: "Neoverené",
    addOther: "Pridať ďalších rodičov",
    addOwnFather: "Pridať vlastného otca",
    ownFatherUnknown: "vlastný otec neznámy",
    ownFatherUnknownTitle: "Zapísať, že vlastný otec je neznámy, nie len nevyplnený",
  },
  en: {
    heading: { father: "Child’s relationship to father", mother: "Child’s relationship to mother" },
    father: { adopted: "adoptive father", step: "stepfather", foster: "foster father" } as Record<string, string>,
    mother: { adopted: "adoptive mother", step: "stepmother", foster: "foster mother" } as Record<string, string>,
    child: {
      adopted: ["adopted son", "adopted daughter", "adopted child"],
      step: ["stepson", "stepdaughter", "stepchild"],
      foster: ["foster son", "foster daughter", "foster child"],
    } as Record<string, string[]>,
    relations: { birth: "birth", adopted: "adopted", step: "step", foster: "foster" },
    unverified: "unverified",
    unverifiedChoice: "Unverified",
    addOther: "Add another set of parents",
    addOwnFather: "Add birth father",
    ownFatherUnknown: "birth father unknown",
    ownFatherUnknownTitle: "Record that the birth father is unknown, not just missing",
  },
  de: {
    heading: { father: "Verhältnis des Kindes zum Vater", mother: "Verhältnis des Kindes zur Mutter" },
    father: { adopted: "Adoptivvater", step: "Stiefvater", foster: "Pflegevater" } as Record<string, string>,
    mother: { adopted: "Adoptivmutter", step: "Stiefmutter", foster: "Pflegemutter" } as Record<string, string>,
    child: {
      adopted: ["Adoptivsohn", "Adoptivtochter", "Adoptivkind"],
      step: ["Stiefsohn", "Stieftochter", "Stiefkind"],
      foster: ["Pflegesohn", "Pflegetochter", "Pflegekind"],
    } as Record<string, string[]>,
    relations: { birth: "leiblich", adopted: "adoptiert", step: "Stiefkind", foster: "Pflegekind" },
    unverified: "ungeprüft",
    unverifiedChoice: "Ungeprüft",
    addOther: "Weitere Eltern hinzufügen",
    addOwnFather: "Leiblichen Vater hinzufügen",
    ownFatherUnknown: "leiblicher Vater unbekannt",
    ownFatherUnknownTitle: "Eintragen, dass der leibliche Vater unbekannt ist, nicht nur nicht erfasst",
  },
  pl: {
    heading: { father: "Relacja dziecka z ojcem", mother: "Relacja dziecka z matką" },
    father: { adopted: "ojciec adopcyjny", step: "ojczym", foster: "ojciec zastępczy" } as Record<string, string>,
    mother: { adopted: "matka adopcyjna", step: "macocha", foster: "matka zastępcza" } as Record<string, string>,
    child: {
      adopted: ["syn adoptowany", "córka adoptowana", "dziecko adoptowane"],
      step: ["pasierb", "pasierbica", "dziecko partnera"],
      foster: ["syn w pieczy zastępczej", "córka w pieczy zastępczej", "dziecko w pieczy zastępczej"],
    } as Record<string, string[]>,
    relations: { birth: "biologiczna", adopted: "adopcyjna", step: "przybrana", foster: "zastępcza" },
    unverified: "niepotwierdzone",
    unverifiedChoice: "Niepotwierdzone",
    addOther: "Dodaj innych rodziców",
    addOwnFather: "Dodaj ojca biologicznego",
    ownFatherUnknown: "ojciec biologiczny nieznany",
    ownFatherUnknownTitle: "Zapisz, że ojciec biologiczny jest nieznany, a nie tylko niewpisany",
  },
  fr: {
    heading: { father: "Lien de l’enfant avec le père", mother: "Lien de l’enfant avec la mère" },
    father: { adopted: "père adoptif", step: "beau-père", foster: "père d’accueil" } as Record<string, string>,
    mother: { adopted: "mère adoptive", step: "belle-mère", foster: "mère d’accueil" } as Record<string, string>,
    child: {
      adopted: ["fils adoptif", "fille adoptive", "enfant adopté"],
      step: ["beau-fils", "belle-fille", "enfant du conjoint"],
      foster: ["fils en placement familial", "fille en placement familial", "enfant en placement familial"],
    } as Record<string, string[]>,
    relations: { birth: "biologique", adopted: "adoptif", step: "par alliance", foster: "placement familial" },
    unverified: "non vérifié",
    unverifiedChoice: "Non vérifié",
    addOther: "Ajouter d’autres parents",
    addOwnFather: "Ajouter le père biologique",
    ownFatherUnknown: "père biologique inconnu",
    ownFatherUnknownTitle: "Indiquer que le père biologique est inconnu, et pas seulement non renseigné",
  },
  pt: {
    heading: { father: "Relação da criança com o pai", mother: "Relação da criança com a mãe" },
    father: { adopted: "pai adotivo", step: "padrasto", foster: "pai de acolhimento" } as Record<string, string>,
    mother: { adopted: "mãe adotiva", step: "madrasta", foster: "mãe de acolhimento" } as Record<string, string>,
    child: {
      adopted: ["filho adotivo", "filha adotiva", "criança adotiva"],
      step: ["enteado", "enteada", "criança do cônjuge"],
      foster: ["filho de acolhimento", "filha de acolhimento", "criança de acolhimento"],
    } as Record<string, string[]>,
    relations: { birth: "biológica", adopted: "adotiva", step: "por afinidade", foster: "de acolhimento" },
    unverified: "não verificado",
    unverifiedChoice: "Não verificado",
    addOther: "Adicionar outros pais",
    addOwnFather: "Adicionar pai biológico",
    ownFatherUnknown: "pai biológico desconhecido",
    ownFatherUnknownTitle: "Registar que o pai biológico é desconhecido, e não apenas por preencher",
  },
});
