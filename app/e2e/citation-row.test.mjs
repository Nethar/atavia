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
