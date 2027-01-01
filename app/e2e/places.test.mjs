// Správa míst: údaje místa, další názvy, sloučení variant a smazání nepoužitého místa.
// Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, modal, useApp, newTree } from "./helpers.mjs";
import { closeModal, openTool } from "./search-data.mjs";

useApp();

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

async function selectPlace(name) {
  const item = await inModal(By.xpath(`.//ul[@role="listbox"]//button[.//span[normalize-space(.)=${JSON.stringify(name)}]]`));
  await item.click();
  // rozepsané místo se nejdřív uloží (i s novým nadřazeným), na pomalém Windows to může trvat
  const title = async () => (await inModal(By.css("h2.title"))).getText();
  await driver.wait(async () => (await title()) === name, 15000, `místo ${name} se po kliknutí nevybralo`);
}

/** Přepne kartu detailu místa (Poloha, Údaje a názvy, Sloučit, Kde se používá). */
async function openTab(title) {
  await (await inModal(By.xpath(`.//div[@role="tablist"]/button[starts-with(normalize-space(.), ${JSON.stringify(title)})]`))).click();
  await driver.wait(
    async () => (await (await inModal(By.xpath('.//div[@role="tablist"]/button[@aria-selected="true"]'))).getText()).startsWith(title),
    5000,
  );
}

test("rodokmen se dvěma variantami místa", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Jan");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Místný");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Místný", "h1"));
  await addResidence("Brandýs n. Labem");
  await addResidence("Brandýs nad Labem");
});

test("údaje místa a další názvy", async () => {
  await openTool("Správa míst…");
  await el(containing("2 místa"));
  await selectPlace("Brandýs nad Labem");
  await openTab("Poloha");
  await (await inModal(By.id("place-coords"))).sendKeys("50°11′ N, 14°40′ E");
  await openTab("Údaje a názvy");
  // poloha se uloží až chvíli po opuštění pole a potvrzení nad kartami posune formulář níž
  await el(containing("Poloha zadána"));
  await (await inModal(By.id("place-kind"))).sendKeys("město");
  await (await inModal(By.id("place-parent"))).sendKeys("Středočeský kraj");
  await (await inModal(byText("+ Přidat název", "button"))).click();
  await (await inModal(By.css('table.names input[aria-label="Název"]'))).sendKeys("Brandeis an der Elbe");
  await (await inModal(By.css('table.names input[aria-label="Jazyk"]'))).sendKeys("de");
  // přepnutím na jiné místo se rozepsané údaje samy uloží (i z jiné karty)
  await selectPlace("Brandýs n. Labem");
  // nadřazený kraj se založil jako nové místo
  await el(containing("3 místa"));
  await selectPlace("Brandýs nad Labem");
  await el(containing("Středočeský kraj", "div"));
  assert.equal(
    await (await inModal(By.css('table.names input[aria-label="Název"]'))).getAttribute("value"),
    "Brandeis an der Elbe",
  );
  await openTab("Poloha");
  assert.equal(await (await inModal(By.id("place-coords"))).getAttribute("value"), "50.18333, 14.66667");
  await openTab("Údaje a názvy");
  assert.equal(
    await (await inModal(By.css('table.names input[aria-label="Název"]'))).getAttribute("value"),
    "Brandeis an der Elbe",
  );
});

test("sloučení variant", async () => {
  await (await inModal(By.xpath('.//label[contains(., "Jen možné varianty")]/input'))).click();
  await el(containing("2 místa"));
  await selectPlace("Brandýs nad Labem");
  // při hledání variant se otevře rovnou karta Sloučit
  await driver.wait(async () => (await (await inModal(By.xpath('.//div[@role="tablist"]/button[@aria-selected="true"]'))).getText()).startsWith("Sloučit"), 5000);
  await (await inModal(By.xpath('.//label[contains(@class, "check")][contains(., "Brandýs n. Labem")]/input'))).click();
  await (await inModal(byText("Sloučit 1 místo do tohoto", "button"))).click();
  await el(containing("0 míst"));
  await (await inModal(By.xpath('.//label[contains(., "Jen možné varianty")]/input'))).click();
  await el(containing("2 místa"));
  await selectPlace("Brandýs nad Labem");
  await openTab("Údaje a názvy");
  const names = await driver.executeScript(
    "return [...document.querySelectorAll('table.names input[aria-label=\"Název\"]')].map((i) => i.value)",
  );
  assert.deepEqual(names.sort(), ["Brandeis an der Elbe", "Brandýs n. Labem"]);
  await closeModal();
  // obě bydliště mají teď stejný název
  const places = await driver.executeScript(
    "return [...document.querySelectorAll('dl.events dt')].filter((d) => d.textContent.trim() === 'Bydliště').map((d) => d.nextElementSibling.textContent.trim())",
  );
  assert.equal(places.length, 2);
  for (const p of places) assert.match(p, /Brandýs nad Labem/);
});

test("smazání nepoužitého místa", async () => {
  await openTool("Správa míst…");
  await selectPlace("Středočeský kraj");
  await (await inModal(byText("Smazat místo", "button"))).click();
  await el(containing("1 místo"));
  await selectPlace("Brandýs nad Labem");
  assert.equal(await (await inModal(byText("Smazat místo", "button"))).isEnabled(), false);
  // zavřením okna se rozepsaná poznámka uloží
  await openTab("Údaje a názvy");
  await (await inModal(By.id("place-note"))).sendKeys("Poznámka k místu");
  await closeModal();
  await openTool("Správa míst…");
  await selectPlace("Brandýs nad Labem");
  await openTab("Údaje a názvy");
  assert.equal(await (await inModal(By.id("place-note"))).getAttribute("value"), "Poznámka k místu");
  await closeModal();
});

test("souřadnice ze seznamu obcí", async () => {
  await addResidence("Tábor");
  await openTool("Správa míst…");
  await (await inModal(By.xpath('.//button[starts-with(normalize-space(.), "Doplnit souřadnice")]'))).click();
  // návrhy se načítají až po otevření (Windows bývá pomalejší)
  const box = await el(By.css('table.proposals input[aria-label="Tábor"]'));
  assert.equal(await box.isSelected(), true);
  await (await inModal(By.xpath('.//button[starts-with(normalize-space(.), "Doplnit") and contains(., "místu")]'))).click();
  await el(containing("Pro místa bez souřadnic se v seznamu obcí nic nenašlo"));
  await (await inModal(byText("← Zpět na místo", "button"))).click();
  await selectPlace("Tábor");
  await openTab("Poloha");
  const coords = await (await inModal(By.id("place-coords"))).getAttribute("value");
  assert.match(coords, /^49\.4\d*, 14\.6/);
  await closeModal();
});

test("číslo domu: potvrzení obce jedním klepnutím", async () => {
  await addResidence("Tábor 303");
  await openTool("Správa míst…");
  await selectPlace("Tábor 303");
  await openTab("Poloha");
  // karta sama navrhne obec bez čísla domu
  await el(containing("Je to obec Tábor?"));
  const nest = await inModal(By.xpath('.//label[contains(., "pod obec Tábor")]/input'));
  assert.equal(await nest.isSelected(), true);
  await (await inModal(byText("✓ Ano, je to Tábor", "button"))).click();
  await el(containing("Hotovo: Tábor 303"));
  assert.match(await (await inModal(By.id("place-coords"))).getAttribute("value"), /^49\.4/);
  await gone(containing("Je to obec Tábor?"));
  // dům se zařadil pod existující obec Tábor
  await openTab("Údaje a názvy");
  assert.equal(await (await inModal(By.id("place-parent"))).getAttribute("value"), "Tábor");
  await closeModal();
});

/** Souřadnice místa z jeho karty Poloha. */
async function coordsOf(name) {
  await selectPlace(name);
  return (await inModal(By.id("place-coords"))).getAttribute("value");
}

test("potvrzená obec platí i pro ostatní domy téže obce", async () => {
  for (const n of ["Litomyšl 12", "Litomyšl 15", "Litomyšl č.p. 20", "Choceň 7"]) await addResidence(n);
  await openTool("Správa míst…");
  await selectPlace("Litomyšl 12");
  await openTab("Poloha");
  await el(containing("Použít i pro další 2 místa obce Litomyšl", "label"));
  const same = await inModal(By.css('[data-option="same-town"] input'));
  assert.equal(await same.isSelected(), true);
  await (await inModal(byText("✓ Ano, je to Litomyšl", "button"))).click();
  await el(containing("Hotovo: Litomyšl 12 a další 2 místa"));
  for (const n of ["Litomyšl 15", "Litomyšl č.p. 20"]) assert.match(await coordsOf(n), /^49\.8/);
  // jiná obec zůstane bez polohy
  assert.equal(await coordsOf("Choceň 7"), "");
  // zařazení pod obec platí i pro ostatní domy
  await selectPlace("Litomyšl 15");
  await openTab("Údaje a názvy");
  assert.equal(await (await inModal(By.id("place-parent"))).getAttribute("value"), "Litomyšl");
  await closeModal();
});

test("ručně zadané souřadnice se hned uloží, potvrdí a nabídnou ostatním domům", async () => {
  for (const n of ["Zkušebníkov 4", "Zkušebníkov 7"]) await addResidence(n);
  await openTool("Správa míst…");
  await selectPlace("Zkušebníkov 4");
  await openTab("Poloha");
  await inModal(byText("Nechat bez polohy", "button"));
  await (await inModal(By.id("place-coords"))).sendKeys("50.036667, 20.104444", Key.ENTER);
  await el(containing("Poloha zadána: Zkušebníkov 4 (50.03667, 20.10444)"));
  await gone(byText("Nechat bez polohy", "button"));
  await inModal(By.css(".list li button.active .dot.has"));
  // ostatním domům se poloha dá jen na vyžádání, nabídka je samostatná karta a jde odmítnout
  const offer = await inModal(By.css('[data-card="same-town"]'));
  assert.match(await offer.getText(), /Zkušebníkov 7/);
  await (await inModal(byText("Ne, jen toto místo", "button"))).click();
  await gone(By.css('[data-card="same-town"]'));
  assert.equal(await coordsOf("Zkušebníkov 7"), "");
  // opuštění pole uloží také
  await (await inModal(By.id("place-coords"))).sendKeys("50.04, 20.11", Key.TAB);
  await el(containing("Poloha zadána: Zkušebníkov 7"));
  await closeModal();
  await addResidence("Zkušebníkov 13");
  await openTool("Správa míst…");
  await selectPlace("Zkušebníkov 4");
  const input = await inModal(By.id("place-coords"));
  await input.clear();
  await input.sendKeys("50.05, 20.12", Key.ENTER);
  await (await el(byText("Použít i pro 1 další místo obce Zkušebníkov", "button"))).click();
  await el(containing("Poloha zadána: Zkušebníkov 4 a 1 další místo"));
  assert.equal(await coordsOf("Zkušebníkov 13"), "50.05, 20.12");
  assert.equal(await coordsOf("Zkušebníkov 7"), "50.04, 20.11");
  await closeModal();
});

test("po změně názvu se poloha hledá podle nového názvu", async () => {
  const rename = async (name) => {
    await openTab("Údaje a názvy");
    const input = await inModal(By.id("place-name"));
    await input.clear();
    await input.sendKeys(name);
    await openTab("Poloha");
    await driver.wait(async () => (await (await inModal(By.css("h2.title"))).getText().catch(() => "")) === name, 5000);
  };
  const coords = async () => (await inModal(By.id("place-coords"))).getAttribute("value");
  await addResidence("Mýto Vysoké");
  await openTool("Správa míst…");
  await selectPlace("Mýto Vysoké");
  // místo bez souřadnic: návrh podle nového názvu
  await rename("Choceň");
  await (await el(byText("✓ Ano, je to Choceň", "button"))).click();
  await el(containing("Hotovo: Choceň"));
  const old = await coords();
  assert.match(old, /^50\.0/);
  // místo se souřadnicemi: poloha se nabídne znovu, dosavadní platí do potvrzení
  await rename("Vysoké Mýto");
  await el(containing("Je to obec Vysoké Mýto?"));
  await gone(containing("Hotovo: Choceň"));
  await inModal(byText("Nechat nynější polohu", "button"));
  assert.equal(await coords(), old);
  await (await inModal(byText("✓ Ano, je to Vysoké Mýto", "button"))).click();
  await el(containing("Hotovo: Vysoké Mýto"));
  await gone(containing("Je to obec Vysoké Mýto?"));
  assert.match(await coords(), /^49\.9/);
  await closeModal();
});

test("místo jde přejmenovat přímo u jeho názvu a nové místo čeká na název", async () => {
  const focused = () => driver.executeScript(
    "const a = document.activeElement; return a?.id === 'place-name' && a.selectionStart === 0 && a.selectionEnd === a.value.length ? a.value : null");
  await openTool("Správa míst…");
  await selectPlace("Zkušebníkov 13");
  await (await inModal(By.css('[data-action="rename"]'))).click();
  await driver.wait(async () => (await focused()) === "Zkušebníkov 13", 5000);
  await (await inModal(By.id("place-name"))).sendKeys("Zkušebníkov 14");
  await selectPlace("Zkušebníkov 4");
  await selectPlace("Zkušebníkov 14");
  await openTab("Poloha");
  await (await inModal(By.css(".list > button:last-of-type"))).click();
  await driver.wait(async () => (await focused()) === "Nové místo", 5000);
  await (await inModal(byText("Smazat místo", "button"))).click();
  await gone(By.xpath('//ul[@role="listbox"]//span[normalize-space(.)="Nové místo"]'));
  await closeModal();
});

test("na nízké obrazovce se celé okno nevejde jen posouváním, seznam i detail se posouvají zvlášť", async () => {
  const rect = await driver.manage().window().getRect();
  try {
    await driver.manage().window().setRect({ width: rect.width, height: 560 });
    await openTool("Správa míst…");
    // dost míst, aby se seznam nevešel
    // každé další místo až po zápisu předchozího (jinak by dostalo stejný název);
    // čeká se na položku seznamu, ne na text, který je i na tlačítku „+ Nové místo“
    for (let i = 0; i < 20; i++) {
      const name = i ? `Nové místo ${i + 1}` : "Nové místo";
      await (await inModal(By.css(".list > button:last-of-type"))).click();
      await el(By.xpath(`//ul[@role="listbox"]//button[@aria-selected="true"]/span[contains(@class,"name")][normalize-space(.)=${JSON.stringify(name)}]`));
    }
    await (await inModal(By.css('ul[role="listbox"] button'))).click();
    await inModal(By.css("h2.title"));
    await new Promise((r) => setTimeout(r, 300));
    const m = await driver.executeScript(`
      const body = document.querySelector("[aria-modal] .body");
      const dlg = document.querySelector("[aria-modal]").getBoundingClientRect();
      const detail = getComputedStyle(document.querySelector("[aria-modal] .detail")).overflowY;
      const list = getComputedStyle(document.querySelector("[aria-modal] .list ul")).overflowY;
      const layout = document.querySelector("[aria-modal] .layout").getBoundingClientRect();
      const buttons = [...document.querySelectorAll("[aria-modal] .list > button")].map((b) => b.getBoundingClientRect());
      const inside = buttons.length === 2 && buttons.every((b) => b.bottom <= layout.bottom + 1);
      return { bodyScrolls: body.scrollHeight > body.clientHeight + 1, fits: dlg.bottom <= innerHeight, detail, list, inside };
    `);
    assert.deepEqual(m, { bodyScrolls: false, fits: true, detail: "auto", list: "auto", inside: true });
    await closeModal();
  } finally {
    await driver.manage().window().setRect({ width: rect.width, height: rect.height });
  }
});

test("přejmenování na název jiného místa nabídne sloučení a okno se nikdy nezasekne", async () => {
  const typeName = async (name) => {
    const input = await inModal(By.id("place-name"));
    await input.clear();
    await input.sendKeys(name);
  };
  const addNew = async () => {
    const before = await (await inModal(By.css("h2.title"))).getText().catch(() => "");
    await (await inModal(By.css(".list > button:last-of-type"))).click();
    await driver.wait(async () => {
      const t = await (await inModal(By.css("h2.title"))).getText().catch(() => before);
      return t !== before && t.startsWith("Nové místo");
    }, 5000);
  };
  await openTool("Správa míst…");
  // první místo dostane název Bratislava (uloží se přepnutím na jiné místo)
  await addNew();
  await openTab("Údaje a názvy");
  await typeName("Bratislava");
  await selectPlace("Brandýs nad Labem");
  await selectPlace("Bratislava");

  // druhé místo „Bratislava,“ přejmenované na existující název
  await addNew();
  await openTab("Údaje a názvy");
  await typeName("Bratislava");
  await el(containing("Místo „Bratislava“ už existuje. Sloučit s ním?"));
  await (await inModal(byText("Vrátit původní název", "button"))).click();
  await gone(containing("už existuje. Sloučit s ním?"));
  const kept = await (await inModal(By.id("place-name"))).getAttribute("value");
  assert.match(kept, /^Nové místo/);

  // přepnutí na jiné místo i zavření okna projde, neuložitelná změna se zahodí s upozorněním
  await typeName("Bratislava");
  await selectPlace("Brandýs nad Labem");
  await el(containing(`Změny místa „${kept}“ se neuložily`));
  await selectPlace(kept);
  await openTab("Údaje a názvy");
  await typeName("  Bratislava ");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // sloučení přímo z hlášky u názvu
  await openTool("Správa míst…");
  await selectPlace(kept);
  await openTab("Údaje a názvy");
  await typeName("Bratislava");
  await (await inModal(By.css(".taken button.primary"))).click();
  // nadpis se po sloučení překreslí: chvíli nemusí být vůbec, nebo zmizí mezi nalezením a čtením textu
  await driver.wait(async () => {
    const [title] = await driver.findElements(By.css("[aria-modal] h2.title"));
    return ((await title?.getText().catch(() => "")) ?? "") === "Bratislava";
  }, 5000);
  const names = await driver.executeScript(
    `return [...document.querySelectorAll('[aria-modal] ul[role="listbox"] .name')].map((e) => e.textContent.trim());`,
  );
  assert.ok(!names.includes(kept), names.join(", "));
  await closeModal();
});
