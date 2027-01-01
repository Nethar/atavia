// Kamera pro ukázky v nápovědě: ovládá skutečný program (WebDriver) a k tomu si zapisuje,
// co je na obrazovce, kde je ukazatel a co stojí v titulku. Z toho film.py složí video.
//
//   const cam = await film("navod-kniha");
//   await cam.say("Klikněte na + Pramen.");
//   await cam.click(byText("+ Pramen", "button"));
//   await cam.end();
//
// Prvky se hledají stejně jako v testech ovládání (e2e/helpers.mjs). Když v programu některý
// zmizí nebo se přejmenuje, natáčení skončí chybou a je jasné, který krok upravit.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { driver, el, settled } from "../e2e/helpers.mjs";
import { caption as translated, data } from "./lang.mjs";

const OUT = process.env.TUTORIAL_OUT ?? "/tmp/atavia-navody";
export const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const rectOf = (e) =>
  driver.executeScript("const r = arguments[0].getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }", e);
const find = (target) => (target.using || target.css ? el(target) : target);

/** Začne ukázku; snímky a zápis pohybu ukládá do vlastní složky. */
export async function film(name) {
  const dir = path.join(OUT, name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const size = await driver.executeScript("return { w: innerWidth, h: innerHeight }");
  const steps = [];
  let shot = null;
  let count = 0;
  let caption = "";
  let cursor = { x: size.w * 0.55, y: size.h * 0.55 };
  let view = { x: 0, y: 0, ...size };

  const add = (ms, more = {}) => steps.push({ shot, ms, caption, cursor, view, ...more });
  async function snap() {
    const file = `${String(count++).padStart(3, "0")}.png`;
    writeFileSync(path.join(dir, file), await driver.takeScreenshot(), "base64");
    shot = file;
  }
  /** Najde prvek, je-li mimo okno, posune ho do něj, a vrátí jeho střed. */
  async function place(target) {
    const e = await find(target);
    const hidden = await driver.executeScript(
      `const e = arguments[0], r = e.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
       const top = document.elementFromPoint(x, y);
       if (top && [e, e.parentElement, e.closest("label")].some((n) => n?.contains(top))) return false;
       e.scrollIntoView({ block: "center" }); return true;`,
      e,
    );
    if (hidden) {
      await wait(300);
      await snap();
      add(500);
    }
    const r = await rectOf(e);
    return { e, x: r.x + r.w / 2, y: r.y + r.h / 2, r };
  }
  function moveTo(x, y) {
    const far = Math.hypot(x - cursor.x, y - cursor.y);
    cursor = { x, y };
    add(Math.min(900, 350 + far * 0.7));
  }

  await snap();
  const cam = {
    /** Titulek nad obrazem; platí do dalšího. Čas na přečtení se počítá z délky textu. */
    say(czech) {
      const text = translated(czech);
      caption = text;
      add(900 + text.length * 38);
    },
    /** Nechá obraz stát. */
    hold: (ms = 1200) => add(ms),
    /** Přiblíží část okna (prvky), bez parametru ukáže zase celé okno. */
    async look(...targets) {
      if (!targets.length) view = { x: 0, y: 0, ...size };
      else {
        const all = [];
        for (const t of targets) all.push(await rectOf(await find(t)));
        const pad = 24;
        const x1 = Math.min(...all.map((r) => r.x)) - pad;
        const y1 = Math.min(...all.map((r) => r.y)) - pad;
        const x2 = Math.max(...all.map((r) => r.x + r.w)) + pad;
        const y2 = Math.max(...all.map((r) => r.y + r.h)) + pad;
        // poměr stran okna zůstává a přiblížení je nejvýš dvojnásobné, aby byl text ostrý
        const w = Math.min(size.w, Math.max(x2 - x1, ((y2 - y1) * size.w) / size.h, size.w / 2));
        const h = (w * size.h) / size.w;
        view = {
          x: Math.min(size.w - w, Math.max(0, (x1 + x2 - w) / 2)),
          y: Math.min(size.h - h, Math.max(0, (y1 + y2 - h) / 2)),
          w,
          h,
        };
      }
      add(800);
    },
    /** Najede na prvek a klikne. `at` je místo v prvku jako podíl šířky a výšky. */
    async click(target, { at, after = 700 } = {}) {
      const p = await place(target);
      if (at) [p.x, p.y] = [p.r.x + p.r.w * at[0], p.r.y + p.r.h * at[1]];
      moveTo(p.x, p.y);
      add(450, { click: true });
      await driver.actions().move({ x: Math.round(p.x), y: Math.round(p.y) }).click().perform();
      await settled();
      await snap();
      add(after);
    },
    /** Jen ukáže na prvek, neklikne (třeba na tlačítko, které otevře okno systému: to se natočit nedá). */
    async point(target, ms = 1200) {
      const p = await place(target);
      moveTo(p.x, p.y);
      add(ms);
    },
    /** Píše po písmenech do políčka, ve kterém je kurzor. */
    async type(text) {
      for (const c of data(text)) {
        await driver.actions().sendKeys(c).perform();
        await snap();
        add(90);
      }
      await settled();
      await snap();
      add(600);
    },
    /** Zmáčkne klávesu. */
    async key(k) {
      await driver.actions().sendKeys(k).perform();
      await settled();
      await snap();
      add(500);
    },
    /** Vloží text do políčka s kurzorem, jako by přišel ze schránky (tu WebDriver neovládá). */
    async paste(text) {
      await driver.executeScript(
        `const dt = new DataTransfer(); dt.setData("text/plain", arguments[0]);
         const at = document.activeElement;
         if (at.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true })))
           document.execCommand("insertText", false, arguments[0]);`,
        data(text),
      );
      await settled();
      await snap();
      add(900);
    },
    /** Táhne myší v prvku z místa na místo (podíly šířky a výšky). */
    async drag(target, from, to) {
      const { r } = await place(target);
      const at = ([x, y]) => ({ x: Math.round(r.x + r.w * x), y: Math.round(r.y + r.h * y) });
      const [a, b] = [at(from), at(to)];
      moveTo(a.x, a.y);
      await driver.actions().move(a).press().perform();
      const parts = 14;
      for (let i = 1; i <= parts; i++) {
        const p = { x: Math.round(a.x + ((b.x - a.x) * i) / parts), y: Math.round(a.y + ((b.y - a.y) * i) / parts) };
        await driver.actions().move({ ...p, duration: 30 }).perform();
        await snap();
        cursor = p;
        add(80);
      }
      await driver.actions().release().perform();
      await settled();
      await snap();
      add(700);
    },
    /** Nová podoba okna po kroku, který udělal scénář sám (třeba výběr souboru). */
    async refresh(ms = 700) {
      await settled();
      await snap();
      add(ms);
    },
    /** Tahle chvíle bude na úvodním obrázku ukázky. */
    poster: () => add(0, { poster: true }),
    async end() {
      add(1800);
      writeFileSync(path.join(dir, "steps.json"), JSON.stringify({ name, size, steps }));
    },
  };
  return cam;
}

/** Jedna ukázka. Navazují na sebe, po první chybě se proto další už nenatáčejí. */
let failed = false;
export const scene = (name, play) =>
  test(name, async (t) => {
    if (failed) return t.skip("předchozí ukázka se nenatočila");
    failed = true;
    await play(name);
    failed = false;
  });

/** Schová, co do ukázky nepatří (nabídka aktualizace, hlášky). */
export const tidy = () =>
  driver.executeScript(
    "const s = document.createElement('style'); s.textContent = 'header button.update, .toast { display: none !important }'; document.head.append(s)",
  );
