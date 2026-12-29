// Texty okna s velkými novinkami po aktualizaci.
import { localized } from "$lib/i18n";

/** Název a jedna až dvě věty ke každé novince; klíč je `id` z items.ts. */
type ItemTexts = Record<string, { title: string; text: string }>;

export const tx = localized({
  cs: {
    title: "Co je nového",
    inVersion: (v: string) => `Novinka ve verzi ${v}`,
    /** Počitadlo mezi šipkami. */
    counter: (i: number, n: number) => `${i} z ${n}`,
    newer: "Novější novinka",
    older: "Starší novinka",
    details: "Podrobnosti na webu",
  },
  sk: {
    title: "Čo je nové",
    inVersion: (v) => `Novinka vo verzii ${v}`,
    counter: (i, n) => `${i} z ${n}`,
    newer: "Novšia novinka",
    older: "Staršia novinka",
    details: "Podrobnosti na webe",
  },
  en: {
    title: "What’s new",
    inVersion: (v) => `New in version ${v}`,
    counter: (i, n) => `${i} of ${n}`,
    newer: "Newer feature",
    older: "Older feature",
    details: "Details on the website",
  },
  de: {
    title: "Was ist neu",
    inVersion: (v) => `Neu in Version ${v}`,
    counter: (i, n) => `${i} von ${n}`,
    newer: "Neuere Neuerung",
    older: "Ältere Neuerung",
    details: "Einzelheiten auf der Website",
  },
  pl: {
    title: "Co nowego",
    inVersion: (v) => `Nowość w wersji ${v}`,
    counter: (i, n) => `${i} z ${n}`,
    newer: "Nowsza nowość",
    older: "Starsza nowość",
    details: "Szczegóły na stronie",
  },
  fr: {
    title: "Nouveautés",
    inVersion: (v) => `Nouveau dans la version ${v}`,
    counter: (i, n) => `${i} sur ${n}`,
    newer: "Nouveauté plus récente",
    older: "Nouveauté plus ancienne",
    details: "Détails sur le site",
  },
  pt: {
    title: "Novidades",
    inVersion: (v) => `Novidade da versão ${v}`,
    counter: (i, n) => `${i} de ${n}`,
    newer: "Novidade mais recente",
    older: "Novidade mais antiga",
    details: "Detalhes no site",
  },
});

export const itemTexts = localized<ItemTexts>({ cs: {}, sk: {}, en: {}, de: {}, pl: {}, fr: {}, pt: {} });
