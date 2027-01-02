// Podrobné hledání: výsledky při psaní, léta, filtry s počty a co s nalezenými osobami.
import { test } from "node:test";
import { assert, By, byText, click, containing, el, gone, inModal, Key, modal, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

const input = (label) => inModal(By.css(`input[aria-label="${label}"]`));
const count = (text) => inModal(By.xpath(`.//strong[normalize-space(.)='${text}']`));

test("slova se hledají při psaní ve všech údajích", async () => {
  await familyTree();
  await openTool("Podrobné hledání…");
  await (await input("Hledaná slova")).sendKeys("trebic testov");
  await count("1 osoba");
  await el(containing("Místo narození: Třebíč"));
  // filtr podle údaje i s počtem
  await (await inModal(By.css('[data-field="birth_place"]'))).click();
  await inModal(By.css('[data-field="birth_place"][aria-pressed="true"]'));
  await count("1 osoba");
  // klik ukáže kartu a výsledky zůstanou
  await (await inModal(By.css("ul.hits button"))).click();
  await el(containing("Jan Testovací", "h1"));
  await inModal(By.css("ul.hits button.on"));
});

test("léta samotná i spolu se slovy", async () => {
  // slovo, které ve zvoleném údaji není, filtr zruší
  const words = await input("Hledaná slova");
  await words.clear();
  await words.sendKeys("testovaci");
  await count("2 osoby");
  await (await input("Od roku")).sendKeys("1940");
  await count("1 osoba");
  await el(containing("V těch letech: narození 1950"));
  await (await input("Do roku")).sendKeys("1945");
  await count("0 osob");
  await (await input("Do roku")).sendKeys(...Array(4).fill(Key.BACK_SPACE));
  await (await inModal(By.xpath(".//option[normalize-space(.)='sňatek']"))).click();
  await count("0 osob");
  await (await inModal(By.xpath(".//option[normalize-space(.)='kterákoli událost']"))).click();
  await (await inModal(By.css('button[aria-label="Smazat hledaná slova"]'))).click();
  await count("1 osoba");
  await el(containing("Josef Testovací"));
});

test("nález jako skupina, do hromadných úprav a do tabulky", async () => {
  const use = async (item) => {
    await (await inModal(containing("Co s nálezem", "button"))).click();
    await click(containing(item, "button"));
  };
  await use("Uložit jako skupinu…");
  await (await input("Název skupiny")).sendKeys("Po válce");
  await (await inModal(byText("Vytvořit skupinu", "button"))).click();
  await el(containing("Skupina „Po válce“ je vytvořená."));
  await count("1 osoba");

  await use("Hromadné úpravy těchto osob…");
  await modal();
  await inModal(containing("Vybráno: 1 z 2"));
  await closeModal();

  // poslední hledání i s výsledky zůstalo
  await openTool("Podrobné hledání…");
  assert.equal(await (await input("Od roku")).getAttribute("value"), "1940");
  await count("1 osoba");
  await use("Uložit do tabulky…");
  await modal();
  await inModal(containing("Jen osoby z podrobného hledání (1)."));
  await inModal(containing("celkem 1 osoba"));
  await (await inModal(byText("Uložit všechny osoby", "button"))).click();
  await inModal(containing("celkem 2 osoby"));
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
