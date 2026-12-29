// Druhy stromů a jejich vzhled: Rodina, strom na šířku, šikmé spojnice.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, modal, newTreeWithPerson, settled, treeLook, ancestorsTree, useApp } from "./helpers.mjs";

useApp();

const nodes = async () => (await driver.findElements(By.css("svg g.node"))).length;

/** Přidá k zobrazené osobě příbuzného tlačítkem na kartě. */
async function addRelative(button, given, sex) {
  await click(byText(button, "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  if (sex) await (await inModal(By.xpath(`.//label[contains(., '${sex}')]/input`))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("strom Rodina, na šířku a se šikmými spojnicemi", async () => {
  await newTreeWithPerson();
  await addRelative("+ Přidat otce", "Josef");
  await addRelative("+ Přidat partnera", "Eva");
  await el(By.css("[data-view=tree]"));

  await click(By.css("[data-view=tree]"));
  await click(byText("Rodina", "button"));
  // vzhled stromu si program pamatuje z dřívějška
  await treeLook();
  await click(byText("Na výšku", "button"));
  // Jan, otec Josef a partnerka Eva
  await driver.wait(async () => (await nodes()) === 3, 10000);

  const before = await (await driver.findElements(By.css("svg path.edge")))[0].getAttribute("d");
  await click(byText("Na šířku", "button"));
  await driver.wait(async () => (await (await driver.findElements(By.css("svg path.edge")))[0].getAttribute("d")) !== before, 5000);
  assert.equal(await nodes(), 3);

  const select = await el(By.xpath("//label[contains(., 'Spojnice')]/select"));
  await select.sendKeys("šikmé");
  await ancestorsTree();
  await driver.wait(async () => (await nodes()) === 2, 10000);
  // po meči: jen otec Josef nad Janem, tlačítko pak ukazuje zvolenou podobu
  await ancestorsTree("Po meči");
  await el(byText("Předci po meči", "button"));
  await driver.wait(async () => (await nodes()) === 2, 10000);
  await treeLook();
  await click(byText("Na výšku", "button"));
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await nodes()) === 3, 10000);
});

test("obsah boxů: šablona řádků a popisek svatby", async () => {
  await click(byText("Rodina", "button"));
  await driver.wait(async () => (await nodes()) === 3, 10000);
  await treeLook();
  await driver.executeScript(
    "arguments[0].value = '2'; arguments[0].dispatchEvent(new Event('change', { bubbles: true }))",
    await el(By.css("select[data-option='content']")),
  );
  await click(By.css("[data-edit-content]"));
  await modal();
  // jen řádky boxu a popisek svatby, bez záložek; náhled se vejde dovnitř
  assert.equal((await driver.findElements(By.css("[aria-modal] [role=tab], [aria-modal] .presets"))).length, 0);
  assert.ok(
    await driver.executeScript(
      "const r = (q) => document.querySelector(q).getBoundingClientRect(); return r('[aria-modal] .preview svg').right <= r('[aria-modal]').right - 4;",
    ),
    "náhled přesahuje okno",
  );
  assert.equal((await driver.findElements(By.css("[aria-modal] svg title"))).length, 0);
  // první řádek nahradí vlastní text s údajem
  const first = await inModal(By.css('input[aria-label="Řádek 1"]'));
  await first.clear();
  await first.sendKeys("ID ");
  await (await inModal(byText("ID", "button"))).click();
  await (await inModal(By.xpath(".//label[contains(., 'Popisek svatby')]/input"))).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  // boxy mají čtyři řádky a první ukazuje identifikátor
  await driver.wait(async () => {
    const texts = await driver.findElements(By.css("svg g.node text"));
    for (const t of texts) if ((await t.getText()).startsWith("ID ")) return true;
    return false;
  }, 10000);
  // prázdné řádky (bez dat narození a úmrtí) se vynechají
  const lines = await driver.findElements(By.css("svg g.node.root text"));
  assert.equal(lines.length, 2);
  // vrátí výchozí vzhled
  await treeLook();
  await click(By.css("[data-edit-content]"));
  await (await inModal(byText("Výchozí", "button"))).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => {
    for (const t of await driver.findElements(By.css("svg g.node.root text"))) if ((await t.getText()).startsWith("ID ")) return false;
    return true;
  }, 5000);
});

test("dítě jen hlavní osobě, i když má partnera", async () => {
  // Jan z prvního testu má partnerku Evu
  await click(By.css("[data-view=card]"));
  await el(byText("+ Dítě s neznámým partnerem", "button"));
  // hned vedle jsou tlačítka jiného svazku; na pomalém Windows by klik do karty, která se
  // ještě skládá, mohl trefit je
  await settled();
  const unions = async () => (await driver.findElements(By.css("section .union"))).length;
  const before = await unions();
  await addRelative("+ Dítě s neznámým partnerem", "Karel");
  // dítě je v novém svazku bez partnera, ne u Evy
  const shown = () => driver.executeScript("return [...document.querySelectorAll('section .union')].map((u) => u.innerText.replace(/\\s+/g, ' ')).join(' | ')");
  await driver.wait(async () => (await unions()) === before + 1, 10000).catch(async (e) => {
    throw new Error(`nový svazek se neukázal (předtím ${before}): ${await shown()}`, { cause: e });
  });
  await el(By.xpath("//div[contains(@class,'union')][not(.//*[contains(., 'Eva')])]//*[contains(., 'Karel')]"));
});
