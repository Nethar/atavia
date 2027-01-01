// Nabídka Tisk a export: tisk stromu a vějířový graf rovnou z horní lišty.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, menu, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

test("Tisk a export › Tisk stromu a Vějířový graf přepnou na strom", async () => {
  await newTreeWithPerson();
  await menu("Tisk a export", "Tisk stromu…");
  await modal();
  assert.match(await (await inModal(By.css("label.row input"))).getAttribute("value"), /Jan/);
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));

  await menu("Tisk a export", "Vějířový graf…");
  await el(By.css("svg g.segment"));
  await el(By.css('button[data-mode="fan"].on'));
  // tisk z nabídky funguje i u vějíře
  await menu("Tisk a export", "Tisk stromu…");
  await modal();
  assert.match(await (await inModal(By.css("label.row input"))).getAttribute("value"), /Vějířový graf/);
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
  await click(byText("Příbuzenstvo", "button"));
});

test("Kontrola › Co je doložené ukáže strom předků s barvami, křížek v legendě ho vrátí", async () => {
  await click(By.css("[data-view=card]"));
  await menu("Kontrola", "Co je doložené");
  await el(By.css("svg g.fact"));
  await el(By.css("[data-evidence-legend]"));
  await click(By.css("[data-evidence-legend] button"));
  await gone(By.css("[data-evidence-legend]"));
  await gone(By.css("svg g.fact"));
  await el(By.css("svg g.node"));
});
