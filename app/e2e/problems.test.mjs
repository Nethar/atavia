// Skryté problémy se ukážou: nepovedená záloha a chyba v okně, kterou nic nezachytilo.
import { test } from "node:test";
import { assert, byText, containing, driver, el, useApp } from "./helpers.mjs";

useApp();

test("nepovedená záloha se oznámí jen jednou", async () => {
  await el(byText("Nový rodokmen", "button"));
  const emit = () =>
    driver.executeAsyncScript(
      "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'backup-failed', payload: 'na disku není místo' }).then(() => done(), () => done());",
    );
  await emit();
  await el(containing("Zálohu rodokmenu se nepodařilo pořídit (na disku není místo)"));
  await (await el(byText("zavřít", "button"))).click();
  // stejná chyba podruhé už pruh neukáže
  await emit();
  await new Promise((r) => setTimeout(r, 1000));
  assert.equal((await driver.findElements(containing("Zálohu rodokmenu se nepodařilo"))).length, 0);
});

test("nezachycená chyba v okně se ukáže v pruhu", async () => {
  // událost vyvolaná přímo: odmítnutí ze skriptu testu WebView2 na Windows okně nepředá
  await driver.executeScript(
    "const p = Promise.reject(new Error('zkušební chyba')); p.catch(() => {}); window.dispatchEvent(new PromiseRejectionEvent('unhandledrejection', { promise: p, reason: new Error('zkušební chyba') }));",
  );
  await el(containing("Něco se nepovedlo: zkušební chyba"));
});
