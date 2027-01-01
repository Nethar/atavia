// Zálohy rodokmenu: u každé je vidět, v čem se liší od dnešního stavu.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, byText, containing, driver, el, exe, inModal, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-zalohy-"));
const file = path.join(dir, "Rodina.atavia");

const call = async (cmd, args = {}) => {
  const r = await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ value: v }), (e) => done({ error: String(e?.message ?? e) }));",
    cmd,
    args,
  );
  assert.equal(r.error, undefined, `${cmd}: ${r.error}`);
  return r.value;
};
const person = (given) => ({
  sex: "Male",
  living: true,
  locked: false,
  names: [{ given, surname: "Zálohový", kind: "Primary", prefix_title: "", suffix_title: "" }],
  events: [],
  attributes: [],
  notes: [],
});
const backups = () => call("list_backups", { path: file });
const diffs = async () => {
  await menu("Rodokmen", "Údaje o rodokmenu");
  await (await el(byText("Zálohy…", "button"))).click();
  await el(byText("Zálohy rodokmenu", "h2"));
  return driver.wait(async () => {
    const texts = await driver.executeScript(
      "return [...document.querySelectorAll('[aria-modal] .diff')].map((e) => e.textContent.trim())",
    );
    return texts.length > 0 && texts.every((t) => t !== "porovnává se…") && texts;
  }, 15000);
};

useApp();

after(async () => {
  await call("close_tree").catch(() => {});
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
});

test("u zálohy je napsané, kolik osob v ní chybí a kolik je jiných", async () => {
  await call("new_tree", { path: file });
  for (const given of ["Adam", "Bedřich"]) await call("create_person", { data: person(given) });
  await call("close_tree");
  // zálohy ze zakládání pryč; záloha má v názvu čas na sekundy, další proto až v jiné sekundě
  await driver.wait(async () => (await backups()).length > 0, 10000);
  await new Promise((r) => setTimeout(r, 1100));
  const old = await backups();
  spawn(exe, [file], { stdio: "ignore" });
  await el(containing("Zálohový", "h1"), 20000);
  await driver.wait(async () => (await backups()).length > old.length, 10000);
  for (const b of old) rmSync(b.path, { force: true });
  assert.deepEqual(await diffs(), ["stejné jako teď"]);
  await (await inModal(byText("Zavřít", "button"))).click();

  await call("create_person", { data: person("Cyril") });
  await call("create_person", { data: person("David") });
  await call("update_person", { id: 1, data: person("Adam Jan") });
  // poškozená záloha se pozná a ostatním nevadí
  const [good] = await backups();
  writeFileSync(good.path.replace(/\d{4}-\d\d-\d\d /, "2020-01-01 "), "nic");
  assert.deepEqual(await diffs(), ["o 2 osoby méně, 1 osoba upravená", "nejde přečíst"]);
});
