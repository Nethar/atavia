// Seznam změn: změny každé verze se rozdělí na skupiny a zobrazí se jen nejnovějších
// 5 verzí, starší jdou rozbalit tlačítkem. Bez JavaScriptu zůstane prostý seznam.
(function () {
  var LIMIT = 5;
  var SKUPINY = [
    ["nova", "Nová funkce"],
    ["vylepseni", "Vylepšení funkce"],
    ["oprava", "Opravy chyb"],
  ];
  var sections = Array.prototype.slice.call(document.querySelectorAll("section.changes[id^='v']"));
  sections.forEach(function (sec) {
    var ul = sec.querySelector("ul.tips");
    if (!ul) return;
    var items = Array.prototype.slice.call(ul.querySelectorAll("li"));
    var frag = document.createDocumentFragment();
    SKUPINY.forEach(function (g) {
      var mine = items.filter(function (li) {
        return (li.className || "vylepseni") === g[0] || (g[0] === "vylepseni" && !/\b(nova|oprava)\b/.test(li.className));
      });
      if (!mine.length) return;
      var h3 = document.createElement("h3");
      h3.textContent = g[1];
      var list = document.createElement("ul");
      list.className = "tips";
      mine.forEach(function (li) { list.appendChild(li); });
      frag.appendChild(h3);
      frag.appendChild(list);
    });
    sec.replaceChild(frag, ul);
  });

  var older = sections.slice(LIMIT);
  if (!older.length) return;
  function show(sec) { sec.hidden = false; }
  var hash = location.hash && document.getElementById(location.hash.slice(1));
  older.forEach(function (s) { s.hidden = true; });
  var btn = document.createElement("button");
  btn.type = "button";
  btn.className = "button changes-more";
  btn.textContent = "Zobrazit starší verze (" + older.length + ")";
  btn.addEventListener("click", function () { older.forEach(show); btn.remove(); });
  older[0].parentNode.insertBefore(btn, older[0]);
  if (hash && older.indexOf(hash) >= 0) btn.click();
})();
