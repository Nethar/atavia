(async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const log = [];
  const say = (m) => { log.push(`${new Date().toISOString().slice(11, 19)} ${m}`); window.__TAURI_INTERNALS__.invoke("save_text", { path: "/tmp/out/NAME.js.txt", text: log.join("\n") + "\n" }); };
  window.onerror = (m) => say("chyba " + m);
  const button = (t) => [...document.querySelectorAll("button")].find((b) => b.textContent.trim().startsWith(t));
  if ("CSS") { const s = document.createElement("style"); s.textContent = "CSS"; document.head.append(s); }
  button("Strom")?.click(); await wait(2500);
  document.querySelector("[data-all=up]")?.click(); await wait(3000);
  const svg = document.querySelector(".canvas > svg");
  const g = svg.querySelector("g");
  const r = svg.getBoundingClientRect();
  say(`dpr ${devicePixelRatio} plocha ${r.width}x${r.height} boxu ${svg.querySelectorAll(".node").length} fotek ${svg.querySelectorAll("image").length} ${g.getAttribute("transform")}`);
  await wait(4000);
  const wheel = (dx, dy, zoom) => svg.dispatchEvent(new WheelEvent("wheel", { deltaX: dx, deltaY: dy, metaKey: zoom, ctrlKey: zoom, clientX: r.left + r.width / 2, clientY: r.top + r.height / 2, bubbles: true, cancelable: true }));
  const frame = () => new Promise(requestAnimationFrame);
  // náhodná procházka: k náhodnému boxu, přiblížit, posouvat po sousedech, oddálit
  let seed = 7; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const nodes = () => [...svg.querySelectorAll(".node")];
  const center = async (n) => { // posun boxu do středu dvěma událostmi na snímek
    const b = n.getBoundingClientRect(); const dx = b.x + b.width / 2 - r.x - r.width / 2, dy = b.y + b.height / 2 - r.y - r.height / 2;
    const k = Math.min(60, Math.max(8, Math.ceil(Math.hypot(dx, dy) / 60)));
    for (let i = 0; i < k; i++) { wheel(dx / k / 2, dy / k / 2, false); wheel(dx / k / 2, dy / k / 2, false); await frame(); frames++; }
  };
  const near = () => { const all = nodes().map((n) => ({ n, b: n.getBoundingClientRect() })).filter(({ b }) => Math.hypot(b.x - r.x - r.width / 2, b.y - r.y - r.height / 2) < 2500); return all[Math.floor(rnd() * all.length)]?.n; };
  const zoom = async (d, n) => { for (let i = 0; i < n; i++) { for (let j = 0; j < 2; j++) wheel(0, d * rnd() * 1.1, true); await frame(); frames++; } };
  const end = Date.now() + SECS * 1000;
  let frames = 0, round = 0;
  while (Date.now() < end) {
    round++;
    const all = nodes();
    await center(all[Math.floor(rnd() * all.length)]);
    await zoom(-6, 45);
    for (let i = 0; i < 6; i++) { const n = near(); if (n) await center(n); }
    await zoom(6, 30); await zoom(-6, 20); await zoom(6, 35);
    const k = +g.getAttribute("transform").match(/scale\(([\d.]+)/)[1]; if (k < 0.15) await zoom(-6, 25);
    say(`kolo ${round} snimku ${frames} ${g.getAttribute("transform")}`);
  }
  // nakonec jeden box co nejvíc zblízka kvůli ostrosti písma
  for (let i = 0; i < 3; i++) { await center(nodes()[0]); await zoom(-6, 60); }
  await center(nodes()[0]);
  say("zblízka " + g.getAttribute("transform") + " " + getComputedStyle(svg.querySelector("text")).textRendering);
  say("hotovo");
})();
