// Úpravy přímo na kartě osoby (jako v Ancestry 1): bez tlačítka Upravit, změna
// se uloží po opuštění políčka a jde vrátit tlačítkem Zpět. Syntetická data.
import { after, test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, newTreeWithPerson, settingsField, useApp } from "./helpers.mjs";

// rozložení karty zůstává v úložišti programu; zápis se při ukončení programu nesmí ztratit,
// jinak by další soubory testů měly kartu ve třech sloupcích
after(async () => {
  await driver?.executeScript("localStorage.setItem('cardLayout', 'auto')").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
});

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";

/** Rozbalí událost na kartě (sbalená je jeden řádek: druh · datum · místo). */
async function openEvent(kind) {
  const summary = await driver.findElements(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='${kind}']]`));
  if (summary.length) await summary[0].click();
}

test("údaje osoby se upravují přímo na kartě a ukládají samy", async () => {
  await newTreeWithPerson();
  assert.equal((await driver.findElements(byText("Upravit", "button"))).length, 0, "karta je bez tlačítka Upravit");
  await el(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='žije']"));

  // jméno: po opuštění políčka se změní nadpis karty
  const given = await el(By.xpath(`${editor}//input[@placeholder='Jméno']`));
  await given.clear();
  await given.sendKeys("Josef", Key.TAB);
  await el(containing("Josef Testovací", "h1"));

  // datum úmrtí do připraveného řádku: osoba už nežije
  await openEvent("Úmrtí");
  const death = await el(
    By.xpath(`${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Úmrtí']]//input[contains(@class,'date')]`),
  );
  await death.sendKeys("5.11.1975", Key.TAB);
  await gone(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='žije']"));
  // roky života hned za jménem v záhlaví
  await el(By.xpath("//span[@data-name='years'][contains(.,'1975)')]"));
  // volba v Nastavení › Karta a strom roky schová, zapnutím se vrátí
  for (const on of [false, true]) {
    await click(By.css("header button[title='Nastavení']"));
    await el(By.css("[aria-modal]"));
    await (await settingsField("card-years")).click();
    await (await inModal(byText("Zavřít", "button"))).click();
    await gone(By.css("[aria-modal]"));
    if (on) await el(By.xpath("//span[@data-name='years'][contains(.,'1975)')]"));
    else await gone(By.css("[data-name='years']"));
  }

  // Zpět vrátí úmrtí i ve formuláři na kartě
  await click(By.css('button[title^="Zpět:"]'));
  await el(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='žije']"));
  await gone(By.xpath("//span[@data-name='years'][contains(.,'1975')]"));
  const again = await el(
    By.xpath(`${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Úmrtí']]//input[contains(@class,'date')]`),
  );
  await driver.wait(async () => (await again.getAttribute("value")) === "", 5000, "datum úmrtí se po Zpět nevymazalo");
  await el(containing("Josef Testovací", "h1"));
});

test("rozepsaná změna se uloží i při přechodu na jinou osobu", async () => {
  // druhá osoba přes tlačítko + Osoba v seznamu
  await click(byText("+ Přidat otce", "button"));
  await (await el(By.css('[aria-modal] input[placeholder="Jméno"]'))).sendKeys("Karel");
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='Přidat']"));
  await gone(By.css("[aria-modal]"));
  const surname = await el(By.xpath(`${editor}//input[@placeholder='Příjmení']`));
  await surname.sendKeys(Key.END, "ová");
  // bez opuštění políčka rovnou na otce
  await click(By.xpath("//button[contains(@class,'chip')][contains(normalize-space(.), 'Karel')]"));
  await el(containing("Karel", "h1"));
  await click(By.xpath("//button[contains(normalize-space(.), 'Testovacíová')]"));
  await el(containing("Josef Testovacíová", "h1"));
});


test("zaškrtnutí Uzamčeno na kartě hned zamkne údaje, bez chybové hlášky", async () => {
  // malé okno, aby karta rolovala; zamknutí nesmí posunout obsah
  await driver.manage().window().setRect({ width: 1000, height: 500 });
  // osoba bez štítku „žije“: štítek „uzamčeno“ se objeví v prázdném řádku a nesmí nic posunout
  await click(By.xpath(`${editor}//label[normalize-space(.)='žijící']/input`));
  await gone(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='žije']"));
  const lock = await el(By.xpath(`${editor}//label[normalize-space(.)='uzamčeno']/input`));
  await driver.executeScript("arguments[0].scrollIntoView({block:'center'})", lock);
  await driver.sleep(300);
  const top = () => driver.executeScript("return arguments[0].getBoundingClientRect().top", lock);
  const before = await top();
  await lock.click();
  await el(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='uzamčeno']"));
  await driver.sleep(600);
  assert.ok(Math.abs((await top()) - before) < 2, `zamknutí posunulo kartu o ${(await top()) - before} px`);
  const given = await el(By.xpath(`${editor}//input[@placeholder='Jméno']`));
  assert.equal(await given.isEnabled(), false, "jméno uzamčené osoby nejde psát");
  const sibling = await el(containing("Přidat sourozence", "button"));
  assert.equal(await sibling.isEnabled(), false, "u uzamčené osoby nejde přidat sourozence");
  assert.equal((await driver.findElements(By.css(".error, [role=alert]"))).length, 0, "žádná chyba");
  // odemknutí údaje zase povolí
  await click(By.xpath(`${editor}//label[normalize-space(.)='uzamčeno']/input`));
  await driver.wait(async () => given.isEnabled(), 5000, "po odemknutí jde jméno psát");
});

test("+ příčina u úmrtí přidá políčko, karta neposkočí a příčina se uloží", async () => {
  // pokračuje na osobě z předchozích testů (odemčená, bez úmrtí)
  await driver.manage().window().setRect({ width: 1000, height: 500 });
  const death = `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Úmrtí']]`;
  await openEvent("Úmrtí");
  const add = await el(By.xpath(`${death}//button[normalize-space(.)='+ příčina']`));
  await driver.executeScript("arguments[0].scrollIntoView({block:'center'})", add);
  await driver.sleep(300);
  // poloha řádku Úmrtí nad tlačítkem (samo tlačítko posune dolů nový řádek)
  const row = await el(By.xpath(`${death}//input[contains(@class,'date')]`));
  const top = () => driver.executeScript("return arguments[0].getBoundingClientRect().top", row);
  const before = await top();
  // skutečné kliknutí myší
  await driver.actions().move({ origin: add }).click().perform();
  const cause = await el(By.xpath(`${death}//div[contains(@class,'row')][.//span[normalize-space(.)='příčina']]//input`));
  await driver.sleep(1000);
  assert.ok(Math.abs((await top()) - before) < 2, `kliknutí posunulo kartu o ${(await top()) - before} px`);
  assert.ok(await cause.isDisplayed(), "prázdné políčko příčiny zůstane, dokud se nevyplní");
  await driver.actions().move({ origin: cause }).click().sendKeys("tuberkulóza", Key.TAB).perform();
  // po uložení zůstane příčina i v nově načtené kartě
  await driver.sleep(1000);
  const saved = await el(By.xpath(`${death}//div[contains(@class,'row')][.//span[normalize-space(.)='příčina']]//input`));
  assert.equal(await saved.getAttribute("value"), "tuberkulóza");
});

test("událost na kartě se sbalí na jeden řádek a klikem zase rozbalí", async () => {
  const death = `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Úmrtí']]`;
  await openEvent("Úmrtí");
  await click(By.xpath(`${death}//button[@title='Sbalit na jeden řádek']`));
  const summary = By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Úmrtí']]`);
  // příčina je drobná značka „+1“, datum zatím chybí
  assert.match(await (await el(summary)).getText(), /\+1/);
  await gone(By.xpath(`${death}//input[contains(@class,'date')]`));
  await click(summary);
  await el(By.xpath(`${death}//input[contains(@class,'date')]`));
});

test("Matriky jsou jen odkazem, dokud nejsou vyplněné", async () => {
  const area = By.xpath(`${editor}//textarea[starts-with(@placeholder,'Odkud údaje')]`);
  assert.equal((await driver.findElements(area)).length, 0, "prázdné Matriky nejsou vidět");
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Matriky (volný text)']`));
  const text = await el(area);
  await text.sendKeys("Matrika N 1890, fol. 12", Key.TAB);
  await driver.sleep(1000);
  // vyplněné zůstanou vidět i po novém načtení karty
  await el(area);
  assert.equal((await driver.findElements(By.xpath(`${editor}//button[normalize-space(.)='+ Matriky (volný text)']`))).length, 0);
});

test("rozložení karty jde v Nastavení zvolit: vždy jeden nebo vždy dva sloupce", async () => {
  const colDisplay = () =>
    driver.executeScript("const c = document.querySelector('.col-main'); return c ? getComputedStyle(c).display : null;");
  for (const [value, display] of [
    ["one", "contents"],
    ["two", "flex"],
    ["three", "grid"],
    ["auto", null],
  ]) {
    await click(By.css("header button[title='Nastavení']"));
    await el(By.css("[aria-modal]"));
    const select = await settingsField("card-layout");
    await driver.executeScript(
      "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }));",
      select,
      value,
    );
    await (await inModal(byText("Zavřít", "button"))).click();
    await gone(By.css("[aria-modal]"));
    await el(By.css(`.card-host[data-card-layout='${value}']`));
    if (display) assert.equal(await colDisplay(), display, `rozložení ${value}`);
    if (value === "three") {
      // Osoba | Události | Rodina vedle sebe
      const xs = await driver.executeScript(
        "const x = (s) => document.querySelector(s)?.getBoundingClientRect().left ?? null;" +
          "return [x('[data-pane=\"person\"]'), x('[data-pane=\"events\"]'), x('.col-side')];",
      );
      assert.ok(xs[0] < xs[1] && xs[1] < xs[2], `tři sloupce: ${xs}`);
    }
  }
});
