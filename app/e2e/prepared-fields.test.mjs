// Připravená políčka: křest s dvěma kmotry u narození, dva svědci u sňatku, úmrtí nového
// příbuzného až odkazem. Prázdná se neukládají. Syntetická data.
import { after, test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, modal, newTreeWithPerson, settingsField, useApp } from "./helpers.mjs";

after(async () => {
  await driver?.executeScript("localStorage.removeItem('preparedFields')").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
});

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const event = (kind, root = editor) =>
  `${root}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;
const summary = (kind) => By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='${kind}']]`);
const collapse = (kind) => click(By.xpath(`${event(kind)}//button[@title='Sbalit na jeden řádek']`));
const names = (root) =>
  driver.executeScript(
    "const x = document.evaluate(arguments[0], document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null); return Array.from({ length: x.snapshotLength }, (_, i) => x.snapshotItem(i).value)",
    `${root}//*[@data-detail]/input`,
  );
const count = async (by) => (await driver.findElements(by)).length;
const undo = () => driver.executeScript("return document.querySelector('button[title^=\"Zpět\"]')?.title ?? ''");
const offered = () => driver.executeScript("return [...document.querySelectorAll('.card-editor .events select option')].map((o) => o.textContent.trim())");
async function setPrepared(on) {
  await click(By.css("header button[title='Nastavení']"));
  await modal();
  const box = await settingsField("prepared-fields");
  if ((await box.isSelected()) !== on) await box.click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("křest se ukáže s rozbaleným narozením a prázdný nic nezmění", async () => {
  await newTreeWithPerson();
  await el(summary("Narození"));
  assert.equal(await count(By.xpath(event("Křest"))), 0, "na kartě není prázdný křest vidět");
  assert.ok((await offered()).includes("Křest"), "křest jde přidat z nabídky");
  const before = await undo();
  await click(summary("Narození"));
  await el(By.xpath(event("Křest")));
  assert.deepEqual(await names(event("Křest")), ["", ""]);
  await driver.sleep(900);
  await collapse("Narození");
  await gone(By.xpath(event("Křest")));
  assert.equal(await count(summary("Křest")), 0);
  await driver.sleep(900);
  assert.equal(await undo(), before, "prázdná políčka nejsou krok k vrácení");
});

test("kmotr v druhém políčku zůstane po uložení na místě a prázdný se neuloží", async () => {
  await click(summary("Narození"));
  await (await el(By.xpath(`${event("Narození")}//input[contains(@class,'date')]`))).sendKeys("3.2.1890", Key.TAB);
  await el(byText("✓ Uloženo", "div"));
  await driver.sleep(900); // záhlaví karty se s rokem narození přeskládá
  const second = await el(By.xpath(`(${event("Křest")}//*[@data-detail]/input)[2]`));
  const top = () => driver.executeScript("return arguments[0].getBoundingClientRect().top", second);
  // doprostřed okna: tabulátor u spodního okraje by kartu posunul sám
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", second);
  await second.click();
  const before = await top();
  await second.sendKeys("Eva Kmotrová", Key.TAB);
  await el(byText("✓ Uloženo", "div"));
  await driver.sleep(900);
  assert.deepEqual(await names(event("Křest")), ["", "Eva Kmotrová"]);
  assert.ok(Math.abs((await top()) - before) < 2, `políčko se pohnulo o ${(await top()) - before} px`);
  // první se dopíše dodatečně a Tab jde rovnou do druhého
  await (await el(By.xpath(`(${event("Křest")}//*[@data-detail]/input)[1]`))).sendKeys("Adam Kmotr", Key.TAB);
  assert.equal(await driver.executeScript("return document.activeElement.value"), "Eva Kmotrová");
  await driver.sleep(900);
  await collapse("Narození");
  await collapse("Křest");
  assert.match(await (await el(summary("Křest"))).getText(), /\+2/);
  assert.ok(!(await offered()).includes("Křest"));
});

const box = "//*[@aria-modal]";
async function add(label) {
  const button = await el(byText(label, "button"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", button);
  await button.click();
  await modal();
}
const kinds = () => driver.executeScript("return [...document.querySelectorAll('[aria-modal] .event .kind')].map((k) => k.textContent.trim())");
const links = () => driver.executeScript("return [...document.querySelectorAll('[aria-modal] .offer button')].filter((b) => getComputedStyle(b).visibility === 'visible').map((b) => b.textContent.trim())");
/** Odkaz otevře událost a postaví kurzor do jejího data. */
async function openLink(kind) {
  const link = await inModal(byText(`+ ${kind}`, "button"));
  // u spodního okraje by odkaz zpola překryla patička okna
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", link);
  await link.click();
  await driver.wait(
    () => driver.executeScript("const a = document.activeElement; return a.matches('input.date') && a.closest('.event').querySelector('.kind').textContent.trim() === arguments[0]", kind),
    5000,
    `kurzor není v datu: ${kind}`,
  );
}

test("nový rodič: křest a úmrtí se otevřou odkazem s kurzorem v datu, u žijícího úmrtí není", async () => {
  await add("+ Přidat otce");
  assert.deepEqual(await kinds(), ["Narození", "Bydliště", "Povolání"]);
  const living = await inModal(By.xpath(".//label[contains(., 'žijící')]/input"));
  if (!(await living.isSelected())) await living.click();
  await driver.wait(async () => (await links()).join() === "+ Křest", 5000, "u žijící osoby je jen křest");
  await living.click();
  await driver.wait(async () => (await links()).join() === "+ Křest,+ Úmrtí", 5000);
  // vyplněné údaje odkazy neschovají
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Karel", Key.TAB);
  await (await inModal(By.css('input[data-main="place"]'))).sendKeys("Lhota 1", Key.TAB);
  await (await inModal(By.css('input[data-main="description"]'))).sendKeys("chalupník", Key.TAB);
  await driver.sleep(500);
  assert.deepEqual(await links(), ["+ Křest", "+ Úmrtí"]);
  await openLink("Křest");
  assert.deepEqual(await names(event("Křest", box)), ["", ""]);
  // odebrané úmrtí se zase nabízí odkazem
  await openLink("Úmrtí");
  await (await inModal(By.xpath(`${event("Úmrtí", box)}//button[normalize-space(.)='✕']`))).click();
  await driver.wait(async () => (await links()).join() === "+ Úmrtí", 5000);
  await openLink("Úmrtí");
  await driver.actions().sendKeys("1.4.1921").perform();
  assert.deepEqual(await kinds(), ["Narození", "Křest", "Úmrtí", "Bydliště", "Povolání"]);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(By.xpath("//button[contains(concat(' ',@class,' '),' chip ')][contains(., 'Karel')]"));
  await el(containing("Karel", "h1"));
  assert.match(await (await el(summary("Úmrtí"))).getText(), /1\.4\.1921/);
  assert.equal(await count(summary("Křest")), 0, "prázdný křest se neuložil");
});

test("nový partner má místo křtu odkaz", async () => {
  await add("+ Přidat partnera");
  assert.deepEqual(await kinds(), ["Narození", "Bydliště", "Povolání"]);
  assert.ok((await links()).includes("+ Křest"));
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("nové dítě má křest připravený hned", async () => {
  await click(By.xpath("//button[contains(., 'Přidat dítě') or normalize-space(.)='+ Dítě']"));
  await modal();
  assert.deepEqual(await kinds(), ["Narození", "Křest", "Bydliště", "Povolání"]);
  assert.deepEqual(await names(event("Křest", box)), ["", ""]);
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("vypnutá volba v Nastavení nic nepřipravuje", async () => {
  await setPrepared(false);
  await click(summary("Narození"));
  await el(By.xpath(event("Narození")));
  assert.equal(await count(By.xpath(event("Křest"))), 0);
  await collapse("Narození");
  await setPrepared(true);
  await click(summary("Narození"));
  await el(By.xpath(event("Křest")));
});
