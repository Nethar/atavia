// Snímky na web (site/img/*.webp) ze skutečného programu. Rodina je smyšlená.
// Každý snímek je jedna scéna; spouští je web/shoot.sh.
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { ancestorsTree, By, byText, click, containing, driver, el, settled, useApp } from "../../e2e/helpers.mjs";
import { button, inTop } from "../../e2e/records.mjs";
import { scene, tidy, wait } from "../camera.mjs";
import { listed, openFamily } from "../family.mjs";
import { inLanguage } from "../lang.mjs";

const OUT = process.env.WEB_SHOTS_OUT ?? "/tmp/atavia-web";

/** Uloží snímek okna, nebo jen jeho části (prvek a okraj kolem něj). */
async function shoot(name, target, margin = 0) {
  await settled();
  await wait(700);
  await driver.executeScript("document.activeElement?.blur()");
  writeFileSync(path.join(OUT, `${name}.png`), await driver.takeScreenshot(), "base64");
  const rect = target
    ? await driver.executeScript("const r = arguments[0].getBoundingClientRect(); return [r.x, r.y, r.right, r.bottom]", await el(target))
    : null;
  writeFileSync(path.join(OUT, `${name}.json`), JSON.stringify(rect && [rect[0] - margin, rect[1] - margin, rect[2] + margin, rect[3] + margin]));
}
const showList = async (on) => {
  const hidden = (await driver.findElements(By.css("[data-side-bar][data-list=hidden]"))).length > 0;
  if (hidden === on) await click(By.css("[data-list-toggle]"));
};
const person = async (given, surname) => {
  await showList(true);
  await click(By.css("[data-view=card]"));
  // v delším seznamu může být osoba pod okrajem
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", await el(listed(given, surname)));
  await click(listed(given, surname));
  await el(containing(given, "h1"));
};
/** Nastaví počet zobrazených generací (první počítadlo nad stromem). */
async function generations(n) {
  for (let i = 0; i < 20; i++) {
    const done = await driver.executeScript(
      `const s = document.querySelector(".toolbar .stepper"), now = Number(s.querySelector(".count").dataset.shown);
       const b = s.querySelectorAll("button")[now > arguments[0] ? 0 : 2];
       if (now === arguments[0] || b.disabled) return true; b.click(); return false`, n);
    await wait(500);
    if (done) return;
  }
}
const whole = async () => {
  await click(byText("Celý strom", "button"));
  await wait(1200);
};

useApp({ inlineCard: true });
inLanguage();

scene("příprava rodokmenu", async () => {
  mkdirSync(OUT, { recursive: true });
  await driver.manage().window().setRect({ width: 1280, height: 800 });
  await openFamily();
  await person("Jaroslav", "Dvořák");
  await tidy();
});

scene("dolozene", async (name) => {
  await click(By.css("[data-view=tree]"));
  await ancestorsTree();
  await click(By.css("[data-option=evidence]"));
  await generations(3);
  await showList(false);
  await whole();
  await shoot(name);
});

scene("vejir", async (name) => {
  await click(byText("Vějíř", "button"));
  await wait(1000);
  await generations(4);
  await whole();
  await shoot(name);
});

scene("rozrod", async (name) => {
  await person("Josef", "Dvořák");
  await click(By.css("[data-view=tree]"));
  await click(By.css('button[data-mode="descendants"]'));
  await wait(800);
  await showList(false);
  await whole();
  await shoot(name);
});

scene("karta", async (name) => {
  // širší okno, aby se vedle sebe vešly oba sloupce karty
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  await person("Jindřich", "Dvořák");
  await shoot(name);
});

scene("zivotopis", async (name) => {
  await click(byText("Životopis", "button"));
  await inTop(button("Zavřít"));
  // bez zaoblení, ať v rozích snímku neprosvítá okno pod ním
  await driver.executeScript("arguments[0].style.borderRadius = 0", await el(By.css("[aria-modal]")));
  await shoot(name, By.css("[aria-modal]"));
  await (await inTop(button("Zavřít"))).click();
});
