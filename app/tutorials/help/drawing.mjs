// Smyšlené staré fotky pro snímky nápovědy, kreslené v okně programu: portréty, svatba, dům, list z matriky, rodina.
import { writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { driver } from "../../e2e/helpers.mjs";

const SEPIA = { back: ["#d9c39a", "#b89a6a"], oval: "#efe3c6", skin: "#dfb98c", shade: "#c79d70", dark: "#54402b", mid: "#8a7350", light: "#f4ead4", line: "#3d2d1d" };
const GRAY = { back: ["#d5d4d1", "#a5a4a1"], oval: "#ecebe8", skin: "#d8cfc4", shade: "#b9afa3", dark: "#45433f", mid: "#84817b", light: "#f3f2ef", line: "#2c2a27" };
const COLOR = { ...SEPIA, back: ["#a9c3cf", "#6f97a8"], oval: "#c6dae2", skin: "#edc3a0", shade: "#d29f7b", dark: "#35506e", mid: "#7a94a8", light: "#f6f6f2", line: "#4a3424" };
const TONES = { sepia: SEPIA, gray: GRAY, color: COLOR };

/** Hlava a ramena se středem obličeje [x, y] a poloměrem r; `hair` je číslo účesu. */
function figure(t, x, y, r, { woman = false, hair = 0, old = false, dress = woman ? t.mid : t.dark, body = 3 } = {}) {
  const h = old ? (t === GRAY ? "#c9c7c2" : "#cfc6b4") : [t.line, "#6b4a2c", "#8d6a3f"][hair % 3];
  const p = (d, fill) => `<path d="${d}" fill="${fill}"/>`;
  const at = (dx, dy) => `${(x + dx * r).toFixed(1)} ${(y + dy * r).toFixed(1)}`;
  const back = woman ? `<ellipse cx="${x}" cy="${y - 0.02 * r}" rx="${1.02 * r}" ry="${1.2 * r}" fill="${h}"/>` : "";
  return `${back}
    ${p(`M${at(-2, body + 0.4)} C${at(-2, 1.9)} ${at(-1.3, 1.6)} ${at(-0.4, 1.35)} L${at(0.4, 1.35)} C${at(1.3, 1.6)} ${at(2, 1.9)} ${at(2, body + 0.4)} Z`, dress)}
    ${p(`M${at(-0.38, 0.7)} L${at(0.38, 0.7)} L${at(0.42, 1.45)} L${at(0, 1.85)} L${at(-0.42, 1.45)} Z`, t.shade)}
    ${woman ? `<circle cx="${x}" cy="${y + 1.72 * r}" r="${0.13 * r}" fill="${t.light}"/>` : p(`M${at(-0.44, 1.35)} L${at(0, 2)} L${at(0.44, 1.35)} L${at(0.3, 2.2)} L${at(0, 2.05)} L${at(-0.3, 2.2)} Z`, t.light)}
    <ellipse cx="${x}" cy="${y}" rx="${0.8 * r}" ry="${r}" fill="${t.skin}"/>
    ${woman ? p(`M${at(-0.84, 0.1)} C${at(-0.9, -1.3)} ${at(0.9, -1.3)} ${at(0.84, 0.1)} C${at(0.6, -0.7)} ${at(0.2, -0.72)} ${at(0, -0.72)} C${at(-0.2, -0.72)} ${at(-0.6, -0.7)} ${at(-0.84, 0.1)} Z`, h)
      : p(`M${at(-0.84, -0.1)} C${at(-1, -1.35)} ${at(0.9, -1.45)} ${at(0.84, -0.1)} C${at(0.7, -0.55)} ${at(0.3, -0.66)} ${at(-0.5, -0.62)} C${at(-0.7, -0.5)} ${at(-0.8, -0.3)} ${at(-0.84, -0.1)} Z`, h)}
    ${[-0.34, 0.34].map((d) => `<ellipse cx="${x + d * r}" cy="${y - 0.05 * r}" rx="${0.09 * r}" ry="${0.07 * r}" fill="${t.line}"/>${p(`M${at(d - 0.17, -0.24)} Q${at(d, -0.34)} ${at(d + 0.17, -0.24)} L${at(d + 0.16, -0.2)} Q${at(d, -0.29)} ${at(d - 0.16, -0.2)} Z`, t.line)}`).join("")}
    ${p(`M${at(0, -0.02)} L${at(0.1, 0.27)} L${at(-0.1, 0.27)} Z`, t.shade)}
    ${!woman && hair % 2 ? p(`M${at(-0.34, 0.47)} Q${at(0, 0.24)} ${at(0.34, 0.47)} Q${at(0, 0.42)} ${at(-0.34, 0.47)} Z`, h) : ""}
    ${p(`M${at(-0.2, 0.55)} Q${at(0, 0.66)} ${at(0.2, 0.55)} Q${at(0, 0.61)} ${at(-0.2, 0.55)} Z`, woman ? "#a5604e" : "#96664c")}`;
}
const page = (t, w, h, inner) => `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">
  <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${t.back[0]}"/><stop offset="1" stop-color="${t.back[1]}"/></linearGradient></defs>
  <rect width="${w}" height="${h}" fill="url(#g)"/>${inner}</svg>`;

export const portrait = (o = {}) => {
  const t = TONES[o.tone ?? "sepia"];
  return [480, 600, page(t, 480, 600, `<ellipse cx="240" cy="290" rx="210" ry="270" fill="${t.oval}" opacity=".55"/>${figure(t, 240, 245, 125, o)}`)];
};
export const wedding = (tone = "sepia") => {
  const t = TONES[tone];
  return [900, 640, page(t, 900, 640, `<rect y="540" width="900" height="100" fill="${t.mid}" opacity=".5"/>${figure(t, 350, 215, 85, { hair: 1, body: 5 })}
    <path d="M490 640 C490 320 470 120 585 105 C700 120 690 320 690 640 Z" fill="${t.light}"/>${figure(t, 585, 240, 80, { woman: true, hair: 1, dress: "#fbf6ea", body: 5 })}`)];
};
export const house = (tone = "sepia") => {
  const t = TONES[tone];
  const tree = (x, y, r) => `<rect x="${x - 10}" y="${y}" width="20" height="${470 - y + 30}" fill="${t.line}"/><circle cx="${x}" cy="${y}" r="${r}" fill="${t.mid}"/>`;
  return [960, 640, page(t, 960, 640, `<rect y="470" width="960" height="170" fill="${t.mid}" opacity=".75"/>${tree(120, 330, 90)}${tree(800, 290, 80)}${tree(870, 360, 80)}
    <rect x="280" y="270" width="380" height="220" fill="${t.light}"/><path d="M235 275 L470 120 L705 275 Z" fill="${t.dark}"/><rect x="440" y="200" width="60" height="42" fill="${t.line}"/>
    ${[310, 385, 530, 605].map((x) => `<rect x="${x}" y="320" width="36" height="62" fill="${t.dark}"/>`).join("")}<rect x="448" y="385" width="46" height="105" fill="${t.line}"/>`)];
};
/** Rodina v řadě: [žena, účes, výška obličeje 0–1, poloměr]. */
export const group = (people, tone = "sepia", w = 1200) => {
  const t = TONES[tone], step = w / (people.length + 0.6);
  return [w, 760, page(t, w, 760, `<rect y="620" width="${w}" height="140" fill="${t.mid}" opacity=".6"/>` +
    people.map(([woman, hair, y = 0.3, r = 62], i) => figure(t, (i + 0.8) * step, y * 760, r, { woman: !!woman, hair, body: 9, dress: woman ? [t.light, t.mid][i % 2] : [t.dark, t.line][i % 2] })).join(""))];
};

/** Uloží obrázek jako JPG do dočasné složky, odkud si ho vezme import rodokmenu. */
export async function draw(name, [w, h, svg]) {
  const data = await driver.executeAsyncScript(
    `const [w, h, svg, done] = arguments, i = new Image();
     i.onload = () => { const c = Object.assign(document.createElement("canvas"), { width: w, height: h }); c.getContext("2d").drawImage(i, 0, 0, w, h); done(c.toDataURL("image/jpeg", 0.88).split(",")[1]); };
     i.onerror = () => done("");
     i.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);`, w, h, svg);
  if (!data) throw new Error(`obrázek ${name} se nenakreslil`);
  const file = path.join(os.tmpdir(), name);
  writeFileSync(file, Buffer.from(data, "base64"));
  return file;
}
