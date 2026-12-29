// První pramen v rodokmenu založený přímo na kartě osoby se připojí k události, i když se
// karta během vyplňování okna zápisu uloží a načte znovu. Syntetická data.
import { test } from "node:test";
import { assert, By, containing, driver, el, gone, Key, menu, newTreeWithPerson, useApp } from "./helpers.mjs";
import { addRecord, chosenSource, field, inTop, newBook, button, openEvent, openRow, pasteImage, pickSource, press, saveRecord, setTitle, waitPhotos, waitRows } from "./records.mjs";

useApp({ inlineCard: true });

test("první pramen založený u narození na kartě se k narození připojí", async () => {
  await newTreeWithPerson();
  await openEvent("Narození");
  // rozepsané datum se uloží po opuštění políčka, karta se tedy načte znovu při otevřeném okně
  const date = await el(By.css(".card-editor input.date"));
  await date.sendKeys("3.2.1900", Key.TAB);
  await addRecord();
  await new Promise((r) => setTimeout(r, 1200));
  await (await inTop(By.css("textarea"))).sendKeys("Jan, syn Josefa");
  await newBook("Matrika N Třebíč 1890–1910");
  await (await field("Strana")).sendKeys("fol. 12");
  await saveRecord();
  await waitRows((r) => r.length === 1 && r[0][0] === "Matrika N Třebíč 1890–1910" && r[0][1] === "fol. 12", "zápis u narození chybí");
  // po uložení karty všechno zůstane
  await new Promise((r) => setTimeout(r, 1200));
  await openRow(0);
  assert.equal(await (await field("Strana")).getAttribute("value"), "fol. 12");
  assert.equal(await (await inTop(By.css("textarea"))).getAttribute("value"), "Jan, syn Josefa");
  await press("Zrušit");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 0, 5000);
});

/** Vloží text jako při Ctrl+V (WebDriver schránku neovládá). */
const pasteText = (input, text) =>
  driver.executeScript(
    `const i = arguments[0]; i.focus();
     const dt = new DataTransfer(); dt.setData("text/plain", arguments[1]);
     i.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));
     i.value = arguments[1]; i.dispatchEvent(new Event("input", { bubbles: true }));`,
    input,
    text,
  );
const value = async (label) => (await field(label)).getAttribute("value");

test("popis knihy v jednom řádku vložený do výběru pramene knihu založí a příště najde", async () => {
  const LINE = "Matrika O 1878–1899, Lhota, Zhoř, sign. Ka II 26, inv. č. 3021, Zemský archiv v Opavě";
  const TITLE = "Matrika O 1878–1899, Lhota, Zhoř";
  await addRecord();
  const picker = await inTop(By.css("[data-source-picker]"));
  await picker.click();
  await pasteText(picker, LINE);
  await inTop(By.css("input.title"));
  assert.equal(await value("Název"), TITLE);
  assert.equal(await value("Archiv"), "Zemský archiv v Opavě");
  assert.equal(await value("Signatura"), "Ka II 26");
  assert.equal(await value("Poznámka"), "inv. č. 3021");
  await driver.wait(async () => (await value("Obce")) === "Lhota, Zhoř", 5000, "obce se nedoplnily");
  await saveRecord();

  // stejná kniha podruhé: jen se vybere a doplní se strana
  await addRecord();
  await pasteText(await inTop(By.css("[data-source-picker]")), `${LINE}, fol. 3`);
  await inTop(containing(`Kniha už v rodokmenu je: „${TITLE}“.`));
  assert.equal(await chosenSource(), TITLE);
  assert.equal(await value("Strana"), "fol. 3");
  await press("Zrušit");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 0, 5000);
});

test("kniha, která už v rodokmenu je, se podruhé nezaloží", async () => {
  const TITLE = "Matrika O 1878–1899, Lhota, Zhoř";
  const LINE = `${TITLE}, sign. Ka II 26, Zemský archiv v Opavě, fol. 8`;
  const offer = containing("Tuhle knihu už v rodokmenu nejspíš máte", "span");
  const setField = async (label, text) => {
    const input = await field(label);
    await input.clear();
    await input.sendKeys(text);
  };

  // celý řádek vložený do názvu nové knihy vybere tu existující
  await addRecord();
  await pickSource("+ Nová kniha");
  await pasteText(await inTop(By.css("input.title")), LINE);
  await inTop(containing(`Kniha už v rodokmenu je: „${TITLE}“.`));
  assert.equal(await chosenSource(), TITLE);
  assert.equal(await value("Strana"), "fol. 8");
  // přesto jde založit nová; stejná kniha se pak už nenabízí
  await press("Přesto založit novou");
  await inTop(By.css("input.title"));
  assert.equal(await value("Název"), TITLE);
  await driver.sleep(1000);
  assert.equal((await driver.findElements(offer)).length, 0);
  await saveRecord();

  // při psaní se kniha jen nabídne a po dopsání znaku nabídka zmizí
  await addRecord();
  await newBook("Oddaní Lhota");
  await setField("Archiv", "Zemský archiv v Opavě");
  await setField("Signatura", "Ka II 26");
  await inTop(offer);
  await (await field("Signatura")).sendKeys("9");
  await gone(offer);
  await setField("Signatura", "Ka II 26");
  await inTop(offer);
  await (await field("Strana")).sendKeys("fol. 9");
  // liší se název: při uložení se program zeptá a použije knihu z rodokmenu
  await press("Uložit");
  await press("Použít knihu z rodokmenu");
  await gone(By.css("[aria-modal]"));
  await waitRows((r) => r.length === 4 && r.slice(1).every((x) => x[0] === TITLE), "zápis není u existující knihy");
  await driver.sleep(1200); // karta se ukládá sama

  // sloučení dvojité knihy: stejná je nahoře a rovnou vybraná
  await menu("Rodokmen", "Prameny…");
  const books = () => driver.findElements(By.xpath(`//*[@aria-modal]//li/button[contains(., '${TITLE}')]`));
  await driver.wait(async () => (await books()).length === 2, 5000, "kniha má být dvakrát");
  await (await books())[0].click();
  await press("⋯");
  await (await el(containing("Sloučit do…", "button"))).click();
  const picked = () => driver.executeScript("const o = document.querySelector('.merge select')?.selectedOptions[0]; return o && [o.textContent, o.parentElement.label]");
  await driver.wait(async () => (await picked())?.[1] === "Nejspíš tatáž kniha", 5000, "stejná kniha není nabídnutá");
  assert.match((await picked())[0], /Lhota, Zhoř/);
  await press("Sloučit");
  await press("Ano");
  await driver.wait(async () => (await books()).length === 1, 5000, "knihy se nesloučily");
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
});

test("řádek se svazkem a stranou se ve výběru i v názvu rozdělí stejně", async () => {
  const LINE = "Matrika O Lhota 1878–1899, svazek V, Zemský archiv v Opavě, sign. Ka II 27, fol. 1, č. 4";
  const check = async () => {
    await driver.wait(async () => (await value("Název")) === "Matrika O Lhota 1878–1899, svazek V", 5000, "název se nezkrátil");
    assert.equal(await value("Archiv"), "Zemský archiv v Opavě");
    assert.equal(await value("Signatura"), "Ka II 27");
    await driver.wait(async () => (await value("Svazek")) === "V", 5000, "svazek se nedoplnil");
    assert.equal(await value("Obce"), "Lhota");
  };
  await addRecord();
  await pasteText(await inTop(By.css("[data-source-picker]")), LINE);
  await inTop(By.css("input.title"));
  await check();
  // stejný řádek vložený do názvu, když je archiv i signatura už vyplněná
  await pasteText(await inTop(By.css("input.title")), LINE);
  await check();
  // text, který měl zůstat názvem, se vrátí celý
  await inTop(containing("Strana „fol. 1, č. 4“ se doplní do zápisu."));
  await press("Vrátit vložený text");
  assert.equal(await value("Název"), LINE);
  await driver.sleep(400);
  assert.equal(await value("Název"), LINE);
  assert.equal((await driver.findElements(containing("Vrátit vložený text"))).length, 0);
  await press("Zrušit");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 0, 5000);
});

test("celý popis zápisu vložený do názvu se rozdělí do políček", async () => {
  await addRecord();
  await pickSource("+ Nová kniha");
  const title = await inTop(By.css("input.title"));
  await pasteText(title, "Gemeinde Solca 1878, V., Ka II 28, fol. 1, č. 4");
  await inTop(containing("Strana „fol. 1, č. 4“ se doplní do zápisu."));
  assert.equal(await (await field("Signatura")).getAttribute("value"), "Ka II 28");
  await driver.wait(async () => (await value("Svazek")) === "V", 5000, "svazek se nedoplnil");
  assert.equal(await value("Obce"), "Solca");
  // popis zápisu není název knihy: název se složí a jde dál měnit políčky, konec období chybí
  const NAME = "Matrika N Solca 1878–1899, svazek V";
  assert.equal(await title.getAttribute("value"), "Matrika N Solca 1878, svazek V");
  await (await inTop(By.css('input[placeholder="do roku"]'))).sendKeys("1899");
  await driver.wait(async () => (await title.getAttribute("value")) === NAME, 5000, "název se nesložil znovu");
  // zabalená kniha je v jednom řádku a políčka nejsou vidět
  await press("▾ Údaje o knize");
  await inTop(button(`▸ ${NAME}, Zemský archiv v Opavě, Ka II 28`));
  assert.equal(await title.isDisplayed(), false);
  assert.equal(await value("Strana"), "fol. 1, č. 4");
  // totéž z prvního řádku textu
  await (await inTop(By.css("textarea"))).sendKeys("Gemeinde Lhota 1880, sign. 12, fol. 7");
  await press("Vyplnit");
  // než se otevře nová kniha, je v okně ještě skrytý formulář té předchozí a hned nato se vymění
  const newTitle = () => value("Název").catch(() => "");
  await driver.wait(async () => (await newTitle()) === "Matrika N Lhota 1880", 5000, "nová kniha se nevyplnila");
  assert.equal(await value("Signatura"), "12");
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
});

test("nová kniha má předvyplněný archiv, druh a obec a založí se až se zápisem", async () => {
  const place = await el(By.css('.card-editor input[placeholder="Místo"]'));
  await place.sendKeys("Lhota 12", Key.TAB);
  await driver.sleep(1200);
  const count = () =>
    driver.executeAsyncScript("const done = arguments[0]; window.__TAURI_INTERNALS__.invoke('sources_list').then((l) => done(l.length), (e) => done(String(e)))");
  const before = await count();
  const kind = (name) => inTop(By.xpath(`.//button[contains(@class,'chip')][contains(., '${name}')]`));
  await addRecord();
  await pickSource("+ Nová kniha");
  await inTop(containing("předvyplněné podle události"));
  assert.equal(await value("Archiv"), "Zemský archiv v Opavě");
  assert.equal(await value("Obce"), "Lhota");
  assert.equal(await (await kind("narození")).getAttribute("aria-pressed"), "true");
  assert.equal(await value("Název"), "Matrika N Lhota");
  // kurzor je v názvu a složený název je označený, vložený text ho nahradí; seznam archivů je
  // zavřený, archiv vidět a bez psaní se název skládá dál
  assert.deepEqual(
    await driver.executeScript(`const a = document.activeElement, r = document.querySelector("[aria-modal] .book").getBoundingClientRect();
      return [a.className.includes("title"), a.value.slice(a.selectionStart, a.selectionEnd), r.top >= 0, !!document.querySelector("[role=listbox]")];`),
    [true, "Matrika N Lhota", true, false],
  );
  await (await field("Signatura")).sendKeys("77");
  await (await inTop(By.css('input[placeholder="od roku"]'))).sendKeys("1880");
  await driver.wait(async () => (await value("Název")) === "Matrika N Lhota 1880", 5000, "název se přestal skládat");
  // vlastní název předvyplněné údaje přepíše a kronika nemá druh zápisů
  await setTitle("Matrika Z Zhoř 1850–1870");
  await driver.wait(async () => (await value("Obce")) === "Zhoř", 5000, "obec se z názvu nepřepsala");
  assert.equal(await (await kind("zemřelí")).getAttribute("aria-pressed"), "true");
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
  assert.equal(await count(), before, "zrušený zápis nesmí knihu založit");

  await addRecord();
  await pickSource("+ Nová kniha");
  await setTitle("Kronika obce");
  await (await field("Strana")).sendKeys("5");
  await driver.wait(async () => (await (await kind("narození")).getAttribute("aria-pressed")) === "false", 5000, "druh zůstal zapnutý");
  await saveRecord();
  assert.equal(await count(), before + 1);
});

test("stránka se snímkem zkopírovaná z webu archivu se dá vložit rovnou do pramene", async () => {
  const PAGE = `DIGITÁLNÍ BADATELNA
1 / 10
Zobrazeno 95
O • Albrechtice, Karviná, Solca, Stonava
7

ZAO
1853-1877
NAD 165 Sbírka matrik Severomoravského kraje I • č. pom. • sign. Ka II 20 • inv.č. 3015`;
  const TITLE = "Matrika O Albrechtice, Karviná, Solca, Stonava 1853–1877";
  await addRecord();
  await pasteText(await inTop(By.css("[data-source-picker]")), PAGE);
  await inTop(By.css("input.title"));
  assert.equal(await value("Název"), TITLE);
  assert.equal(await value("Signatura"), "Ka II 20");
  assert.equal(await value("Strana"), "snímek 7");
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
  // totéž do názvu, kde je po založení nové knihy kurzor
  await addRecord();
  await pickSource("+ Nová kniha");
  await pasteText(await inTop(By.css("input.title")), PAGE);
  await driver.wait(async () => (await value("Signatura")) === "Ka II 20", 5000, "stránka vložená do názvu knihu nevyplnila");
  assert.equal(await value("Název"), TITLE);
  assert.equal(await value("Strana"), "snímek 7");
  await saveRecord();
  await addRecord();
  await pasteText(await inTop(By.css("[data-source-picker]")), PAGE.replace("\n7\n", "\n8\n"));
  await inTop(containing(`Kniha už v rodokmenu je: „${TITLE}“.`));
  assert.equal(await value("Strana"), "snímek 8");
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
});

test("nový zápis má kurzor v prameni, seznam se sám nerozbalí a jde tam vložit popis, přepis i fotka", async () => {
  await addRecord();
  const picker = await inTop(By.css("[data-source-picker]"));
  const focus = () => driver.executeScript("return [document.activeElement === arguments[0], !!document.querySelector('[role=listbox]')]", picker);
  await driver.wait(async () => (await focus())[0], 5000, "kurzor není v prameni");
  assert.deepEqual(await focus(), [true, false]);
  // psaním se seznam rozbalí, Escape ho zavře a okno nechá
  await driver.actions().sendKeys("x").perform();
  assert.deepEqual(await focus(), [true, true]);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  assert.deepEqual(await focus(), [true, false]);

  // celý přepis: kniha a strana z prvního řádku, text do prázdného přepisu
  const text = "Matrika N Lhota 1837–1890, Státní oblastní archiv v Hradci Králové, sign. 3134, str. 50\nJan, syn Josefa";
  await pasteText(picker, text);
  await inTop(By.css("input.title"));
  assert.equal(await value("Název"), "Matrika N Lhota 1837–1890");
  assert.equal(await value("Archiv"), "Státní oblastní archiv v Hradci Králové");
  assert.equal(await value("Signatura"), "3134");
  assert.equal(await value("Strana"), "str. 50");
  assert.equal(await (await inTop(By.css(".field.text textarea"))).getAttribute("value"), text);

  // fotka vložená s kurzorem v prameni je pořád fotka
  await pasteImage(picker);
  await waitPhotos(1);
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
});
