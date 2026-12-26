// Boxy přidané do upraveného stromu rychle po sobě zůstanou všechny: strom načtený po dřívějším
// uložení nesmí přepsat novější úpravu, kterou by pak další uložení ztratilo. Syntetická data.
import { test } from "node:test";
import { assert, By, driver, el, newEmptyTree, newTreeWithPerson, settled, useApp } from "./helpers.mjs";

useApp();

const COUNT = 24;

test("osoby přetažené rychle po sobě se neztratí", async () => {
  await newTreeWithPerson();
  await newEmptyTree("Rychle");
  await el(By.css(".views svg[data-ready]"));
  // různé pauzy, aby některá úprava přišla právě mezi uložení a opětovné načtení stromu
  await driver.executeAsyncScript(
    `const [count, done] = arguments;
     (async () => {
       const ids = [];
       for (let i = 0; i < count; i++) {
         const person = {
           sex: 'Male', living: true, locked: false, events: [], attributes: [], notes: [],
           names: [{ given: 'Osoba' + i, surname: 'Rychlá', kind: 'Primary', prefix_title: '', suffix_title: '' }],
         };
         ids.push((await window.__TAURI_INTERNALS__.invoke('create_person', { data: person })).value);
       }
       const svg = document.querySelector('.views svg');
       const r = svg.getBoundingClientRect();
       for (const [i, id] of ids.entries()) {
         const at = { clientX: r.left + 60 + (i % 6) * 100, clientY: r.top + 60 + Math.floor(i / 6) * 80 };
         svg.dispatchEvent(new CustomEvent('persondrop', { bubbles: true, detail: { id, ...at } }));
         await new Promise((next) => setTimeout(next, i % 12));
       }
     })().then(() => done(), (e) => done(String(e?.message ?? e)));`,
    COUNT,
  ).then((error) => assert.equal(error ?? null, null));
  // ukládání běží ve frontě a na pomalém počítači chvíli trvá; počet se pak už nesmí změnit
  const shown = async () => (await driver.findElements(By.css(".views svg g.node"))).length;
  await driver.wait(async () => (await shown()) === COUNT, 30000).catch(() => {});
  await settled();
  assert.equal(await shown(), COUNT);
  // a všechny jsou i uložené v rodokmenu
  const saved = await driver.executeAsyncScript(
    `const done = arguments[0]; const { invoke } = window.__TAURI_INTERNALS__;
     invoke('list_views').then((l) => invoke('get_view', { id: l[0].id })).then((v) => done(v.data.boxes.length), (e) => done(String(e?.message ?? e)));`,
  );
  assert.equal(saved, COUNT);
});
