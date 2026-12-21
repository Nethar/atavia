// Správa míst: seznam seskupený podle obce a přejmenování obce s náhledem. Data jsou syntetická.
import { after, test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, useApp, newTree } from "./helpers.mjs";
import { closeModal, openTool } from "./search-data.mjs";

// volba zůstává v úložišti programu; zápis se při ukončení programu nesmí ztratit
after(async () => {
  await driver?.executeScript("localStorage.setItem('placesByTown', '0')").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
});

useApp();

/** Seznam míst v okně Správa míst (karta osoby za oknem ukazuje bydliště také). */
const LIST = '//*[@aria-modal]//ul[@role="listbox"]';
const listItems = (text) => driver.findElements(By.xpath(`${LIST}//li[contains(., "${text}")]`));

/** Přidá osobě bydliště v daném místě. */
async function addResidence(place) {
  await click(byText("Upravit", "button"));
  await modal();
  const section = await inModal(By.css('.periods[data-kind="residence"]'));
  await (await section.findElement(byText("+ Přidat", "button"))).click();
  const rows = await section.findElements(By.css(".row:not(.second)"));
  await (await rows[rows.length - 1].findElement(By.css("input.main"))).sendKeys(place);
  const save = await inModal(byText("Zavřít", "button"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' }); arguments[0].click()", save);
  await gone(By.css("[aria-modal]"));
}

test("místa seskupená podle obce a přejmenování obce", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Jan");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Obecný");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Obecný", "h1"));
  await addResidence("Husova 5, Hořice v Podkrkonoší");
  await addResidence("Komenského 2, Hořice v Podkrkonoší");

  await openTool("Správa míst…");
  await (await inModal(By.css("input[data-option='by-town']"))).click();
  // seznam obcí se načítá zvlášť, proto se na něj čeká
  const head = await el(By.css('[aria-modal] li.town[data-town="Hořice v Podkrkonoší"]'));
  assert.match(await head.getText(), /Hořice v Podkrkonoší \(2\)/);
  // obec je sbalená, po kliknutí ukáže svá místa
  assert.equal((await listItems("Husova 5, Hořice v Podkrkonoší")).length, 0);
  await (await head.findElement(By.css("button.town-head"))).click();
  await el(By.xpath(`${LIST}//li[contains(., "Husova 5, Hořice v Podkrkonoší")]`));

  await (await head.findElement(By.css("button.rename"))).click();
  const input = await inModal(By.css("input[data-field='town-name']"));
  await input.clear();
  await input.sendKeys("Hořice");
  await el(containing("Husova 5, Hořice", "strong"));
  await (await inModal(By.xpath(".//button[starts-with(normalize-space(.), 'Přejmenovat (2')]"))).click();
  await el(By.css('[aria-modal] li.town[data-town="Hořice"]'));
  await el(By.xpath(`${LIST}//li[contains(., "Komenského 2, Hořice")]`));
  assert.equal((await listItems("Podkrkonoší")).length, 0);
  // vypnout seskupení v okně, aby další soubory testů měly plochý seznam míst
  await (await inModal(By.css("input[data-option='by-town']"))).click();
  await closeModal();
});
