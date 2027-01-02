// Úpravy přímo na kartě osoby (jako v Ancestry 1): bez tlačítka Upravit, změna
// se uloží po opuštění políčka a jde vrátit tlačítkem Zpět. Syntetická data.
import { after, test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, newTreeWithPerson, settingsField, settled, useApp } from "./helpers.mjs";

// rozložení karty zůstává v úložišti programu; zápis se při ukončení programu nesmí ztratit,
// jinak by další soubory testů měly kartu ve třech sloupcích
after(async () => {
  await driver?.executeScript("localStorage.setItem('cardLayout', 'auto'); localStorage.removeItem('cardColumns2'); localStorage.removeItem('cardColumns3')").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
});

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";

/** Šedý text v prázdném řádku úmrtí: „žije“, nebo „doplnit“. */
const emptyDeath = (text) =>
  By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Úmrtí']]/span[contains(@class,'empty')][normalize-space(.)='${text}']`);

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

  // prázdné úmrtí: u žijící osoby „žije“, po odškrtnutí „doplnit“
  const living = By.xpath(`${editor}//label[normalize-space(.)='žijící']/input`);
  await el(emptyDeath("žije"));
  await click(living);
  await el(emptyDeath("doplnit"));
  // nejdřív se uloží odškrtnutí; jinak by „žije“ v záhlaví bylo ještě to staré a Zpět by se
  // po úmrtí vrátilo k nežijící osobě
  await gone(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='žije']"));
  await click(living);
  await el(emptyDeath("žije"));
  await el(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='žije']"));

  // datum úmrtí do připraveného řádku: osoba už nežije
  await openEvent("Úmrtí");
  const death = await el(
    By.xpath(`${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Úmrtí']]//input[contains(@class,'date')]`),
  );
  await death.sendKeys("5.11.1975", Key.TAB);
  assert.equal(await (await el(living)).isSelected(), false, "vyplněné úmrtí odškrtne žijící samo");
  await gone(By.xpath("//span[contains(@class,'flag') and normalize-space(.)='žije']"));
  // roky života hned za jménem v záhlaví
  await el(By.xpath("//span[@data-name='years'][contains(.,'1975)')]"));
  // volba v Nastavení › Karta osoby roky schová, zapnutím se vrátí
  for (const on of [false, true]) {
    await click(By.css("button[title='Nastavení']"));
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
  await click(By.xpath("//button[@data-id][contains(normalize-space(.), 'Testovacíová')]"));
  await el(containing("Josef Testovacíová", "h1"));
});


test("zaškrtnutí Uzamčeno na kartě hned zamkne údaje, bez chybové hlášky", async () => {
  // malé okno, aby karta rolovala; zamknutí nesmí posunout obsah
  await driver.manage().window().setRect({ width: 1000, height: 500 });
  // karta se po zmenšení okna přeskládá; klik hned poté by mohl padnout vedle
  await settled();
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

test("+ zaopatřil u úmrtí přidá políčko, karta neposkočí a připravená příčina se uloží", async () => {
  // pokračuje na osobě z předchozích testů (odemčená, bez úmrtí)
  await driver.manage().window().setRect({ width: 1000, height: 500 });
  const death = `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Úmrtí']]`;
  // odemčení z předchozího testu se ukládá samo a karta se po uložení překreslí; klik myší na
  // souřadnice by jinak (na Windows) trefil vedlejší tlačítko, proto se počká na ustálení
  await settled();
  await openEvent("Úmrtí");
  await settled();
  const add = await el(By.xpath(`${death}//button[normalize-space(.)='+ zaopatřil']`));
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
  const rites = await el(By.xpath(`${death}//div[contains(@class,'row')][.//span[normalize-space(.)='zaopatřil']]//input`));
  assert.ok(await rites.isDisplayed(), "prázdné políčko zůstane, dokud se nevyplní");
  await driver.actions().move({ origin: cause }).click().sendKeys("tuberkulóza", Key.TAB).perform();
  // po uložení zůstane příčina i v nově načtené kartě
  await driver.sleep(1000);
  const saved = await el(By.xpath(`${death}//div[contains(@class,'row')][.//span[normalize-space(.)='příčina']]//input`));
  assert.equal(await saved.getAttribute("value"), "tuberkulóza");
});

test("narození, křest, biřmování, úmrtí a pohřeb jdou přidat jen jednou", async () => {
  // pokračuje na téže osobě: řádky Narození a Úmrtí na kartě už jsou
  const select = `${editor}//select[option[normalize-space(.)='+ Přidat událost…']]`;
  const offered = () =>
    driver.executeScript("return [...arguments[0].options].map((o) => o.textContent.trim())", driver.findElement(By.xpath(select)));
  assert.deepEqual(await offered(), ["+ Přidat událost…", "Křest", "Biřmování", "Pohřeb", "Sčítání lidu", "Jiná událost…"]);

  await driver.executeScript(
    "const s = arguments[0]; s.value = 'burial'; s.dispatchEvent(new Event('change', { bubbles: true }))",
    await el(By.xpath(select)),
  );
  const burial = `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Pohřeb']]`;
  await el(By.xpath(burial));
  await driver.wait(async () => !(await offered()).includes("Pohřeb"), 5000, "druhý pohřeb se dál nabízí");

  // po odebrání se druh zase nabídne
  await click(By.xpath(`${burial}//button[normalize-space(.)='✕']`));
  await driver.wait(async () => (await offered()).includes("Pohřeb"), 5000, "odebraný pohřeb se nenabízí");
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
  const columnCount = () =>
    driver.executeScript("const c = document.querySelector('.card-host > .card'); return c.className.match(/cols-(\\d)/)[1];");
  for (const [value, count] of [
    ["one", "1"],
    ["two", "2"],
    ["three", "3"],
    ["auto", null],
  ]) {
    await click(By.css("button[title='Nastavení']"));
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
    if (count) assert.equal(await columnCount(), count, `rozložení ${value}`);
    if (value === "three") {
      // Osoba | Události | Rodina vedle sebe
      const xs = await driver.executeScript(
        "const x = (s) => document.querySelector(s)?.getBoundingClientRect().left ?? null;" +
          "return [x('[data-pane=\"person\"]'), x('[data-pane=\"events\"]'), x('[data-section=\"parents\"]')];",
      );
      assert.ok(xs[0] < xs[1] && xs[1] < xs[2], `tři sloupce: ${xs}`);
      // Bydliště, vzdělání a povolání hned pod Událostmi, Další údaje hned pod Osobou
      const gaps = await driver.executeScript(
        "const r = (n) => document.querySelector(`[data-pane=\"${n}\"]`).getBoundingClientRect();" +
          "const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);" +
          "return [['events', 'periods'], ['person', 'details']].map(([a, b]) => [r(b).left - r(a).left, (r(b).top - r(a).bottom) / rem]);",
      );
      for (const [dx, dy] of gaps) assert.ok(Math.abs(dx) < 1 && Math.abs(dy - 1) < 0.2, `rámečky pod sebou: ${JSON.stringify(gaps)}`);
    }
  }
});

test("šířka sloupců karty jde změnit čárou mezi nimi a pamatuje se", async () => {
  const setLayout = (value) =>
    driver.executeScript(
      "localStorage.setItem('cardLayout', arguments[0]);" +
        "window.dispatchEvent(new StorageEvent('storage', { key: 'cardLayout' }));",
      value,
    );
  const widths = () =>
    driver.executeScript(
      "return getComputedStyle(document.querySelector('.card-host > .card')).gridTemplateColumns.split(' ').map(parseFloat);",
    );
  const splitters = () => driver.findElements(By.css("[data-card-splitter] [role=separator]"));
  const near = (a, b, message) => assert.ok(Math.abs(a - b) <= 2, `${message}: ${a} / ${b}`);
  await driver.manage().window().setRect({ width: 1400, height: 900 });
  // menší písmo: nejmenší šířky sloupců se vejdou i na malou obrazovku
  await driver.executeScript("document.documentElement.style.fontSize = '8px'");
  try {
    await setLayout("one");
    await driver.wait(async () => (await splitters()).length === 0, 5000);

    // dva sloupce: tažení myší zúží levý sloupec, součet zůstane
    await setLayout("two");
    await driver.wait(async () => (await splitters()).length === 1, 5000);
    const before = await widths();
    await driver.actions().move({ origin: (await splitters())[0] }).press().move({ origin: "pointer", x: -40, y: 0 }).release().perform();
    const dragged = await widths();
    near(dragged[0], before[0] - 40, "levý sloupec po tažení");
    near(dragged[0] + dragged[1], before[0] + before[1], "součet šířek");

    // tři sloupce mají vlastní šířky; druhá čára nemění první sloupec a Události sahají přesně do svého
    await setLayout("three");
    await driver.wait(async () => (await splitters()).length === 2, 5000);
    const three = await widths();
    near(three[0], three[2], "tři sloupce začínají stejně široké");
    await (await splitters())[1].sendKeys(Key.ARROW_RIGHT, Key.ARROW_RIGHT);
    await (await splitters())[0].sendKeys(Key.ARROW_LEFT);
    const moved = await widths();
    near(moved[0], three[0] - 10, "první sloupec");
    near(moved[1], three[1] + 30, "druhý sloupec");
    near(moved[2], three[2] - 20, "třetí sloupec");
    const events = await driver.executeScript("return document.querySelector('[data-pane=\"events\"]').getBoundingClientRect().width;");
    near(events, moved[1], "Události vyplní druhý sloupec");

    // návrat ke dvěma: poměr se pamatuje, Home (jako dvojklik) vrátí výchozí
    await setLayout("two");
    await driver.wait(async () => (await splitters()).length === 1, 5000);
    near((await widths())[0], dragged[0], "zapamatovaná šířka");
    await (await splitters())[0].sendKeys(Key.HOME);
    near((await widths())[0], before[0], "výchozí šířka");

    // když se nejmenší šířky nevejdou, čára není
    await driver.executeScript("document.documentElement.style.fontSize = '60px'");
    await driver.wait(async () => (await splitters()).length === 0, 5000);
  } finally {
    await driver.executeScript("document.documentElement.style.fontSize = ''");
    await setLayout("auto");
  }
});
