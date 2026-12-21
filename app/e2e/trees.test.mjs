// Druhy stromů a jejich vzhled: Rodina, strom na šířku, šikmé spojnice.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, modal, newTreeWithPerson, treeLook, ancestorsTree, useApp } from "./helpers.mjs";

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
  await el(byText("Strom", "button"));

  await click(byText("Strom", "button"));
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

test("vzhled boxů: šablona řádků a popisek svatby", async () => {
  await click(byText("Rodina", "button"));
  await driver.wait(async () => (await nodes()) === 3, 10000);
  await treeLook();
  await click(byText("Vzhled boxů…", "button"));
  await modal();
  // panel Vzhled ▾ se s oknem zavře, aby ho nepřekrýval; náhled nemá bublinu s údaji
  assert.equal((await driver.findElements(By.css('[role="dialog"][aria-label="Vzhled"]'))).length, 0);
  // okno má stálou velikost: šablona ani záložka ji nemění, náhled se vejde dovnitř a pět šablon je ve dvou řádcích po třech
  const size = () =>
    driver.executeScript(
      "const m = document.querySelector('[aria-modal]'); const r = m.getBoundingClientRect();" +
        "const p = document.querySelector('[aria-modal] .preview svg').getBoundingClientRect();" +
        "const tops = [...document.querySelectorAll('[aria-modal] .presets button')].map((b) => Math.round(b.getBoundingClientRect().top));" +
        "return { w: Math.round(r.width), h: Math.round(r.height), inside: p.right <= r.right - 4, rows: new Set(tops).size };",
    );
  const base = await size();
  assert.ok(base.inside, "náhled přesahuje okno");
  assert.equal(base.rows, 2);
  for (const step of [byText("S povoláním", "button"), byText("Jen jméno", "button"), By.id("box-tab-look"), By.id("box-tab-wedding"), By.id("box-tab-content")]) {
    await (await inModal(step)).click();
    const now = await size();
    assert.deepEqual([now.w, now.h], [base.w, base.h]);
  }
  assert.equal((await driver.findElements(By.css("[aria-modal] svg title"))).length, 0);
  await (await inModal(byText("Data a místa", "button"))).click();
  // první řádek nahradí vlastní text s údajem
  const first = await inModal(By.css('input[aria-label="Řádek 1"]'));
  await first.clear();
  await first.sendKeys("ID ");
  await (await inModal(byText("ID", "button"))).click();
  // popisek svatby je na záložce Svatba
  await click(By.id("box-tab-wedding"));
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
  await click(byText("Vzhled boxů…", "button"));
  await (await inModal(byText("Výchozí", "button"))).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => {
    for (const t of await driver.findElements(By.css("svg g.node.root text"))) if ((await t.getText()).startsWith("ID ")) return false;
    return true;
  }, 5000);
});

test("počet generací jde naklikat tlačítky − a +", async () => {
  await click(byText("Strom", "button"));
  await click(By.css('button[data-mode="relatives"]'));
  const input = await el(By.css('input[aria-label="Generace předků"]'));
  const value = async () => Number(await driver.executeScript("return arguments[0].value", input));
  const before = await value();
  await click(By.css('button[aria-label="O generaci předků více"]'));
  await driver.wait(async () => (await value()) === before + 1, 3000);
  await click(By.css('button[aria-label="O generaci předků méně"]'));
  await driver.wait(async () => (await value()) === before, 3000);
});

test("dítě jen hlavní osobě, i když má partnera", async () => {
  // Jan z prvního testu má partnerku Evu
  await click(byText("Karta osoby", "button"));
  await el(byText("+ Dítě s neznámým partnerem", "button"));
  const unions = async () => (await driver.findElements(By.css("section .union"))).length;
  const before = await unions();
  await addRelative("+ Dítě s neznámým partnerem", "Karel");
  // dítě je v novém svazku bez partnera, ne u Evy
  await driver.wait(async () => (await unions()) === before + 1, 10000);
  await el(By.xpath("//div[contains(@class,'union')][not(.//*[contains(., 'Eva')])]//*[contains(., 'Karel')]"));
});
