// Dotazník pro příbuzné: vytvoření stránky dotazníku a načtení odpovědí zpět.
import { test } from "node:test";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, byText, click, containing, driver, el, gone, inModal, newTreeWithPerson, By, useApp, menu } from "./helpers.mjs";

useApp();

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "atavia-dotaznik-"));
const file = path.join(dir, "dotaznik.html");

test("Dotazník se uloží jako stránka a odpovědi se načtou zpět", async () => {
  await newTreeWithPerson();
  await menu("Tisk a export", "Dotazník pro příbuzné…");
  await el(containing("V dotazníku bude 1 osoba"));
  // Esc zmáčknutý v náhledu zavře okno stejně jako jinde
  await driver.switchTo().frame(await inModal(By.css("iframe")));
  await el(containing("Jan Testovací"));
  await driver.executeScript("setTimeout(() => dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })), 100)");
  await driver.switchTo().defaultContent();
  await gone(By.css("[aria-modal]"));
  await menu("Tisk a export", "Dotazník pro příbuzné…");
  await el(containing("V dotazníku bude 1 osoba"));
  await (await inModal(By.xpath(".//label[contains(., 'Vaše jméno')]/input"))).sendKeys("Martin");
  await (await inModal(By.xpath(".//label[contains(., 'Váš e-mail')]/input"))).sendKeys("martin@example.com");

  // náhled vedle voleb: osoba i právě napsané jméno, vyplňovat v něm nejde
  const frame = await inModal(By.css("iframe"));
  await driver.switchTo().frame(frame);
  await el(containing("tento dotazník vám posílá Martin."));
  await el(containing("Jan Testovací"));
  await el(containing("martin@example.com"));
  assert.equal(await driver.executeScript("return [...document.body.children].every((e) => e.inert || e.matches('script, style'))"), true);
  await driver.switchTo().defaultContent();

  await driver.executeScript(`window.__questionnaireSave = ${JSON.stringify(file)}`);
  await click(byText("Uložit dotazník…", "button"));
  await el(containing("Dotazník je uložený."));
  await click(byText("Zavřít", "button"));
  await gone(By.css("[aria-modal]"));

  const html = fs.readFileSync(file, "utf8");
  assert.match(html, /tento dotazník vám posílá Martin/);
  assert.match(html, /id="mail">Napsat e-mail</);
  assert.doesNotMatch(html, /questionnaire-escape/);
  const data = JSON.parse(html.match(/<script type="application\/json" id="q-data">(.*?)<\/script>/)[1]);
  assert.equal(data.persons.length, 1);
  const jan = data.persons[0];
  assert.equal(jan.name, "Jan Testovací");

  // odpověď, jakou by poslal dotazník: shrnutí a blok Base64
  const answers = {
    format: "atavia-dotaznik",
    v: 1,
    token: data.token,
    tree: data.tree_name,
    respondent: "Teta Věra",
    persons: [{ id: jan.id, name: jan.name, changes: { birth_date: { was: "", new: "1. 2. 1950" } }, note: "Hrál na housle." }],
    unions: [],
    added: [{ key: "n1", relation: "child", of: jan.id, family: null, sex: "F", given: "Eva", surname: "Testovací", birth_date: "1975" }],
    note: "",
  };
  const b64 = Buffer.from(JSON.stringify(answers), "utf8").toString("base64").match(/.{1,76}/g).join("\n");
  const text = `Odpovědi z dotazníku\n\n-----BEGIN ATAVIA-----\n${b64}\n-----END ATAVIA-----\n`;

  await menu("Soubor", "Importovat", "Odpovědi z dotazníku…");
  const area = await inModal(By.css("textarea"));
  await driver.executeScript(
    "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('input', { bubbles: true }));",
    area,
    text,
  );
  await click(byText("Načíst", "button"));
  await el(containing("Odpovědi od: Teta Věra"));
  await el(containing("Eva Testovací, * 1975"));
  await click(byText("Zapsat 3 změny", "button"));
  await gone(By.css("[aria-modal]"));
  await el(containing("1. 2. 1950"));
  await el(containing("Eva Testovací"));
});
