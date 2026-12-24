// Události mezi křtem a úmrtím se řadí podle data: rozbalená zůstává na místě, zařadí se po
// sbalení a chvilku je podbarvená. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, el, gone, Key, newTreeWithPerson, settled, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const pane = "//*[@data-pane='events']";
const opened = `${pane}//div[contains(concat(' ',@class,' '),' event ')]`;
/** Názvy událostí v řádcích shora dolů (u rozbalené vlastní události z políčka). */
const names = () =>
  driver.executeScript(
    "return [...document.querySelectorAll('[data-pane=\"events\"] .event')].map((e) => { const k = e.querySelector('.kind'); return k.value ?? k.textContent.trim(); })",
  );
const waitNames = (list) => driver.wait(async () => JSON.stringify(await names()) === JSON.stringify(list), 5000).catch(async () => assert.deepEqual(await names(), list));
const collapse = () => click(By.xpath(`${opened}//button[@aria-expanded='true']`));

async function addCustom(name, date) {
  await driver.executeScript(
    "arguments[0].value = '__custom'; arguments[0].dispatchEvent(new Event('change', { bubbles: true }));",
    await el(By.xpath(`${pane}//select[option[@value='__custom']]`)),
  );
  await (await el(By.xpath(`${opened}//input[contains(@class,'kind')]`))).sendKeys(name);
  await (await el(By.xpath(`${opened}//input[contains(@class,'date')]`))).sendKeys(date, Key.TAB);
}

test("událost se zařadí podle data až po sbalení", async () => {
  await newTreeWithPerson();
  await addCustom("Test 1", "10.10.1955");
  await collapse();
  await addCustom("Test 2", "5.10.1950");
  // uložení po opuštění políčka událost pod rukama nepřesune
  await settled();
  await new Promise((r) => setTimeout(r, 1200));
  await waitNames(["Narození", "Test 1", "Test 2", "Úmrtí"]);
  assert.equal((await driver.findElements(By.xpath(opened))).length, 1, "událost zůstala rozbalená");

  await collapse();
  await el(By.xpath(`${pane}//button[contains(@class,'moved')][.//span[normalize-space(.)='Test 2']]`));
  await waitNames(["Narození", "Test 2", "Test 1", "Úmrtí"]);
  await gone(By.xpath(`${pane}//*[contains(@class,'moved')]`));

  // samotné zařazení se neukládá jako další úprava: Zpět vrátí poslední zapsaný údaj
  await click(By.xpath(`${pane}//button[contains(@class,'summary')][.//span[normalize-space(.)='Test 1']]`));
  const date = await el(By.xpath(`${opened}//input[contains(@class,'date')]`));
  await date.sendKeys(Key.END, ...Array(10).fill(Key.BACK_SPACE), "1.2.1940", Key.TAB);
  await settled();
  await waitNames(["Narození", "Test 2", "Test 1", "Úmrtí"]);
  await collapse();
  await waitNames(["Narození", "Test 1", "Test 2", "Úmrtí"]);
  await new Promise((r) => setTimeout(r, 1000));
  await click(By.css("button[title^='Zpět']"));
  await waitNames(["Narození", "Test 2", "Test 1", "Úmrtí"]);
});

test("událost přidaná, než doběhne uložení předchozí změny, nezmizí", async () => {
  await newTreeWithPerson();
  await settled();
  // pomalé uložení: jádro odpoví až po přidání další události
  const slowed = await driver.executeScript(`
    const real = window.fetch;
    window.slowSaves = 0;
    window.fetch = async (...args) => {
      const answer = await real(...args);
      if (String(args[0]?.url ?? args[0]).includes("update_person")) {
        await new Promise((r) => setTimeout(r, 1500));
        window.slowSaves++;
      }
      return answer;
    };
    window.realFetch = real;
    return window.fetch !== real;`);
  assert.ok(slowed);
  try {
    await addCustom("Test 1", "10.10.1955");
    await collapse();
    await addCustom("Test 2", "");
    assert.equal(await driver.executeScript("return window.slowSaves"), 0, "událost přidána během ukládání");
    await driver.wait(() => driver.executeScript("return window.slowSaves > 0"), 5000);
    await settled();
    await waitNames(["Narození", "Test 1", "Test 2", "Úmrtí"]);
  } finally {
    await driver.executeScript("window.fetch = window.realFetch;");
  }
  await (await el(By.xpath(`${opened}//input[contains(@class,'date')]`))).sendKeys("5.10.1950", Key.TAB);
  await settled();
  await collapse();
  await waitNames(["Narození", "Test 2", "Test 1", "Úmrtí"]);
});

test("karta načtená během dalšího ukládání rozepsané události nevrátí ani nepřeřadí", async () => {
  await newTreeWithPerson();
  await settled();
  // karta po prvním uložení dorazí, až když běží druhé uložení
  await driver.executeScript(`
    const real = window.realFetch = window.fetch;
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    let saves = 0, cards = 0, second;
    const started = new Promise((r) => (second = r));
    window.lateCard = 0;
    window.fetch = async (...args) => {
      const url = String(args[0]?.url ?? args[0]);
      const save = url.includes("update_person") ? ++saves : 0;
      const card = url.includes("person_card") && saves ? ++cards : 0;
      const answer = await real(...args);
      if (save === 2) { second(); await sleep(1500); }
      if (card === 1) { await started; await sleep(300); window.lateCard++; }
      return answer;
    };`);
  try {
    await addCustom("Test 1", "10.10.1955");
    await collapse();
    await addCustom("Test 2", "5.10.1950");
    await driver.wait(() => driver.executeScript("return window.lateCard > 0"), 8000, "první karta nedorazila");
    await driver.sleep(400);
    assert.deepEqual(await names(), ["Narození", "Test 1", "Test 2", "Úmrtí"], "během ukládání");
    await driver.sleep(2000);
    await settled();
    assert.deepEqual(await names(), ["Narození", "Test 1", "Test 2", "Úmrtí"], "po uložení");
  } finally {
    await driver.executeScript("window.fetch = window.realFetch;");
  }
});
