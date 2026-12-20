// Texty řádku „Rodiče jsou příbuzní“ na kartě osoby.
import { localized } from "$lib/i18n";

/** Výčet jmen: „A“, „A a B“, „A, B a C“. */
const list = (names: string[], and: string) =>
  names.length < 2 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} ${and} ${names.at(-1)}`;

export const tx = localized({
  cs: {
    /** Řádek na kartě: otec je matce „bratranec“, matka otci „sestřenice“; předci jsou jména s rokem narození. */
    line: (fatherIs: string, motherIs: string, ancestors: string[], more: boolean) =>
      `Rodiče jsou příbuzní: ${fatherIs === motherIs ? fatherIs : `${fatherIs} a ${motherIs}`}, ` +
      `${ancestors.length > 1 ? "společní předci" : "společný předek"} ${list(ancestors, "a")}${more ? " a další" : ""}`,
    title: "Ukázat cestu mezi rodiči v okně Příbuzní a vztahy",
  },
  sk: {
    line: (fatherIs: string, motherIs: string, ancestors: string[], more: boolean) =>
      `Rodičia sú príbuzní: ${fatherIs === motherIs ? fatherIs : `${fatherIs} a ${motherIs}`}, ` +
      `${ancestors.length > 1 ? "spoloční predkovia" : "spoločný predok"} ${list(ancestors, "a")}${more ? " a ďalší" : ""}`,
    title: "Ukázať cestu medzi rodičmi v okne Príbuzní a vzťahy",
  },
  en: {
    line: (fatherIs: string, motherIs: string, ancestors: string[], more: boolean) =>
      `The parents are related: ${fatherIs === motherIs ? `${fatherIs}s` : `${fatherIs} and ${motherIs}`}, ` +
      `${ancestors.length > 1 ? "common ancestors" : "common ancestor"} ${list(ancestors, "and")}${more ? " and others" : ""}`,
    title: "Show how the parents are related in the Relatives window",
  },
  de: {
    line: (fatherIs: string, motherIs: string, ancestors: string[], more: boolean) =>
      `Die Eltern sind verwandt: ${fatherIs === motherIs ? fatherIs : `${fatherIs} und ${motherIs}`}, ` +
      `${ancestors.length > 1 ? "gemeinsame Vorfahren" : "gemeinsamer Vorfahr"} ${list(ancestors, "und")}${more ? " und weitere" : ""}`,
    title: "Verwandtschaft der Eltern im Fenster Verwandte und Beziehungen zeigen",
  },
  pl: {
    line: (fatherIs: string, motherIs: string, ancestors: string[], more: boolean) =>
      `Rodzice są spokrewnieni: ${fatherIs === motherIs ? fatherIs : `${fatherIs} i ${motherIs}`}, ` +
      `${ancestors.length > 1 ? "wspólni przodkowie" : "wspólny przodek"} ${list(ancestors, "i")}${more ? " i inni" : ""}`,
    title: "Pokaż pokrewieństwo rodziców w oknie Krewni i pokrewieństwo",
  },
  fr: {
    line: (fatherIs: string, motherIs: string, ancestors: string[], more: boolean) =>
      `Les parents sont apparentés : ${fatherIs === motherIs ? fatherIs : `${fatherIs} et ${motherIs}`}, ` +
      `${ancestors.length > 1 ? "ancêtres communs" : "ancêtre commun"} ${list(ancestors, "et")}${more ? " et d’autres" : ""}`,
    title: "Montrer le lien entre les parents dans la fenêtre Parenté et liens",
  },
  pt: {
    line: (fatherIs: string, motherIs: string, ancestors: string[], more: boolean) =>
      `Os pais são parentes: ${fatherIs === motherIs ? fatherIs : `${fatherIs} e ${motherIs}`}, ` +
      `${ancestors.length > 1 ? "antepassados comuns" : "antepassado comum"} ${list(ancestors, "e")}${more ? " e outros" : ""}`,
    title: "Mostrar o parentesco dos pais na janela Parentes e parentesco",
  },
});
