// Snímky do nápovědy (site/img/<jazyk>/napoveda/*.webp); scénáře jsou v souborech vedle, spouští je shoot.sh.
//   HELP_SHOTS="window card"   jen vybrané soubory (jinak všechny)
//   HELP_ONLY="lista okno"     jen vybrané scény
import { readdirSync } from "node:fs";
import { test } from "node:test";
import { driver, useApp } from "../../e2e/helpers.mjs";
import { inLanguage } from "../lang.mjs";
import { closeAll, resize } from "./kit.mjs";

const list = (name) => process.env[name]?.split(/\s+/).filter(Boolean);
const files = list("HELP_SHOTS") ?? readdirSync(import.meta.dirname).filter((f) => f.endsWith(".mjs") && !/kit|trees|drawing|install|test/.test(f)).map((f) => f.slice(0, -4));
const only = list("HELP_ONLY");

useApp({ inlineCard: true });
inLanguage();
for (const file of files) {
  const scenes = (await import(`./${file}.mjs`)).default;
  for (const [name, play] of Object.entries(scenes))
    if (!only || only.includes(name))
      test(`${file}: ${name}`, async () => {
        await resize();
        try {
          await play();
        } finally {
          // další scéna začíná bez otevřených oken, i když se tahle nepovedla
          await driver.switchTo().defaultContent();
          await closeAll();
        }
      });
}
