// Řádek s pramenem na kartě: v úzkém sloupci jsou strana a odkaz pod pramenem, aby byl
// vidět název knihy, v širokém je všechno na jednom řádku. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, el, gone, inModal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
/** Poloha pramene, strany, odkazu a křížku a šířka celého řádku. */
const layout = () =>
  driver.executeScript(`
    const row = document.querySelector(".citation .row");
    const box = (q) => { const r = row.querySelector(q).getBoundingClientRect(); return { x: r.x, y: r.y + r.height / 2, w: r.width }; };
    return { row: row.clientWidth, source: box("select"), page: box(".page"), url: box(".url"), remove: box(".remove") };
  `);
const sameLine = (a, b) => Math.abs(a.y - b.y) < 8;

test("název knihy má v úzkém sloupci místo a v širokém je vše na jednom řádku", async () => {
  await newTreeWithPerson();
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  await click(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`));
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Pramen']`));
  await (await inModal(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika N Třebíč 1890–1910");
  await (await inModal(By.xpath(".//button[normalize-space(.)='Uložit']"))).click();
  await gone(By.css("[aria-modal]"));
  await el(By.css(".citation .row"));

  await driver.wait(async () => !sameLine((await layout()).source, (await layout()).page), 5000, "strana má být pod pramenem");
  let l = await layout();
  assert.ok(l.source.w > l.row * 0.5, `pramen ${l.source.w} z ${l.row}`);
  assert.ok(sameLine(l.source, l.remove), "křížek zůstane u pramene");
  assert.ok(sameLine(l.page, l.url), "strana a odkaz jsou vedle sebe");
  assert.ok(l.page.w > 100 && l.url.w > 100, `strana ${l.page.w}, odkaz ${l.url.w}`);

  // jeden široký sloupec
  await driver.executeScript(`document.querySelector(".citation").style.width = "900px"`);
  await driver.wait(async () => sameLine((await layout()).source, (await layout()).page), 5000, "vše má být na jednom řádku");
  l = await layout();
  assert.ok(l.source.x < l.page.x && l.page.x < l.url.x && l.url.x < l.remove.x, "pořadí pramen, strana, odkaz, křížek");
});

test("víc pramenů má každý svůj rámeček a vyplněné se sbalí na jeden řádek", async () => {
  await driver.executeScript(`document.querySelector(".citation").style.width = ""`);
  const count = (css) => driver.executeScript("return document.querySelectorAll(arguments[0]).length", `.card-editor ${css}`);
  const waitCount = (css, n, message) => driver.wait(async () => (await count(css)) === n, 10000, message);
  const event = By.xpath(`${editor}//button[contains(@class,'toggle') or contains(@class,'summary')][starts-with(normalize-space(.),'Narození')]`);

  // jediný pramen rámeček ani šipku nemá; po přidání druhého zůstanou oba otevřené
  assert.equal(await count(".citation.boxed"), 0);
  await (await el(By.css(".citation .page"))).sendKeys("pag. 75");
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Pramen']`));
  await waitCount(".citation.boxed", 2, "chybí rámečky");
  assert.equal(await count(".citation.folded"), 0);

  // sbalit a rozbalit šipkou vlevo
  await click(By.css('.citation button[title="Sbalit pramen"]'));
  await waitCount(".citation.folded", 1, "pramen se nesbalil");
  // getText vynechá text zkrácený třemi tečkami, proto textContent
  const folded = await driver.executeScript("return document.querySelector('.citation.folded').textContent");
  assert.match(folded, /Matrika N Třebíč 1890–1910/);
  assert.match(folded, /pag\. 75/);
  await click(By.css('.citation button[title="Rozbalit pramen"]'));
  await waitCount(".citation.folded", 0, "pramen se nerozbalil");

  // znovu otevřená událost: vyplněný pramen je sbalený, prázdný čeká na doplnění
  await click(event);
  await waitCount(".citation", 0, "událost se nesbalila");
  await click(event);
  await waitCount(".citation.boxed", 2, "prameny se neukázaly");
  assert.equal(await count(".citation.folded"), 1);

  // odebráním druhého zbude jediný, otevřený a bez rámečku
  await click(By.css(".citation.boxed:not(.folded) .remove"));
  await waitCount(".citation", 1, "pramen se neodebral");
  assert.equal(await count(".citation.boxed"), 0);
  assert.equal(await (await el(By.css(".citation .page"))).getAttribute("value"), "pag. 75");
});
