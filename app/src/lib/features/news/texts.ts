// Texty okna Co přibylo (nabídka Přehledy).
import { localized, pluralCs } from "$lib/i18n";
import type { Gain, NewsSummary } from "./types";

export const tx = localized({
  cs: {
    menu: "Co přibylo…",
    menuTitle: "Nalezení předci a nově doložené údaje za poslední dny ve zjednodušeném stromu",
    title: "Co přibylo",
    period: "Za jak dlouho",
    days: (n: number) => (n === 1 ? "Poslední den" : `${n} ${pluralCs(n, "den", "dny", "dnů")}`),
    ancestorsOf: "Předci osoby",
    since: (when: string) => `Porovnáno se zálohou z ${when}.`,
    sinceShorter: (when: string) => `Starší záloha není, porovnáno s nejstarší z ${when}.`,
    noBackup: "Rodokmen zatím nemá zálohu, se kterou by šel porovnat. Atavia ji dělá sama při otevření a během práce, zkuste to později. Přenosná verze zálohy nedělá.",
    noPerson: "Nejdřív vyberte v seznamu osobu, jejíž předky chcete vidět.",
    loading: "Porovnávám se zálohou…",
    nothing: "Za tuto dobu nic nepřibylo.",
    nothingInTree: "U předků nic nepřibylo, jen u dalších lidí v seznamu vpravo.",
    summary: (s: NewsSummary) =>
      [
        s.ancestors && `${s.ancestors} ${pluralCs(s.ancestors, "nový přímý předek", "noví přímí předci", "nových přímých předků")}`,
        s.people && `${s.people} ${pluralCs(s.people, "nový člověk", "noví lidé", "nových lidí")} celkem`,
        s.records && `${s.records} ${pluralCs(s.records, "nově doložený údaj", "nově doložené údaje", "nově doložených údajů")}`,
        s.facts && `${s.facts} ${pluralCs(s.facts, "doplněný údaj", "doplněné údaje", "doplněných údajů")}`,
      ]
        .filter(Boolean)
        .join(", "),
    others: (n: number) => `+ ${n} ${pluralCs(n, "další člověk", "další lidé", "dalších lidí")}`,
    othersTitle: "Lidé mimo nakreslené předky, u kterých něco přibylo",
    newPeople: (n: number) => `Noví lidé (${n})`,
    newFacts: (n: number) => `Nové údaje (${n})`,
    showAll: (n: number) => `Ukázat všech ${n}`,
    gains: { record: "přibyl zápis", filled: "nový údaj", verified: "už není k ověření" } satisfies Record<Gain, string>,
    gainTip: (g: Gain) => ({ record: "Nově: přibyl zápis.", filled: "Nově: údaj dřív nebyl známý.", verified: "Nově: údaj už není k ověření." })[g],
    shorten: "Zkrátit řady známých předků",
    shortenTitle: "Místo dlouhé řady předků, u kterých se nic nezměnilo, ukáže jen počet generací",
    fold: (n: number) => `… ${n} ${pluralCs(n, "generace", "generace", "generací")}`,
    more: (n: number) => `+ ${n} ${pluralCs(n, "další předek", "další předci", "dalších předků")}`,
    unfold: "Kliknutím rozbalíte.",
    newTag: "nový",
    joinedTag: "nově připojený",
    verifiedTag: "ověřený",
    twoWays: (name: string, through: string[]) => `${name}: předek ${through.length}×, přes děti ${through.join(", ")}`,
    legend: {
      new: "nový přímý předek",
      unverified: "nový, k ověření",
      gained: "známý předek, nový údaj",
      known: "známe z dřívějška",
    },
    docTitle: (since: string) => `Co přibylo od ${since}`,
    onlyChanged: "Obrázek ukazuje jen větve, kde něco přibylo.",
    saveImage: "Uložit obrázek…",
    saved: "Obrázek je uložený.",
    help: "Tažením posunete, kolečkem s {{Mod}} přiblížíte. Kliknutím na osobu otevřete její kartu.",
  },
});
