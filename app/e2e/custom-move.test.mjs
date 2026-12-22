// Převod vlastního údaje k události (Rodokmen › Názvy vlastních údajů › Převést na…)
// a pevné pořadí dalších údajů na kartě. Vše se syntetickými daty.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const pick = (select, value) =>
  // výběr položky přes skript: klik na <option> WebKitWebDriver neumí spolehlivě
  driver.executeScript(
    "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }));",
    select,
    value,
  );
const kinds = () =>
  driver.executeScript("return [...document.querySelectorAll('.attr .label')].map((l) => l.firstChild.textContent.trim())");

async function addAttribute(kind, value) {
  await pick(await el(By.xpath("//select[option[.='+ Přidat údaj…']]")), kind);
  // kurzor skočí do nového pole, i když se zařadí mezi ostatní
  const input = await driver.wait(async () => {
    const active = await driver.switchTo().activeElement();
    return (await active.getAttribute("list")) === `sg-attr-${kind}` ? active : null;
  }, 5000);
  await input.sendKeys(value);
  await driver.executeScript("arguments[0].blur()", input);
  await driver.sleep(700);
}

test("nový údaj se zařadí na své místo", async () => {
  await newTreeWithPerson();
  await addAttribute("web", "example.org");
  await addAttribute("custom1", "P. Jan Křtitel");
  await addAttribute("religion", "evangelické");
  assert.deepEqual(await kinds(), ["Vyznání", "Vlastní údaj 1", "Web"]);
});

test("vlastní údaj se převede ke křtu", async () => {
  await menu("Rodokmen", "Názvy vlastních údajů");
  await (await el(By.css("#custom-label-1"))).sendKeys("Pokřtil");
  await (await inModal(byText("Převést na…", "button"))).click();
  // cíl se odhadne podle názvu
  const select = await el(By.css("#custom-move-target"));
  assert.equal(await select.getAttribute("value"), "baptism/officiant");
  await el(containing("Převede se u 1 osoby.", "li"));
  await el(containing("založí událost Křest bez data", "li"));
  await (await inModal(byText("Převést", "button"))).click();
  await gone(By.css("#custom-move-target"));
  await el(containing("Převedeno u 1 osoby.", "p"));
  assert.equal(await (await el(By.css("#custom-label-1"))).getAttribute("value"), "");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await driver.wait(async () => (await kinds()).length === 2, 5000);
  assert.deepEqual(await kinds(), ["Vyznání", "Web"]);
  // karta je odrolovaná dolů a řádek by mohla zakrývat přilepená lišta se jménem
  const baptism = await el(By.xpath("//button[contains(@class,'summary')][.//span[normalize-space(.)='Křest']]"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", baptism);
  await baptism.click();
  await el(byText("křtil", "span"));
  const value = await el(By.css('input[list="sg-detail-officiant"]'));
  assert.equal(await value.getAttribute("value"), "P. Jan Křtitel");
});

test("Zpět vrátí celý převod", async () => {
  await driver.executeScript("document.activeElement?.blur()");
  await click(By.css("button[aria-label='Zpět']"));
  await driver.wait(async () => (await kinds()).length === 3, 5000);
  assert.deepEqual(await kinds(), ["Vyznání", "Vlastní údaj 1", "Web"]);
});
