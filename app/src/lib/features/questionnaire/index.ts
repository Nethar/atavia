// Dotazník pro příbuzné: vytvoření (nabídka Tisk a export) a načtení odpovědí (Soubor › Importovat).
import type { Feature } from "../types";
import { tx } from "./texts";

export const feature: Feature = {
  id: "questionnaire",
  get label() {
    return tx().menu;
  },
  get title() {
    return tx().menuTitle;
  },
  menu: "export",
  load: () => import("./QuestionnaireDialog.svelte"),
};

export const moreFeatures: Feature[] = [
  {
    id: "questionnaire-answers",
    get label() {
      return tx().answersMenu;
    },
    get title() {
      return tx().answersMenuTitle;
    },
    menu: "file",
    load: () => import("./AnswersDialog.svelte"),
  },
];
