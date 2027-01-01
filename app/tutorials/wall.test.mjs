// Ukázky k návodu „Strom na zeď a pro rodinu“ (napoveda/navod-strom.html). Rodina je smyšlená (family.mjs).
import { mkdtempSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { By, byText, click, containing, driver, el, Key, modal, settled, useApp } from "../e2e/helpers.mjs";
import { film, scene, tidy, wait } from "./camera.mjs";
import { listed, openFamily } from "./family.mjs";
import { inLanguage } from "./lang.mjs";

const top = (xpath) => By.xpath(`(//*[@aria-modal])[last()]${xpath}`);
const button = (text) => top(`//button[normalize-space(.)='${text}']`);

useApp({ inlineCard: true });
inLanguage();

scene("příprava rodokmenu", async () => {
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  await openFamily();
  await click(listed("Jaroslav", "Dvořák"));
  await el(containing("Jaroslav", "h1"));
  await tidy();
});

scene("navod-strom-plakat", async (name) => {
  const cam = await film(name);
  await cam.say("Vyberte osobu, od které má strom vést, a otevřete Strom.");
  await cam.click(By.css("[data-view=tree]"), { after: 900 });
  await cam.click(By.css('button[data-mode="ancestors"]'));
  await cam.click(By.xpath("//button[@role='menuitem'][contains(., 'Všichni předci')]"), { after: 1200 });
  await cam.say("Celý strom ukáže, co se na papír dostane.");
  await cam.click(byText("Celý strom", "button"), { after: 1500 });
  await cam.say("Klikněte na Tisk a export…");
  await cam.click(By.css("[data-tree-print]"), { after: 200 });
  await modal();
  await cam.refresh(300);
  await cam.look(top(""));
  await cam.say("Nahoře zvolte PDF, soubor pro copy centrum.");
  await cam.click(top("//label[normalize-space(.)='PDF']"), { after: 900 });
  await cam.say("Na zeď vyberte Plakát: jednu velkou stránku pro copy centrum.");
  await cam.click(top("//label[contains(.,'Plakát')]"), { after: 1200 });
  cam.poster();
  await cam.say("Velikost určuje, jak velké bude písmo i celý plakát.");
  await cam.hold(1500);
  await cam.say("Uložte PDF a pošlete ho k vytištění.");
  await cam.point(button("Uložit PDF…"), 1800);
  await cam.end();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await wait(400);
});

scene("navod-strom-vejir", async (name) => {
  const cam = await film(name);
  await cam.say("Hezký dárek je i vějíř předků.");
  await cam.click(byText("Vějíř", "button"), { after: 1500 });
  await cam.say("V Nastavení zvolíte jeho tvar a barvy.");
  await cam.click(By.css("[data-fan-settings], [data-tree-settings]"), { after: 1800 });
  cam.poster();
  await cam.hold(1500);
  await cam.say("Vytisknete ho stejně jako strom.");
  await cam.point(By.css("[data-tree-print]"), 1800);
  await cam.end();
});

scene("navod-strom-mobil", async (name) => {
  const file = path.join(mkdtempSync(path.join(os.tmpdir(), "atavia-mobil-")), "Dvořákovi.html");
  await driver.executeScript("window.__webSave = arguments[0]", file);
  const cam = await film(name);
  await cam.say("Rodině pošlete jeden soubor do mobilu: Tisk a export, Webové stránky…");
  await cam.click(By.xpath("//*[@role='menubar']//button[contains(@class,'top')][normalize-space(text()[1])='Tisk a export']"));
  await cam.click(By.xpath("//*[@role='menu']/button[@role='menuitem'][contains(.,'Webové stránky…')]"), { after: 200 });
  await modal();
  await cam.refresh(300);
  await cam.look(top(""));
  await cam.hold(800);
  await cam.say("Na kartě Soukromí rozhodněte, co má být u žijících skryté.");
  await cam.click(button("Soukromí"), { after: 1800 });
  cam.poster();
  await cam.say("Klikněte na Uložit… a vyberte Jeden soubor k poslání…");
  await cam.click(button("Uložit…"));
  await cam.click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Jeden soubor k poslání…"]'), { after: 200 });
  await el(containing("uložit do mobilu"));
  await cam.refresh(300);
  await cam.say("Hotový soubor pošlete e-mailem nebo přes chat.");
  await cam.hold(1500);
  await cam.end();
  await settled();
});
