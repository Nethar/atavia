// Dlouhý přepis zápisu u sňatku na kartě: sbalený je zkrácený na šířku rámečku a má vidět
// šipku, rozbalený se zalamuje. Nic nepřetéká přes okraj. Syntetická data.
import { test } from "node:test";
import { assert, By, Key, byText, click, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const top = async () => (await driver.findElements(By.css("[aria-modal]"))).at(-1);
const inTop = async (locator) => {
  await driver.wait(async () => (await (await top())?.findElements(locator))?.length > 0, 10000, `chybí ${locator}`);
  return (await top()).findElement(locator);
};
const layout = () =>
  driver.executeScript(`
    const line = document.querySelector(".card .events button.transcript");
    const section = line.closest("section");
    const range = document.createRange();
    range.selectNodeContents(line);
    return {
      right: line.getBoundingClientRect().right,
      limit: section.getBoundingClientRect().right - parseFloat(getComputedStyle(section).paddingRight),
      sectionScroll: section.scrollWidth - section.clientWidth,
      height: line.getBoundingClientRect().height,
      arrow: parseFloat(getComputedStyle(line, "::before").left),
      textRight: range.getBoundingClientRect().right,
    };
  `);

test("dlouhý přepis u sňatku nepřetéká přes okraj karty", async () => {
  await newTreeWithPerson();
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  await click(byText("+ Přidat partnera", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Eva");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await click(byText("upravit", "button"));
  await modal();
  await (await inModal(By.css("input.date"))).sendKeys("15.1.1923", Key.TAB);
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='+ Pramen']"));
  await (await inTop(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika O Třebíč 1913–1947");
  await (await inTop(By.xpath(".//button[normalize-space(.)='Uložit']"))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 1, 10000);
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='+ Přepis']"));
  const long = "Ženich: Jan Testovací, krejčí v Třebíči, " + "narozen ve Zhoři, politický okres Třebíč, ".repeat(8);
  // sendKeys nový řádek v textovém poli na Linuxu vynechá, proto se text vloží najednou
  await driver.executeScript(
    "const i = arguments[0]; i.value = arguments[1]; i.dispatchEvent(new Event('input', { bubbles: true }));",
    await inTop(By.css("textarea[placeholder^='Sem vložte nebo napište přepis']")),
    `${long}
Nevěsta: Eva`,
  );
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));

  const line = await el(By.css(".card .events button.transcript"));
  const folded = await layout();
  assert.ok(folded.right <= folded.limit + 1, `sbalený přepis končí na ${folded.right}, rámeček na ${folded.limit}`);
  assert.equal(folded.sectionScroll, 0, "rámeček nemá přetékat");
  assert.ok(folded.arrow >= 0, "šipka je uvnitř řádku, jinak by se ořízla");

  await line.click();
  await driver.wait(async () => (await layout()).height > folded.height * 2, 5000, "přepis se nerozbalil");
  const open = await layout();
  assert.ok(open.textRight <= open.limit + 1, "rozbalený přepis se zalamuje do rámečku");
});
