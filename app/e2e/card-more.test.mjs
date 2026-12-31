// Karta osoby: tlačítka, kterými se o osobě něco dozvíte, a nabídka akcí „⋯ Další“ (i na pravém tlačítku na jménu).
import { test } from "node:test";
import { assert, By, byText, cardMore, click, clickSvg, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const nodes = async () => (await driver.findElements(By.css("svg g.node"))).length;
const items = async () => Promise.all((await driver.findElements(By.css('[role="menu"] button[role="menuitem"]'))).map((b) => b.getText()));

test("karta má Příbuzní a vztahy, Životopis, Hledat online a nabídku Další", async () => {
  await newTreeWithPerson();
  for (const label of ["Příbuzní a vztahy", "Životopis", "Hledat online", "Další"]) await el(byText(label, "button"));

  await click(By.css("button.more[aria-haspopup='menu']"));
  const list = await items();
  assert.deepEqual(list, [
    "Ukázat ve stromu",
    "Nastavit jako domovskou osobu",
    "Připnout",
    "Sloučit s jinou osobou…",
    "Shrnutí (text)…",
    "Formulář (PDF)…",
    "Video a obrázky…",
    "Smazat osobu",
  ]);
  assert.equal(await (await el(By.css('[role="menu"] .heading'))).getText(), "Tisk a export");
  await driver.actions().sendKeys("\uE00C").perform();
  await gone(By.css('[role="menu"] button[role="menuitem"]'));

  // pravé tlačítko na jménu otevře stejnou nabídku
  await driver.actions().contextClick(await el(By.css("section.person h1"))).perform();
  assert.deepEqual(await items(), list);
  await driver.actions().sendKeys("\uE00C").perform();

  // domovská osoba se nastaví i odsud a položka se změní na zrušení
  await cardMore("Nastavit jako domovskou osobu");
  await click(By.css("button.more[aria-haspopup='menu']"));
  await el(byText("Zrušit domovskou osobu", "button"));
  await driver.actions().sendKeys("\uE00C").perform();

  // Ukázat ve stromu přepne na strom od osoby
  await cardMore("Ukázat ve stromu");
  // druh stromu si program pamatuje (třeba vějíř z jiného testu)
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await nodes()) === 1, 10000);
});

test("pravé tlačítko ve stromu nastaví domovskou osobu a smaže osobu, strom zůstane", async () => {
  await clickSvg(await el(By.css('svg g[data-add="child"] circle')));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Petr");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await nodes()) === 2, 10000);

  // jen část jména: první písmeno se při rychlém psaní může zapsat malé
  const onPerson = async (name, label) => {
    const box = await el(By.xpath(`//*[name()='g'][contains(@class,'node')][contains(., '${name}')]//*[name()='rect']`));
    await driver.actions().contextClick(box).perform();
    await click(By.xpath(`//button[@role="menuitem"][normalize-space(.)="${label}"]`));
  };
  // domovská osoba je zatím Jan, u Petra se nabídne nastavení
  // nastavení se ukládá na pozadí a nabídka má text podle stavu při otevření, proto se počká,
  // až novou domovskou osobu ukáže tlačítko 🏠
  const setHome = async (name) => {
    await onPerson(name, "Nastavit jako domovskou osobu");
    await el(By.xpath(`//button[contains(@class,'home')][starts-with(@title,'Domovská osoba: ')][contains(@title,'${name}')]`));
  };
  await setHome("etr");
  await setHome("Jan");
  await onPerson("Jan", "Zrušit domovskou osobu");

  // smazání jiné osoby: strom zůstane otevřený a od téže osoby
  await onPerson("etr", "Smazat osobu");
  await driver.wait(async () => (await nodes()) === 1, 10000);
  await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(@class,'root')][contains(., 'Jan')]"));
  await click(By.css('button[title^="Zpět:"]'));
  await driver.wait(async () => (await nodes()) === 2, 10000);

  // smazání hlavní osoby: strom přejde na zbylou osobu
  await onPerson("Jan", "Smazat osobu");
  await driver.wait(async () => (await nodes()) === 1, 10000);
  await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(@class,'root')][contains(., 'etr')]"));
});
