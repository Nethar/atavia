// Fotka s kreslenými obličeji (syntetická data), které najde i skutečný detektor.
import { writeFileSync } from "node:fs";
import { driver } from "./helpers.mjs";

/** Nakreslí v okně programu PNG a uloží ho; obličej = { cx, cy, r } a pozadí svislého pruhu { from, width, bg }. */
export async function drawFaces(file, width, height, faces) {
  const data = await driver.executeScript(
    `
    const [width, height, faces] = arguments;
    const c = document.createElement("canvas");
    c.width = width; c.height = height;
    const g = c.getContext("2d");
    const oval = (x, y, rx, ry, color, from = 0, to = 7) => {
      g.fillStyle = color; g.beginPath(); g.ellipse(x, y, rx, ry, 0, from, Math.min(to, Math.PI * 2)); g.fill();
    };
    for (const { cx, cy, r, from, width: w, bg } of faces) {
      g.fillStyle = bg; g.fillRect(from, 0, w, height);
      oval(cx, cy, 0.8 * r, r, "#e0b496");
      oval(cx, cy - 0.675 * r, 0.85 * r, 0.475 * r, "#3c2819", Math.PI, Math.PI * 2);
      for (const s of [-1, 1]) {
        const ex = cx + s * 0.367 * r;
        oval(ex, cy - 0.283 * r, 0.167 * r, 0.083 * r, "#fff");
        oval(ex, cy - 0.283 * r, 0.083 * r, 0.067 * r, "#281e14");
        g.fillStyle = "#3c281e"; g.fillRect(ex - 0.2 * r, cy - 0.558 * r, 0.4 * r, 0.05 * r);
      }
      g.fillStyle = "#c8967d"; g.beginPath(); g.moveTo(cx, cy - 0.167 * r);
      g.lineTo(cx + 0.117 * r, cy + 0.2 * r); g.lineTo(cx - 0.117 * r, cy + 0.2 * r); g.fill();
      oval(cx, cy + 0.442 * r, 0.333 * r, 0.192 * r, "#963c3c", 0, Math.PI);
    }
    return c.toDataURL("image/png").split(",")[1];`,
    width,
    height,
    faces,
  );
  writeFileSync(file, Buffer.from(data, "base64"));
}
