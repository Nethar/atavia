// Dvojklik na osobu tam, kde se po prvním kliku obsah překreslí (strom, vějíř, mini strom na kartě):
// druhý klik patří osobě z prvního kliku, ať je pod myší mezitím kdokoli.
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

test("dvojklik ve stromu otevře kartu osoby z prvního kliku", async () => {
  await newTreeWithPerson();
  await addRelative("+ Přidat otce", "Josef");
  await addRelative("+ Přidat matku", "Marie");
  await addRelative("+ Přidat dítě", "Karel");
  await click(byText("Strom", "button"));
  await click(byText("Příbuzenstvo", "button"));
  await el(rootBox("Jan"));
  await settled();
  const spot = await center(box("Josef"));
  // prodleva stačí k překreslení, takže druhý klik už nedopadne na Josefa z prvního stromu
  await clickTwice(spot, 300);
  await el(containing("Josef Testovací", "h1"));
  await settled();
  assert.match(await heading(), /^Josef/);
});

test("jeden klik strom přenese hned a druhý pomalý klik platí pro osobu pod myší", async () => {
  await click(byText("Strom", "button"));
  await el(rootBox("Josef"));
  await settled();
  await clickAt(await center(box("Jan")));
  await el(rootBox("Jan"));
  await driver.sleep(700);
  await settled();
  await clickAt(await center(box("Karel")));
  // strom zůstal otevřený a přenesl se na Karla
  await el(rootBox("Karel"));
});

test("dvojklik ve vějíři otevře kartu osoby z prvního kliku", async () => {
  await click(byText("Vějíř", "button"));
  await el(By.css('svg g.segment[data-number="4"]'));
  await settled();
  // Karel uprostřed, jeho děd Josef ve druhém mezikruží; po kliku je Josef uprostřed a pod myší nikdo
  await clickTwice(await center(By.css('svg g.segment[data-number="4"] text')), 300);
  await el(containing("Josef Testovací", "h1"));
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
