// Test skutečné aplikace přes tauri-driver (WebDriver). Spouští `npm run e2e`.
// Ovládá okno jako uživatel: nový rodokmen, osoby, příbuzní, Zpět/Znovu,
// strom, shrnutí, nastavení a klávesy F9–F12. Vše se syntetickými daty.
// Testy samostatných funkcí jsou ve vlastních souborech e2e/<funkce>.test.mjs.
import { test } from "node:test";
import { assert, By, byText, click, clickSvg, containing, driver, el, gone, inModal, Key, modal, type, useApp, menu, settingsField, newTree, cardMore, editLayout } from "./helpers.mjs";

useApp();

test("nový rodokmen, osoby a příbuzní", async () => {
  await newTree();
  // nový rodokmen hned nabídne první osobu
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Jan");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Testovací");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Testovací", "h1"));

  // otec
  await click(byText("+ Přidat otce", "button"));
  await modal();
  const given = await inModal(By.css('input[placeholder="Jméno"]'));
  await given.sendKeys("Josef");
  const surname = await inModal(By.css('input[placeholder="Příjmení"]'));
  assert.equal(await surname.getAttribute("value"), "Testovací", "příjmení otce se předvyplní");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Josef Testovací"));

  // seznam vlevo má dvě osoby
  await el(containing("2 z 2 osob"));
});

test("Zpět a Znovu", async () => {
  await click(By.css('button[title^="Zpět:"]'));
  await el(containing("1 z 1 osob"));
  await click(By.css('button[title^="Znovu:"]'));
  await el(containing("2 z 2 osob"));
});

test("shrnutí osoby", async () => {
  await click(containing("Testovací Jan", "button"));
  await cardMore("Shrnutí (text)…");
  const area = await inModal(By.css("textarea"));
  await driver.wait(async () => (await area.getAttribute("value")).includes("otec: Josef Testovací"), 5000);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("strom", async () => {
  await click(By.css("[data-view=tree]"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length >= 2, 10000);
  await click(byText("Potomci", "button"));
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length >= 2, 10000);
  await click(By.css("[data-view=card]"));
});

test("uložené zobrazení", async () => {
  await click(By.css("[data-view=tree]"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length >= 2, 10000);
  await editLayout();
  // strom se uloží do Moje stromy pod jménem osoby a druhu a otevře k úpravám s oběma osobami
  await el(By.xpath("//button[contains(@class,'my-trees')][contains(., ', ')]"));
  await el(byText("+ Komentář…", "button"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === 2, 10000);
  const edges = await driver.findElements(By.css("svg path.edge"));
  assert.ok(edges.length >= 1, "spojnice otec – syn");

  // komentář
  await click(byText("+ Komentář…", "button"));
  await (await inModal(By.css("textarea"))).sendKeys("Testovací poznámka");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.comment"))).length === 1, 10000);

  // vybraný box jde posunout šipkami, posun se uloží a jde vrátit
  const nodeAt = async () => (await driver.findElements(By.css("svg g.node")))[0];
  // strom se po každé úpravě překreslí, starý prvek pak už neplatí: čte se vždy znovu
  const transform = async () => {
    try {
      return await (await nodeAt()).getAttribute("transform");
    } catch {
      return null;
    }
  };
  const clickBox = async () => {
    await driver.wait(async () => {
      try {
        await clickSvg(await (await nodeAt()).findElement(By.css("rect.box")));
        return true;
      } catch {
        return false;
      }
    }, 5000);
  };
  await gone(By.css(".toast"));
  await click(byText("Celý strom", "button"));
  const before = await transform();
  await clickBox();
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node.selected"))).length === 1, 5000);
  await driver.findElement(By.css("body")).sendKeys(Key.SHIFT, Key.ARROW_RIGHT, Key.NULL);
  await driver.wait(async () => ![before, null].includes(await transform()), 5000);
  // posun šipkami se uloží chvíli po posledním stisku
  await new Promise((r) => setTimeout(r, 1000));
  await click(By.css('button[title^="Zpět:"]'));
  await driver.wait(async () => (await transform()) === before, 5000);

  // odebrání vybraného boxu ze zobrazení
  await clickBox();
  await click(byText("Odebrat", "button"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === 1, 5000);
  // Hotovo vrátí automatický strom
  await click(byText("Hotovo", "button"));
  await el(By.css("[data-tree-settings]"));
  await click(By.css("[data-view=card]"));
  await el(containing("2 z 2 osob"));
});

test("nastavení a klávesa F9", async () => {
  await click(By.css('button[title="Nastavení"]'));
  await (await settingsField("snippet-F9")).sendKeys("farnost Testov");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  const search = await el(By.css("input.search"));
  await search.click();
  await search.sendKeys(Key.F9);
  assert.equal(await search.getAttribute("value"), "farnost Testov");
  // smazání psaním, aby se hledání v seznamu opravdu vyprázdnilo
  await search.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await el(containing("2 z 2 osob"));
});

test("příbuzní a vztah mezi osobami", async () => {
  await click(By.css("[data-view=card]"));
  await click(containing("Testovací Jan", "button"));
  await click(byText("Příbuzní a vztahy", "button"));
  await (await inModal(By.xpath(".//option[normalize-space(.)='Rodiče']"))).click();
  await el(containing("Nalezeno: 1"));
  await (await inModal(byText("Vztah k jiné osobě", "button"))).click();
  await (await inModal(By.xpath(".//li/button[contains(normalize-space(.), 'Testovací Josef')]"))).click();
  await el(containing("je otec"));
  await el(containing("je syn"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("historie změn", async () => {
  await menu("Rodokmen", "Historie a zálohy…");
  await el(containing("Přidání osoby Jan Testovací"));
  await (await inModal(byText("Vrátit rodokmen do stavu při otevření", "button"))).click();
  await el(containing("z 0 osob"));
  // poslední vrácený krok vrátí vše
  const buttons = await (await modal()).findElements(By.css("button.undone"));
  assert.equal(buttons.length, 5, "2 osoby, nové zobrazení, komentář, odebrání boxu");
  // nejnovější úprava je nahoře
  await buttons[0].click();
  await (await inModal(byText("Znovu provést až po tuto úpravu", "button"))).click();
  await el(containing("z 2 osob"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

// Až na konci: po kliknutí pravým tlačítkem WebKitWebDriver dál posílá stisk jako pravé tlačítko.
test("vlastní nabídka na pravém tlačítku", async () => {
  await click(By.css("[data-view=tree]"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length >= 2, 10000);
  // vlastní nabídka na pravém tlačítku místo systémové
  await driver.actions().contextClick(await driver.findElement(By.css("svg g.node rect.box"))).perform();
  await el(byText("Otevřít kartu osoby", "button"));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[role=menu]"));
});
