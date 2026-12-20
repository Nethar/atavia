// Dotazník pro příbuzné: vytvoření (nabídka Tisk a export) a načtení odpovědí (Soubor › Importovat).
import type { Feature } from "../types";
import AnswersDialog from "./AnswersDialog.svelte";
import QuestionnaireDialog from "./QuestionnaireDialog.svelte";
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
  component: QuestionnaireDialog,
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
    component: AnswersDialog,
  },
];
