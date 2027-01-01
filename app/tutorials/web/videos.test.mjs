// Ukázky videí na úvodní stránku webu (site/video): okno Video a obrázky je uloží samo, rodina je smyšlená
// (video-family.mjs). Spouští je web/videos.sh.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, statSync } from "node:fs";
import path from "node:path";
import { By, cardMore, click, containing, driver, el, inModal, modal, settled, useApp } from "../../e2e/helpers.mjs";
import { scene, tidy, wait } from "../camera.mjs";
import { listed, openFamily } from "../family.mjs";
import { inLanguage } from "../lang.mjs";
import { GEDCOM } from "./video-family.mjs";

const OUT = process.env.WEB_VIDEO_OUT ?? "/tmp/atavia-web-video";

const only = (process.env.WEB_VIDEO_ONLY ?? "").split(" ").filter(Boolean);

/** Uloží video osoby; systémové okno pro uložení se ovládat nedá, cestu za něj vrátí scénář. */
async function shoot(name, concept, given, surname) {
  if (only.length && !only.includes(name)) return;
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", await el(listed(given, surname)));
  await click(listed(given, surname));
  await el(containing(given, "h1"));
  await cardMore("Video a obrázky…");
  await modal();
  const set = async (css, value) =>
    driver.executeScript(
      `const e = arguments[0]; if (e.type === "radio") e.click();
       else { e.value = arguments[1]; e.dispatchEvent(new Event("change", { bubbles: true })); }`, await inModal(By.css(css)), value);
  await set("input[name=video-output][value=video]");
  await set(`input[name=video-concept][value=${concept}]`);
  await settled();
  // mapa se stahuje, scéna je hotová, až jde uložit
  await wait(3000);
  const file = path.join(OUT, `${name}.mp4`);
  await driver.executeScript(
    `const real = (window.__realFetch ??= window.fetch), file = arguments[0];
     window.fetch = (url, ...rest) => (decodeURIComponent(String(url)).endsWith("plugin:dialog|save")
       ? Promise.resolve(new Response(JSON.stringify(file), { headers: { "Content-Type": "application/json", "Tauri-Response": "ok" } }))
       : real(url, ...rest));`, file);
  const save = await inModal(By.css("footer button.primary, footer button:last-child"));
  await driver.wait(() => save.isEnabled(), 30000);
  await save.click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal] progress"))).length > 0, 10000, "video se nezačalo ukládat");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal] progress"))).length === 0, 900000, "video se neuložilo");
  assert.equal((await driver.findElements(By.css("[aria-modal] .error"))).length, 0);
  assert.ok(existsSync(file) && statSync(file).size > 100000, file);
  await click(By.css("[aria-modal] button.close"));
}

useApp({ inlineCard: true });
inLanguage();

scene("příprava rodokmenu", async () => {
  mkdirSync(OUT, { recursive: true });
  await openFamily(GEDCOM, "Svobodovi");
  await el(listed("Anna", "Svobodová"));
  await tidy();
});
scene("video-tree", (name) => shoot(name, "tree", "Anna", "Svobodová"));
scene("video-life", (name) => shoot(name, "life", "Martin", "Svoboda"));
scene("video-journey", (name) => shoot(name, "journey", "Anna", "Svobodová"));
scene("video-facts", (name) => shoot(name, "facts", "Anna", "Svobodová"));
