// Dvojklik na osobu tam, kde se po prvním kliku obsah překreslí (strom, vějíř, mini strom na kartě):
// druhý klik patří osobě z prvního kliku, ať je pod myší mezitím kdokoli. Jeden klik ve stromu osobu jen označí.
import { after, test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, settled, useApp } from "./helpers.mjs";

// zvolený druh stromu nesmí ovlivnit další soubory testů
after(async () => {
  await driver?.executeScript("localStorage.removeItem('treeLook')").catch(() => {});
});

useApp();

async function addRelative(button, given) {
  await click(byText(button, "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

/** Střed prvku v okně. */
async function center(locator) {
  const e = await el(locator);
  return driver.executeScript(
    "const r = arguments[0].getBoundingClientRect(); return [Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2)]",
    e,
  );
}

/** Dva kliky myší na stejné místo s danou prodlevou. */
async function clickTwice([x, y], pause) {
  await driver.actions().move({ x, y }).click().pause(pause).click().perform();
}

async function clickAt([x, y]) {
  await driver.actions().move({ x, y }).click().perform();
}

const box = (given) => By.xpath(`//*[local-name()='g' and contains(@class,'node')][contains(., '${given}')]/*[local-name()='g' or local-name()='rect'][1]`);
const rootBox = (given) => By.xpath(`//*[local-name()='g' and contains(@class,'node') and contains(@class,'root')][contains(., '${given}')]`);
const heading = async () => (await el(By.css("h1"))).getText();

/** Poloha a zvětšení plochy stromu nebo vějíře. */
const place = () => driver.executeScript("return document.querySelector('.canvas > svg > g').getAttribute('transform')");
const openTree = () => click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));

test("dvojklik ve stromu otevře kartu a strom se nezmění", async () => {
  await newTreeWithPerson();
  await addRelative("+ Přidat otce", "Josef");
  await addRelative("+ Přidat matku", "Marie");
  await addRelative("+ Přidat dítě", "Karel");
  await openTree();
  await click(byText("Příbuzenstvo", "button"));
  await el(rootBox("Jan"));
  await settled();
  const before = await place();
  // zapíše každou změnu hlavní osoby: při dvojkliku se strom nesmí překreslit ani na chvíli
  await driver.executeScript(`
    window.__roots = [];
    new MutationObserver(() => {
      const r = document.querySelector('svg g.node.root');
      if (r && !r.textContent.includes('Jan')) window.__roots.push(r.textContent);
    }).observe(document.querySelector('.canvas > svg'), { subtree: true, childList: true, attributes: true });
  `);
  await clickTwice(await center(box("Josef")), 80);
  await el(containing("Josef Testovací", "h1"));
  await settled();
  assert.match(await heading(), /^Josef/);
  await openTree();
  await el(rootBox("Jan"));
  assert.equal(await place(), before);
  assert.deepEqual(await driver.executeScript("return window.__roots"), []);
});

test("pomalejší dvojklik otevře správnou kartu a strom zůstane", async () => {
  await clickTwice(await center(box("Josef")), 380);
  await el(containing("Josef Testovací", "h1"));
  await settled();
  assert.match(await heading(), /^Josef/);
  await openTree();
  await el(rootBox("Jan"));
});

const selectedBox = (given) => By.xpath(`//*[local-name()='g' and contains(@class,'node') and contains(@class,'selected')][contains(., '${given}')]`);
const FROM_HERE = By.css("[data-tree-from]");

test("jeden klik osobu jen označí, strom přestaví až Strom odsud", async () => {
  // z karty Jana vede strom od Jana a tlačítko u boxu není
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(., 'Jan')]"));
  await el(rootBox("Jan"));
  await gone(FROM_HERE);
  await settled();
  const before = await place();
  await clickAt(await center(box("Josef")));
  await el(selectedBox("Josef"));
  await el(FROM_HERE);
  await driver.sleep(700);
  await el(rootBox("Jan"));
  assert.equal(await place(), before);
  // klik na hlavní osobu označení vrátí
  await clickAt(await center(box("Jan")));
  await gone(FROM_HERE);
  await driver.sleep(600);

  await clickAt(await center(box("Josef")));
  await click(FROM_HERE);
  await el(rootBox("Josef"));
  await gone(FROM_HERE);
  await settled();

  // označení Marie a Zpět: znovu Josef a strom od něj; další Zpět vrátí strom od Jana
  await clickAt(await center(box("Marie")));
  await el(selectedBox("Marie"));
  await click(By.css('header button[title^="Zpět ("]'));
  await el(selectedBox("Josef"));
  await el(rootBox("Josef"));
  await click(By.css('header button[title^="Zpět ("]'));
  await el(rootBox("Jan"));
  await gone(FROM_HERE);

  // dál se pokračuje od Karla
  await settled();
  await clickAt(await center(box("Karel")));
  await click(FROM_HERE);
  await el(rootBox("Karel"));
});

test("dvojklik ve vějíři otevře kartu a vějíř se nezmění", async () => {
  await click(byText("Vějíř", "button"));
  await el(By.css('svg g.segment[data-number="4"]'));
  await settled();
  const before = await place();
  await clickTwice(await center(By.css('svg g.segment[data-number="4"] text')), 80);
  await el(containing("Josef Testovací", "h1"));
  await openTree();
  assert.match(await (await el(By.css('svg g.segment[data-number="1"]'))).getText(), /Karel/);
  assert.equal(await place(), before);
  await click(byText("Karta osoby", "button"));
});

test("dvojklik v mini stromu na kartě neotevře dalšího příbuzného", async () => {
  await click(By.xpath("//*[@data-mini='child'][contains(., 'Jan')]"));
  await el(containing("Jan Testovací", "h1"));
  await click(By.xpath("//*[@data-mini='child'][contains(., 'Karel')]"));
  await el(containing("Karel", "h1"));
  await settled();
  // na kartě Jana jsou v témže řádku jeho rodiče: vlevo od středu je otec Josef
  const [x, y] = await center(By.xpath("//*[@data-mini='parent'][contains(., 'Jan')]"));
  await clickTwice([x - 25, y], 300);
  await el(containing("Jan Testovací", "h1"));
  await settled();
  assert.match(await heading(), /^Jan/);
});
