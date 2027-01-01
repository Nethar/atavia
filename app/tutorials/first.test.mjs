// Ukázky k návodu „První rodokmen od začátku“ (napoveda/navod-prvni.html). Rodina je smyšlená.
import { readdirSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { By, byText, containing, driver, el, Key, modal, settled, useApp } from "../e2e/helpers.mjs";
import { film, scene, tidy } from "./camera.mjs";
import { freshStart } from "./family.mjs";
import { inLanguage } from "./lang.mjs";

const card = "//div[contains(@class,'card-editor')]";
const top = (xpath) => By.xpath(`(//*[@aria-modal])[last()]${xpath}`);
const event = (kind) => `${card}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;

useApp({ inlineCard: true });
inLanguage();

scene("příprava okna", async () => {
  // nový rodokmen se v testech ukládá sem; zbytek z minula by změnil jeho název na „Rodokmen (2)“
  const saved = path.join(os.tmpdir(), "atavia-e2e");
  try {
    for (const f of readdirSync(saved)) if (/^Rodokmen( \(\d+\))?\.atavia/.test(f)) rmSync(path.join(saved, f));
  } catch {
    // složka zatím není
  }
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  await freshStart();
  await tidy();
});

scene("navod-prvni-ja", async (name) => {
  const cam = await film(name);
  await cam.say("Klikněte na Nový rodokmen a zvolte, kam se má uložit.");
  await cam.click(byText("Nový rodokmen", "button"), { after: 300 });
  await el(By.xpath(`${card}//input[@placeholder='Jméno']`));
  await cam.refresh(500);
  await cam.say("Začněte sebou. Kurzor už čeká ve jméně.");
  await cam.look(By.xpath(`${card}//*[@data-pane='person']`));
  await cam.type("Petr");
  await cam.key(Key.TAB);
  await cam.type("Dvořák");
  await cam.key(Key.TAB);
  await cam.click(By.xpath(`${card}//label[contains(., 'muž')]`));
  await cam.look();
  await cam.say("Zapište datum a místo narození.");
  await cam.click(By.xpath(`${card}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`));
  await cam.look(By.xpath(event("Narození")));
  await cam.click(By.xpath(`(${event("Narození")}//input)[1]`));
  await cam.type("14.9.1968");
  await cam.key(Key.TAB);
  await cam.type("Jihlava");
  await cam.key(Key.TAB);
  await cam.look();
  await cam.say("Ukládat nemusíte, každá změna se uloží sama.");
  cam.poster();
  await cam.hold(1500);
  await cam.end();
});

/** Okno „Přidat …“: vyplní políčka podle jejich nápisu, první „Datum“ je narození. */
async function add(cam, fields) {
  await modal();
  await cam.refresh(200);
  await cam.look(top(""));
  for (const [label, text] of fields) {
    await cam.click(By.xpath(`((//*[@aria-modal])[last()]//input[starts-with(@placeholder,'${label}')])[1]`), { after: 250 });
    await cam.type(text);
  }
}
const confirm = (cam) => cam.click(top("//button[normalize-space(.)='Přidat']"), { after: 200 });

scene("navod-prvni-rodice", async (name) => {
  const cam = await film(name);
  await cam.say("Vpravo klikněte na + Přidat otce.");
  await cam.click(byText("+ Přidat otce", "button"));
  await cam.say("Příjmení je předvyplněné. Stačí i přibližný rok.");
  await add(cam, [["Jméno", "Josef"], ["Datum", "okolo 1940"]]);
  await confirm(cam);
  await cam.look();
  await cam.say("Stejně přidejte matku.");
  await cam.click(byText("+ Přidat matku", "button"));
  await add(cam, [["Jméno", "Eva"], ["Rodné příjmení", "Horáková"]]);
  await cam.say("Rodné příjmení si zapište vždy, povede k dalším předkům.");
  cam.poster();
  await cam.hold(1000);
  await confirm(cam);
  await cam.look();
  await cam.hold(800);
  await cam.end();
});

scene("navod-prvni-strom", async (name) => {
  const cam = await film(name);
  await cam.say("Přepněte na Strom. Rodina se kreslí sama.");
  await cam.click(By.css("[data-view=tree]"), { after: 1200 });
  await settled();
  await cam.look(...(await driver.findElements(By.css("svg g.node"))));
  await cam.say("Prarodiče přidáte rovnou tady: vyberte otce a klikněte na + nad ním.");
  await cam.click(By.xpath("//*[local-name()='g'][contains(@class,'node')][.//*[local-name()='text'][contains(.,'Josef')]]"));
  await cam.click(By.css('svg g[data-hover-add="parent"] circle, svg g[data-add="parent"] circle'), { after: 200 });
  await add(cam, [["Jméno", "Karel"], ["Datum", "1912"]]);
  await confirm(cam);
  await settled();
  await cam.refresh(300);
  await cam.look(...(await driver.findElements(By.css("svg g.node"))));
  await cam.say("Strom roste s každým dalším jménem.");
  cam.poster();
  await cam.hold(1500);
  await cam.end();
});
