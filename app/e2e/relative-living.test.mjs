// Nový příbuzný: hned otevřené povolání a bydliště, „žijící“ předvyplněné podle dat rodiny.
// Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const living = () => inModal(By.xpath(".//label[contains(., 'žijící')]/input"));
const birth = () => inModal(By.xpath(".//div[contains(concat(' ',@class,' '),' event ')][.//*[normalize-space(.)='Narození']]//input[contains(@class,'date')]"));
const given = () => inModal(By.css('input[placeholder="Jméno"]'));
const checked = (value, when) =>
  driver.wait(async () => (await (await living()).isSelected()) === value, 5000, `${when}: žijící má být ${value}`);

async function save() {
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("bydliště a povolání jsou otevřené hned, pořadí jako na kartě", async () => {
  await newTreeWithPerson();
  await click(containing("Přidat dítě", "button"));
  await modal();
  const kinds = await driver.executeScript(
    "return [...document.querySelectorAll('[aria-modal] .event span.kind')].map((e) => e.textContent.trim())",
  );
  assert.deepEqual(kinds, ["Narození", "Úmrtí", "Bydliště", "Povolání"]);
  // osoba z karty nemá žádná data: dítě zůstane žijící
  await checked(true, "rodina bez dat");
});

test("žijící se řídí narozením a vlastní volba má přednost", async () => {
  await (await given()).sendKeys("Marie");
  await (await birth()).sendKeys("1899", Key.TAB);
  await checked(false, "narozená 1899");
  await save();

  // Jan má dítě z roku 1899: jeho otec už nežije
  await el(containing("Jan Testovací", "h1"));
  await click(containing("Přidat otce", "button"));
  await modal();
  await checked(false, "otec otce dítěte z roku 1899");
  // překlep v roce se dá opravit, zaškrtnutí se srovná samo
  await (await birth()).sendKeys("1950", Key.TAB);
  await checked(true, "narozen 1950");
  await (await birth()).sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE, Key.TAB);
  await checked(false, "smazané narození");
  // ruční volba už zůstane
  await (await living()).click();
  await checked(true, "ruční volba");
  await (await birth()).sendKeys("1910", Key.TAB);
  await checked(true, "ruční volba a narození 1910");
  await (await inModal(byText("Zrušit", "button"))).click();
});
