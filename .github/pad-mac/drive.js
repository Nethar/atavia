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
  const end = Date.now() + SECS * 1000;
  let frames = 0, round = 0;
  while (Date.now() < end) {
    round++;
    for (let i = 0; i < 60; i++) { wheel(0, -5, true); await frame(); frames++; }
    for (let i = 0; i < 60; i++) { wheel(25 * (round % 2 ? 1 : -1), 0, false); await frame(); frames++; }
    for (let i = 0; i < 60; i++) { wheel(0, 5, true); await frame(); frames++; }
    for (let i = 0; i < 20; i++) { wheel(25 * (round % 2 ? -1 : 1), 0, false); await frame(); frames++; }
    say(`kolo ${round} snimku ${frames} ${g.getAttribute("transform")}`);
  }
  say("hotovo");
})();
