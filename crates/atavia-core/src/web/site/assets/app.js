// Skripty webu z programu Atavia 2: hledání, filtrování seznamů, řazení tabulky
// a interaktivní strom. Fungují i při otevření stránek přímo ze složky (bez serveru).
(function () {
  "use strict";
  // web v jednom souboru (single.rs): stránky jsou oddíly a zobrazí se ten, na který vede adresa
  var single = document.body.classList.contains("single");
  document.documentElement.classList.add("js");
  // zaheslovaný web (lock.js) má jiné adresy stránek a obrázky teprve rozšifruje
  var LOCK = window.ATAVIA_LOCK;
  // stránky osob, svazků a médií jsou ve složkách (folders.rs), do kořene webu vede tato cesta
  var ROOT = document.documentElement.getAttribute("data-root") || "";
  var D = window.ATAVIA || { people: [], families: [], main: null };
  var T = D.texts || {};
  var byId = {};
  D.people.forEach(function (p) {
    byId[p[0]] = { id: p[0], name: p[1] || T.noName, years: p[2], sex: p[3], img: p[4], keys: p[5], focus: p[6], places: p[7] || [] };
  });

  function norm(s) {
    return (s || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  }
  function el(tag, attrs, text) {
    var e = document.createElement(tag);
    for (var k in attrs || {}) e.setAttribute(k, attrs[k]);
    if (text != null) e.textContent = text;
    return e;
  }
  function personUrl(id) {
    if (single) return "#osoba-" + id;
    return LOCK ? LOCK.url("osoba-" + id + ".html") : ROOT + "osoba/" + id + ".html";
  }
  /** Prvek stránky podle id; v jednom souboru je před ním název stránky. */
  function byPage(page, id) { return document.getElementById(single ? page + "--" + id : id); }
  /** Adresa obrázku v jednom souboru; obrázek na víc místech je jen jednou, ve stylech jako pozadí. */
  function source(img) {
    if (!img.hasAttribute("data-image")) return img.src;
    return getComputedStyle(img).backgroundImage.replace(/^url\(["']?|["']?\)$/g, "");
  }
  /** Obrázek osoby. V jednom souboru se vezme z její stránky. */
  function picture(p, set) {
    if (LOCK) return LOCK.image(p.img, set);
    var own = single && document.querySelector("#osoba-" + p.id + " .person-head img");
    if (own) set(source(own));
    else if (!single) set(ROOT + p.img);
  }

  /** Osoby odpovídající dotazu: slova v jménu, jiných jménech nebo letech, za nimi i podle místa. */
  function search(q, limit) {
    var words = norm(q).split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    var out = [], byPlace = [];
    for (var i = 0; i < D.people.length && out.length < limit; i++) {
      var p = byId[D.people[i][0]];
      if (p.hay == null) {
        p.hay = norm(p.name + " " + p.keys + " " + p.years);
        p.where = p.places.map(norm);
      }
      var rest = words.filter(function (w) { return p.hay.indexOf(w) < 0; });
      if (!rest.length) { out.push({ person: p }); continue; }
      if (byPlace.length >= limit) continue;
      // co není v jménu, musí být v místech; ukáže se první, které odpovídá
      if (!rest.every(function (w) { return p.where.some(function (t) { return t.indexOf(w) >= 0; }); })) continue;
      var best = 0, most = -1;
      p.where.forEach(function (t, n) {
        var hits = rest.filter(function (w) { return t.indexOf(w) >= 0; }).length;
        if (hits > most) { most = hits; best = n; }
      });
      byPlace.push({ person: p, place: p.places[best] });
    }
    return out.concat(byPlace).slice(0, limit);
  }
  /** Portrét osoby, nebo silueta; web bez portrétů nic (stejně jako `Ctx::portrait` na stránkách). */
  function portrait(p) {
    if (D.portraits === false) return document.createTextNode("");
    if (!p.img) return el("span", { "class": "portrait small none " + p.sex, "aria-hidden": "true" });
    var im = el("img", { "class": "portrait small", alt: "" });
    if (p.focus) {
      // viditelný čtverec fotky s obličejem uprostřed
      var part = function (visible, center) {
        if (visible >= 1) return 50;
        return Math.min(Math.max(center - visible / 2, 0), 1 - visible) / (1 - visible) * 100;
      };
      im.style.objectPosition = part(1 / p.focus[2], p.focus[0]) + "% " + part(p.focus[2], p.focus[1]) + "%";
    }
    picture(p, function (url) { im.src = url; });
    return im;
  }
  function resultLink(found) {
    var p = found.person;
    var a = el("a", { href: personUrl(p.id), "class": "who " + p.sex });
    a.appendChild(portrait(p));
    var text = el("span", { "class": "who-text" });
    text.appendChild(el("b", {}, p.name));
    text.appendChild(el("small", {}, [p.years, found.place].filter(Boolean).join(" · ")));
    a.appendChild(text);
    return a;
  }

  // spodní lišta na mobilu: „Více“ rozbalí nabídku, „Hledat“ ukáže hledání v hlavičce
  var top = document.querySelector(".top"), menu = document.querySelector(".menu");
  var more = document.querySelector(".dock .to-more"), find = document.querySelector(".dock .to-find");
  function showMenu(open) {
    menu.classList.toggle("open", open);
    more.setAttribute("aria-expanded", open ? "true" : "false");
  }
  if (top && menu && more) {
    more.setAttribute("role", "button");
    showMenu(false);
    more.addEventListener("click", function (e) {
      e.preventDefault();
      showMenu(!menu.classList.contains("open"));
    });
    document.addEventListener("click", function (e) {
      if (!more.contains(e.target) && (!menu.contains(e.target) || e.target.closest("a"))) showMenu(false);
    });
    document.addEventListener("keydown", function (e) { if (e.key === "Escape") showMenu(false); });
  }
  if (top && find) {
    var field = (!single && document.querySelector(".search-page .big-search input")) || top.querySelector(".search input");
    if (field) find.addEventListener("click", function (e) {
      e.preventDefault();
      top.classList.toggle("finding", top.contains(field));
      field.focus();
      field.select();
    });
    document.addEventListener("click", function (e) {
      if (!find.contains(e.target) && !e.target.closest(".top .search")) top.classList.remove("finding");
    });
  }

  // hledání v hlavičce s našeptáváním
  document.querySelectorAll("form.search").forEach(function (form) {
    var input = form.querySelector("input");
    var box = form.querySelector(".results");
    var active = -1;
    function render() {
      var found = search(input.value, 12);
      box.innerHTML = "";
      active = -1;
      if (!input.value.trim()) { box.hidden = true; return; }
      found.forEach(function (p) { box.appendChild(resultLink(p)); });
      if (!found.length) box.appendChild(el("div", { "class": "empty" }, T.nothing));
      box.hidden = false;
    }
    input.addEventListener("input", render);
    input.addEventListener("keydown", function (e) {
      var links = box.querySelectorAll("a");
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        if (!links.length) return;
        active = (active + (e.key === "ArrowDown" ? 1 : -1) + links.length) % links.length;
        links.forEach(function (l, i) { l.classList.toggle("active", i === active); });
      } else if (e.key === "Enter" && active >= 0 && links[active]) {
        e.preventDefault();
        location.href = links[active].getAttribute("href");
      } else if (e.key === "Escape") {
        box.hidden = true;
      }
    });
    document.addEventListener("click", function (e) { if (!form.contains(e.target)) box.hidden = true; });
    // v jednom souboru se po výběru nic nenačítá, našeptávání je třeba zavřít
    box.addEventListener("click", function (e) {
      if (!e.target.closest("a")) return;
      box.hidden = true;
      top.classList.remove("finding");
    });
  });

  // stránka hledání: výsledky se mění hned při psaní
  var list = byPage("hledani", "vysledky");
  if (list) {
    var question = list.parentNode.querySelector(".big-search input");
    var fill = function () {
      var found = search(question.value, 500);
      list.textContent = "";
      if (question.value.trim() && !found.length) list.appendChild(el("li", {}, T.nothing + "."));
      found.forEach(function (x) { var li = el("li"); li.appendChild(resultLink(x)); list.appendChild(li); });
    };
    question.value = new URLSearchParams(LOCK ? LOCK.query() : location.search).get("q") || "";
    question.addEventListener("input", fill);
    fill();
    if (!question.value && !single) question.focus();
    // v jednom souboru stránku hledání nikdo nenačte, dotaz se jí předá tady
    if (single) document.addEventListener("submit", function (e) {
      var q = e.target.querySelector('input[name="q"]');
      if (!q) return;
      e.preventDefault();
      question.value = q.value;
      fill();
      q.blur();
      document.querySelectorAll(".results").forEach(function (r) { r.hidden = true; });
      if (top) top.classList.remove("finding");
      location.hash = "hledani";
    });
  }

  // stránka Rody: přepínač Podle rodů / Podle generací (pamatuje se v adrese #generace)
  var views = document.querySelectorAll(".view-switch [data-view]");
  function showView(name) {
    views.forEach(function (b) {
      var on = b.getAttribute("data-view") === name;
      b.setAttribute("aria-selected", on ? "true" : "false");
      var v = document.getElementById(b.getAttribute("data-view"));
      if (v) v.hidden = !on;
    });
  }
  views.forEach(function (b) {
    // v jednom souboru přepíná sama adresa, odkaz funguje i bez skriptů
    if (single) return;
    b.addEventListener("click", function (e) {
      e.preventDefault();
      var name = b.getAttribute("data-view");
      showView(name);
      history.replaceState(null, "", name === "generace" ? "#generace" : location.pathname + location.search);
    });
  });
  function viewFromHash() {
    var target = document.getElementById(location.hash.slice(1));
    if (!target || !target.closest("#rody")) return;
    showView(target.closest("#rody--generace") ? "rody--generace" : "rody--rody");
  }
  if (views.length && single) {
    window.addEventListener("hashchange", viewFromHash);
    viewFromHash();
  } else if (views.length && /^#(generace|g-)/.test(location.hash)) showView("generace");
  // čísla generací: skok na generaci, klepnutím jen ona, dalším zase všechny
  document.querySelectorAll(".gen-nav [data-gen]").forEach(function (a) {
    a.addEventListener("click", function (e) {
      var id = a.getAttribute("data-gen");
      var only = !a.classList.contains("on");
      document.querySelectorAll(".gen-nav [data-gen]").forEach(function (x) { x.classList.toggle("on", only && x === a); });
      document.querySelectorAll("section.generation").forEach(function (sec) { sec.hidden = only && sec.id !== id; });
      if (!only) e.preventDefault();
    });
  });

  // filtrování seznamů a tabulky
  document.querySelectorAll("input.filter").forEach(function (input) {
    var items = document.querySelectorAll(input.getAttribute("data-filter"));
    input.addEventListener("input", function () {
      var words = norm(input.value).split(/\s+/).filter(Boolean);
      items.forEach(function (it) {
        var t = norm(it.textContent);
        it.hidden = !words.every(function (w) { return t.indexOf(w) >= 0; });
      });
      // prázdné skupiny (příjmení, písmena) skrýt
      document.querySelectorAll(".surname").forEach(function (s) {
        s.hidden = !s.querySelector("li:not([hidden])");
      });
      // stránka Místa: sloupce písmena bez výsledků
      document.querySelectorAll(".letter-group").forEach(function (g) {
        g.hidden = !g.querySelector("section:not([hidden])");
      });
      document.querySelectorAll(".letter").forEach(function (h) {
        var n = h.nextElementSibling, any = false;
        while (n && !n.classList.contains("letter")) { if (!n.hidden) any = true; n = n.nextElementSibling; }
        h.hidden = !any;
      });
    });
  });

  // řazení tabulky
  var collator = new Intl.Collator("cs", { numeric: true, sensitivity: "base" });
  document.querySelectorAll("table.sortable").forEach(function (table) {
    var heads = table.querySelectorAll("th");
    heads.forEach(function (th, col) {
      th.addEventListener("click", function () {
        var asc = th.getAttribute("aria-sort") !== "ascending";
        heads.forEach(function (h) { h.removeAttribute("aria-sort"); });
        th.setAttribute("aria-sort", asc ? "ascending" : "descending");
        var num = th.getAttribute("data-type") === "num";
        var body = table.tBodies[0];
        var rows = Array.prototype.slice.call(body.rows);
        function key(r) { var c = r.cells[col]; return c.getAttribute("data-sort") || c.textContent.trim(); }
        rows.sort(function (a, b) {
          var x = key(a), y = key(b);
          if (!x && y) return 1;
          if (x && !y) return -1;
          var r = num || /^\d+$/.test(x + y) ? (Number(x) - Number(y)) : collator.compare(x, y);
          return asc ? r : -r;
        });
        rows.forEach(function (r) { body.appendChild(r); });
      });
    });
    keepHead(table, heads);
  });

  /** Záhlaví tabulky zůstane při posouvání stránky nahoře pod lištou webu (viz .table-head ve stylech). */
  function keepHead(table, heads) {
    var wrap = table.parentNode, bar = document.querySelector(".top");
    if (!window.ResizeObserver || !bar) return;
    var copy = el("table", { "class": "sortable copy" });
    copy.appendChild(table.tHead.cloneNode(true));
    // čtečky obrazovky čtou původní záhlaví
    var head = el("div", { "class": "table-head", "aria-hidden": "true" });
    head.appendChild(copy);
    wrap.parentNode.insertBefore(head, wrap);
    wrap.parentNode.classList.add("headed");
    var cells = copy.querySelectorAll("th");
    function sideways() { head.scrollLeft = wrap.scrollLeft; }
    function fit() {
      document.documentElement.style.setProperty("--bar", Math.floor(bar.getBoundingClientRect().height) + "px");
      copy.style.width = table.getBoundingClientRect().width + "px";
      heads.forEach(function (th, i) { cells[i].style.width = th.getBoundingClientRect().width + "px"; });
      wrap.style.marginTop = -head.offsetHeight + "px";
      sideways();
    }
    cells.forEach(function (cell, i) {
      cell.addEventListener("click", function () {
        heads[i].click();
        heads.forEach(function (th, j) {
          if (th.hasAttribute("aria-sort")) cells[j].setAttribute("aria-sort", th.getAttribute("aria-sort"));
          else cells[j].removeAttribute("aria-sort");
        });
      });
    });
    wrap.addEventListener("scroll", sideways, { passive: true });
    // šířky sloupců se mění i filtrováním; v jednom souboru je stránka zprvu skrytá
    var watch = new ResizeObserver(fit);
    watch.observe(bar);
    watch.observe(wrap);
    heads.forEach(function (th) { watch.observe(th); });
    fit();
  }

  // rozbalení a sbalení větví rodů; před tiskem se rozbalí vše
  document.querySelectorAll("[data-details]").forEach(function (b) {
    b.addEventListener("click", function () {
      var open = b.getAttribute("data-details") === "open";
      b.closest(".page, main").querySelectorAll("details").forEach(function (d) { d.open = open; });
    });
  });
  window.addEventListener("beforeprint", function () {
    // větve zopakované z jiného rodu zůstanou, jak jsou, vytištěné už jsou tam
    document.querySelectorAll("details:not(.again)").forEach(function (d) { d.open = true; });
  });

  // stránka Rody: odkaz „viz výše“ rozbalí nadřazené větve, skočí na osobu a zvýrazní ji
  function showNode(hash) {
    var node = /^#(rody--)?rod-/.test(hash) && document.getElementById(hash.slice(1));
    if (!node) return;
    for (var d = node.parentElement; d; d = d.parentElement) if (d.tagName === "DETAILS") d.open = true;
    var line = node.querySelector("summary") || node;
    line.scrollIntoView({ block: "center" });
    // znovu spustit zvýraznění i při opakovaném skoku na stejné místo
    line.classList.remove("found");
    void line.offsetWidth;
    line.classList.add("found");
  }
  document.querySelectorAll("a.see-above").forEach(function (a) {
    a.addEventListener("click", function (e) {
      e.preventDefault();
      var hash = a.getAttribute("href");
      if (single) location.hash = hash;
      else if (location.hash !== hash) history.pushState(null, "", hash);
      showNode(hash);
    });
  });
  showNode(location.hash);

  // V jednom souboru je obrázek jen jednou, odkaz na celý obrázek a tlačítko Stáhnout si ho proto
  // vezmou ze stránky. Prohlížeče neotevřou adresu s vloženým obsahem, jen dočasnou (blob).
  document.querySelectorAll("a[data-file]").forEach(function (a) {
    var page = a.closest(".page");
    a.href = "#" + page.id;
    a.addEventListener("click", function (e) {
      e.preventDefault();
      var parts = source(a.querySelector("img") || page.querySelector(".media-view img")).split(";base64,");
      var text = atob(parts[1]), bytes = new Uint8Array(text.length);
      for (var i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
      var url = URL.createObjectURL(new Blob([bytes], { type: parts[0].slice(5) }));
      if (!a.hasAttribute("download")) { location.href = url; return; }
      var link = el("a", { href: url, download: a.getAttribute("data-file") });
      link.click();
    });
  });

  // ── prohlížeč fotek přes celou obrazovku ──
  // Údaje o fotkách má data.js. V jednom souboru se vezmou ze stránky fotky, která je v něm celá
  // i s obrázkem. Kde prohlížeč nefunguje, vede dlaždice na stránku fotky jako dřív.
  var photos = {};
  (!single && D.media || []).forEach(function (m) { photos[m[0]] = m; });
  function photoOf(a) {
    var m = /(?:^|[?#/])medium[-/](\d+)(?:\.html)?$/.exec(a.getAttribute("href"));
    if (!m) return null;
    var item = { page: a.getAttribute("href"), people: [] };
    var known = photos[m[1]], section = single && document.getElementById("medium-" + m[1]);
    if (known) {
      item.file = known[1];
      item.title = known[2];
      item.year = known[3];
      known[4].forEach(function (id) { if (byId[id]) item.people.push([personUrl(id), byId[id].name]); });
      item.comment = known[5];
    } else if (section) {
      var img = section.querySelector(".media-view img"), year = a.querySelector(".caption .years");
      if (!img) return null;
      if (img.hasAttribute("data-media")) item.file = img.getAttribute("data-media");
      else item.src = source(img);
      item.title = section.querySelector("h1").textContent;
      item.year = year ? year.textContent : "";
      section.querySelectorAll("dl a.person").forEach(function (p) { item.people.push([p.getAttribute("href"), p.textContent]); });
      var comment = section.querySelector(".comment");
      item.comment = comment ? comment.textContent : "";
    } else return null;
    return item;
  }
  var viewer = null;
  function buildViewer() {
    var box = el("dialog", { "class": "viewer" });
    var head = el("div", { "class": "viewer-head" });
    var count = el("span");
    var close = el("button", { type: "button", "class": "viewer-close", "aria-label": T.close }, "✕");
    var roll = el("div", { "class": "viewer-roll" }), caption = el("div", { "class": "viewer-caption" });
    var before = el("button", { type: "button", "class": "viewer-step back", "aria-label": T.previous }, "‹");
    var after = el("button", { type: "button", "class": "viewer-step", "aria-label": T.next }, "›");
    head.appendChild(count);
    head.appendChild(close);
    [head, roll, caption, before, after].forEach(function (x) { box.appendChild(x); });
    document.body.appendChild(box);
    var items = [], at = -1, pushed = false, leaving = false, place = 0;
    // návrat v historii posune v jednom souboru stránku na začátek, proto se posun vrátí zpátky
    function restore() { requestAnimationFrame(function () { if (!box.open) scrollTo(0, place); }); }

    /** Fotka se načte, až když se k ní blíží. */
    function load(i) {
      var slide = roll.children[i], item = items[i];
      if (!slide || slide.firstChild) return;
      var img = el("img", { alt: item.title });
      slide.appendChild(img);
      if (item.file && LOCK) LOCK.image(item.file, function (url) { img.src = url; });
      else img.src = item.file ? ROOT + item.file : item.src;
    }
    function show(i) {
      if (i === at || !items[i]) return;
      at = i;
      [i, i + 1, i - 1].forEach(load);
      var item = items[i];
      count.textContent = T.ofCount.replace("{n}", i + 1).replace("{total}", items.length);
      caption.textContent = "";
      caption.appendChild(el("strong", {}, item.title + (item.year ? ", " + item.year : "")));
      if (item.comment) caption.appendChild(el("p", {}, item.comment));
      var links = el("div", { "class": "viewer-links" });
      item.people.forEach(function (p) { links.appendChild(el("a", { href: p[0] }, p[1])); });
      links.appendChild(el("a", { "class": "more", href: item.page }, T.details));
      caption.appendChild(links);
      before.disabled = i === 0;
      after.disabled = i === items.length - 1;
    }
    function go(i, smooth) {
      if (!items[i]) return;
      roll.scrollTo({ left: i * roll.clientWidth, behavior: smooth ? "smooth" : "auto" });
      show(i);
    }
    var settle;
    roll.addEventListener("scroll", function () {
      clearTimeout(settle);
      settle = setTimeout(function () { show(Math.round(roll.scrollLeft / Math.max(1, roll.clientWidth))); }, 60);
    });
    window.addEventListener("resize", function () { if (box.open) go(at, false); });
    before.addEventListener("click", function () { go(at - 1, true); });
    after.addEventListener("click", function () { go(at + 1, true); });
    box.addEventListener("keydown", function (e) {
      if (e.key === "ArrowRight") go(at + 1, true);
      else if (e.key === "ArrowLeft") go(at - 1, true);
      else return;
      e.preventDefault();
    });
    close.addEventListener("click", function () { box.close(); });
    // tlačítko Zpět v telefonu zavře prohlížeč, ne stránku
    window.addEventListener("popstate", function () {
      if (box.open) {
        pushed = false;
        box.close();
      } else if (!leaving) return;
      leaving = false;
      restore();
    });
    box.addEventListener("close", function () {
      document.documentElement.classList.remove("viewing");
      roll.textContent = "";
      if (pushed) { pushed = false; leaving = true; history.back(); }
    });
    // odkaz nahradí v historii prohlížeč: Zpět z další stránky vede na tuhle
    caption.addEventListener("click", function (e) {
      var a = e.target.closest("a");
      if (!a || e.ctrlKey || e.metaKey || e.shiftKey) return;
      e.preventDefault();
      var replace = pushed;
      pushed = false;
      box.close();
      if (replace) location.replace(a.getAttribute("href")); else location.href = a.getAttribute("href");
    });
    return function (list, i) {
      items = list;
      place = window.scrollY;
      at = -1;
      roll.textContent = "";
      items.forEach(function () { roll.appendChild(el("div")); });
      document.documentElement.classList.add("viewing");
      box.showModal();
      try { history.pushState({ viewer: true }, ""); pushed = true; } catch (e) { pushed = false; }
      go(i, false);
      close.focus();
    };
  }
  document.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest("a.thumb.image");
    if (!a || e.ctrlKey || e.metaKey || e.shiftKey || !window.HTMLDialogElement) return;
    var links = Array.prototype.slice.call(a.closest(".gallery").querySelectorAll("a.thumb.image"));
    var list = links.map(photoOf);
    if (list.some(function (x) { return !x; })) return;
    e.preventDefault();
    viewer = viewer || buildViewer();
    viewer(list, links.indexOf(a));
  });

  // ── interaktivní strom ──
  var host = byPage("strom", "strom");
  if (!host) return;
  function treeUrl(id) { return "#" + (single ? "strom--" : "") + id; }
  var parentsOf = {}, unionsOf = {}, famById = {};
  D.families.forEach(function (f) {
    var fam = { id: f[0], partners: f[1], children: f[2] };
    famById[fam.id] = fam;
    fam.partners.forEach(function (p) { (unionsOf[p] = unionsOf[p] || []).push(fam); });
    fam.children.forEach(function (c) { if (!parentsOf[c]) parentsOf[c] = fam; });
  });

  // osoby se zapsaným neznámým otcem; vlastní rodiče dětí, které mají i adoptivní nebo jiné nevlastní
  var unknown = {}, own = D.own || {};
  (D.unknown || []).forEach(function (id) { unknown[id] = true; });

  var W = 176, H = 52, GX = 18, GY = 46, SVG = "http://www.w3.org/2000/svg";
  var heading = byPage("strom", "strom-nadpis"), page = heading.closest(".page, main");
  var upSel = byPage("strom", "strom-nahoru");
  var downSel = byPage("strom", "strom-dolu");
  var view = { x: 0, y: 0, k: 1 };
  var svg, layer, bounds;

  function svgEl(tag, attrs) {
    var e = document.createElementNS(SVG, tag);
    for (var k in attrs) e.setAttribute(k, attrs[k]);
    return e;
  }
  function fit(text, max) { return text.length > max ? text.slice(0, max - 1) + "…" : text; }

  // potomci: osoba, vedle ní partneři, pod každým svazkem děti
  function down(id, depth, seen) {
    seen[id] = true;
    var node = { id: id, unions: [], row: 1 };
    (unionsOf[id] || []).forEach(function (f) {
      var partner = f.partners.filter(function (p) { return p !== id; })[0];
      var u = { partner: partner, kids: [] };
      // místo partnerky bez zapsaného partnera: otec dětí je neznámý
      u.unknown = partner == null && byId[id].sex !== "m" && f.children.length > 0 &&
        f.children.every(function (c) { return unknown[c]; });
      u.beside = u.unknown || (partner != null && !!byId[partner]);
      if (u.beside) node.row++;
      if (depth > 0) f.children.forEach(function (c) {
        if (byId[c] && !seen[c]) u.kids.push(down(c, depth - 1, seen));
      });
      node.unions.push(u);
    });
    var rowW = node.row * W + (node.row - 1) * GX;
    var kidsW = 0;
    node.unions.forEach(function (u) {
      u.width = u.kids.reduce(function (s, k) { return s + k.width; }, 0) + Math.max(0, u.kids.length - 1) * GX;
      kidsW += u.width;
    });
    kidsW += Math.max(0, node.unions.filter(function (u) { return u.kids.length; }).length - 1) * GX * 2;
    node.width = Math.max(rowW, kidsW);
    return node;
  }
  // Výšky vodorovných čar k dětem: když čára jednoho svazku vede pod začátkem druhého, má každá
  // svou výšku, jinak by splynuly. Výš vede ta, která jde ven přes začátek druhé, aby se nekřížily.
  function childBars(groups, mid) {
    var last = 0;
    // svazky, jejichž čára musí být níž
    var lower = groups.map(function () { return []; });
    groups.forEach(function (a, i) {
      groups.forEach(function (b, j) {
        if (a.from > b.from || (a.from === b.from && i >= j)) return;
        if (Math.max.apply(null, a.kids) > b.from - 10) lower[j].push(i);
        else if (Math.min.apply(null, b.kids) < a.from + 10) lower[i].push(j);
      });
    });
    function count(i, path) {
      return lower[i].reduce(function (n, j) {
        return path.indexOf(j) >= 0 ? n : Math.max(n, 1 + count(j, path.concat(j)));
      }, 0);
    }
    var ranks = groups.map(function (_, i) { return count(i, [i]); });
    ranks.forEach(function (r) { last = Math.max(last, r); });
    var step = last ? Math.min(8, (GY - 16) / last) : 0;
    return ranks.map(function (r) { return mid + (last / 2 - r) * step; });
  }
  function placeDown(node, x, y, out) {
    var rowW = node.row * W + (node.row - 1) * GX;
    var left = x + (node.width - rowW) / 2;
    var me = { id: node.id, x: left, y: y };
    out.boxes.push(me);
    var px = left + W + GX;
    var kidsW = node.unions.reduce(function (s, u) { return s + u.width; }, 0) +
      Math.max(0, node.unions.filter(function (u) { return u.kids.length; }).length - 1) * GX * 2;
    var kx = x + (node.width - kidsW) / 2;
    var groups = [];
    node.unions.forEach(function (u) {
      var anchorX = me.x + W / 2;
      if (u.beside) {
        out.boxes.push(u.unknown ? { unknown: true, x: px, y: y } : { id: u.partner, x: px, y: y, partner: true });
        out.lines.push("M" + (me.x + W) + "," + (y + H / 2) + "H" + px);
        anchorX = px - GX / 2;
        px += W + GX;
      }
      if (!u.kids.length) return;
      var cx = kx;
      var group = { from: anchorX, top: u.beside ? y + H / 2 : y + H, kids: [] };
      groups.push(group);
      u.kids.forEach(function (k) {
        var r = placeDown(k, cx, y + H + GY, out);
        group.kids.push(r.x + W / 2);
        cx += k.width + GX;
      });
      kx += u.width + GX * 2;
    });
    childBars(groups, y + H + GY / 2).forEach(function (bar, i) {
      groups[i].kids.forEach(function (k) {
        out.lines.push("M" + groups[i].from + "," + groups[i].top + "V" + bar + "H" + k + "V" + (y + H + GY));
      });
    });
    return me;
  }
  // předci: nad osobou otec vlevo a matka vpravo
  function up(id, depth) {
    var node = { id: id, parents: [] };
    var parents = own[id] || (parentsOf[id] ? parentsOf[id].partners : []);
    if (depth > 0) {
      if (unknown[id]) node.parents.push({ unknown: true, parents: [], width: W });
      parents.forEach(function (p) { if (byId[p]) node.parents.push(up(p, depth - 1)); });
    }
    var pw = node.parents.reduce(function (s, p) { return s + p.width; }, 0) + Math.max(0, node.parents.length - 1) * GX;
    node.width = Math.max(W, pw);
    return node;
  }
  function placeUp(node, cx, y, out, skipSelf) {
    if (!skipSelf) out.boxes.push({ id: node.id, unknown: node.unknown, x: cx - W / 2, y: y });
    if (!node.parents.length) return;
    var total = node.parents.reduce(function (s, p) { return s + p.width; }, 0) + (node.parents.length - 1) * GX;
    var x = cx - total / 2;
    var py = y - H - GY;
    var mid = y - GY / 2;
    node.parents.forEach(function (p) {
      var pcx = x + p.width / 2;
      out.lines.push("M" + cx + "," + y + "V" + mid + "H" + pcx + "V" + (py + H));
      placeUp(p, pcx, py, out, false);
      x += p.width + GX;
    });
  }

  function current() {
    var id = parseInt(location.hash.replace(/^#(strom--)?/, ""), 10);
    if (byId[id]) return id;
    return byId[D.main] ? D.main : (D.people[0] && D.people[0][0]);
  }

  // ── pohled pro telefon: rodina kolem jedné osoby na šířku obrazovky ──
  // Prarodiče, rodiče, osoba s partnerem a děti mají stálá místa, do stran se nic neposouvá.
  // Klepnutím na příbuzného se posune doprostřed on. Široký strom je na přepínači.
  var narrow = window.matchMedia("(max-width: 44rem)"), mode = "near", shown = null;
  var near = el("div", { "class": "near" });
  try { if (localStorage.getItem("atavia.tree") === "wide") mode = "wide"; } catch (e) { /* vypnuté úložiště */ }
  host.parentNode.insertBefore(near, host);
  var card = el("a", { "class": "button open-card" }, T.openCard);
  page.querySelector(".tree-bar").appendChild(card);
  var modes = page.querySelectorAll("[data-mode]");
  modes.forEach(function (b) {
    b.addEventListener("click", function () {
      mode = b.getAttribute("data-mode");
      try { localStorage.setItem("atavia.tree", mode); } catch (e) { /* platí do zavření stránky */ }
      draw(false);
    });
  });

  /** Vlastní rodiče na stálých místech: otec vlevo, matka vpravo; `null`, kde nikdo zapsaný není. */
  function parentPair(id) {
    var pair = [unknown[id] ? "unknown" : null, null];
    (own[id] || (parentsOf[id] ? parentsOf[id].partners : [])).forEach(function (p) {
      if (!byId[p]) return;
      var place = byId[p].sex === "f" ? 1 : 0;
      if (pair[place]) place = 1 - place;
      if (!pair[place]) pair[place] = p;
    });
    return pair;
  }
  function hasParents(id) { return parentPair(id).some(function (p) { return p > 0; }); }
  function hasKids(id) {
    return (unionsOf[id] || []).some(function (f) { return f.children.some(function (c) { return byId[c]; }); });
  }
  /** Osoba v pohledu; šipka ukazuje, že za ní rodina pokračuje. */
  function kin(id, kind) {
    if (id == null) return el("span");
    if (id === "unknown") return el("span", { "class": "kin nobody" }, T.fatherUnknown);
    var p = byId[id];
    var goes = kind.indexOf("up") >= 0 ? hasParents(id) : kind.indexOf("down") >= 0 && hasKids(id);
    var a = el("a", { "class": "kin " + p.sex + " " + kind + (goes ? " goes" : ""), href: kind === "root" ? personUrl(id) : treeUrl(id) });
    a.appendChild(portrait(p));
    var text = el("span", { "class": "kin-text" });
    text.appendChild(el("b", {}, p.name));
    text.appendChild(el("small", {}, p.years));
    a.appendChild(text);
    return a;
  }
  /** Spojnice mezi řadami; `lines` jsou dvojice [odkud, kam] v procentech šířky. */
  function joint(lines) {
    var s = svgEl("svg", { "class": "joint", viewBox: "0 0 100 10", preserveAspectRatio: "none", "aria-hidden": "true" });
    lines.forEach(function (l) { s.appendChild(svgEl("path", { d: "M" + l[0] + ",0V5H" + l[1] + "V10" })); });
    return s;
  }
  function row(kind, items) {
    var r = el("div", { "class": "near-row " + kind });
    items.forEach(function (x) { r.appendChild(x); });
    return r;
  }
  function drawNear(root) {
    near.textContent = "";
    var parents = parentPair(root), grand = [], up = [], lines = [];
    parents.forEach(function (p, i) {
      var pair = p > 0 ? parentPair(p) : [null, null];
      pair.forEach(function (g, j) {
        grand.push(g);
        if (g) up.push([12.5 + 50 * i + 25 * j, 25 + 50 * i]);
      });
    });
    var unions = unionsOf[root] || [];
    function besides(f) {
      var partner = f.partners.filter(function (p) { return p !== root && byId[p]; })[0];
      if (partner != null) return partner;
      return byId[root].sex !== "m" && f.children.length && f.children.every(function (c) { return unknown[c]; }) ? "unknown" : null;
    }
    var first = unions.length ? besides(unions[0]) : null;
    var middle = first ? 25 : 50;
    if (up.length) {
      near.appendChild(row("four", grand.map(function (g) { return kin(g, "tall up"); })));
      near.appendChild(joint(up));
    }
    if (parents[0] || parents[1]) {
      near.appendChild(row("two", parents.map(function (p) { return kin(p, "wide"); })));
      parents.forEach(function (p, i) { if (p) lines.push([25 + 50 * i, middle]); });
      near.appendChild(joint(lines));
    }
    near.appendChild(row(first ? "two couple" : "one", first ? [kin(root, "root"), kin(first, "wide up")] : [kin(root, "root")]));
    unions.forEach(function (f, i) {
      var partner = besides(f);
      var kids = f.children.filter(function (c) { return byId[c]; });
      // další svazek má partnera nad dětmi; bez zapsaného partnera je tam znovu osoba sama
      if (i && (partner || kids.length)) near.appendChild(row("one again", [partner ? kin(partner, "wide up") : kin(root, "root")]));
      if (!kids.length) return;
      near.appendChild(joint([[50, 50]]));
      near.appendChild(row("kids", kids.map(function (c) { return kin(c, "tall down"); })));
    });
    var siblings = (parentsOf[root] ? parentsOf[root].children : []).filter(function (c) { return c !== root && byId[c]; });
    if (siblings.length) {
      near.appendChild(el("h2", {}, T.siblings));
      near.appendChild(row("kids", siblings.map(function (c) { return kin(c, "tall down"); })));
    }
    near.appendChild(el("p", { "class": "note" }, T.nearHint));
    // obsah přijede ze strany, na kterou se šlo
    var from = "";
    if (shown != null && shown !== root) {
      if (parentPair(shown).indexOf(root) >= 0 || parentPair(shown).some(function (p) { return p > 0 && parentPair(p).indexOf(root) >= 0; })) from = "from-above";
      else if (parentPair(root).indexOf(shown) >= 0) from = "from-below";
      else from = "from-side";
      scrollTo(0, 0);
    }
    near.className = "near";
    void near.offsetWidth;
    near.className = "near " + from;
    shown = root;
  }

  function draw(keepView) {
    // v jednom souboru se strom kreslí, až když je vidět
    if (single && !/^#strom(--|$)/.test(location.hash)) return;
    var root = current();
    var small = narrow.matches && mode === "near";
    page.classList.toggle("near-tree", small);
    modes.forEach(function (b) { b.setAttribute("aria-pressed", b.getAttribute("data-mode") === mode ? "true" : "false"); });
    host.innerHTML = "";
    near.textContent = "";
    marked = null;
    if (root == null) { page.classList.remove("near-tree"); host.appendChild(el("p", { "class": "note" }, T.emptyTree)); return; }
    var person = byId[root];
    heading.textContent = T.tree + ": " + person.name;
    if (!single) document.title = person.name + " – " + T.tree;
    card.setAttribute("href", personUrl(root));
    if (small) return drawNear(root);
    var out = { boxes: [], lines: [] };
    var d = down(root, parseInt(downSel.value, 10), {});
    var rootBox = placeDown(d, 0, 0, out);
    rootBox.root = true;
    placeUp(up(root, parseInt(upSel.value, 10)), rootBox.x + W / 2, 0, out, true);

    svg = svgEl("svg", { role: "img", "aria-label": T.treeOf + " " + person.name });
    layer = svgEl("g", {});
    svg.appendChild(layer);
    out.lines.forEach(function (l) { layer.appendChild(svgEl("path", { d: l, "class": "line" })); });
    var minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    out.boxes.forEach(function (b) {
      var p = byId[b.id];
      minX = Math.min(minX, b.x); minY = Math.min(minY, b.y);
      maxX = Math.max(maxX, b.x + W); maxY = Math.max(maxY, b.y + H);
      if (b.unknown) {
        var u = svgEl("g", { "class": "box unknown", transform: "translate(" + b.x + "," + b.y + ")" });
        u.appendChild(svgEl("rect", { width: W, height: H, rx: 8 }));
        var label = svgEl("text", { x: W / 2, y: H / 2 + 5 });
        label.textContent = T.fatherUnknown;
        u.appendChild(label);
        layer.appendChild(u);
        return;
      }
      var g = svgEl("g", { "class": "box " + p.sex + (b.root ? " root" : ""), transform: "translate(" + b.x + "," + b.y + ")", tabindex: "0", role: "button" });
      g.appendChild(svgEl("rect", { width: W, height: H, rx: 8 }));
      var tx = 10;
      if (p.img) {
        var clip = "c" + b.id + "_" + Math.round(b.x) + "_" + Math.round(b.y);
        var cp = svgEl("clipPath", { id: clip });
        cp.appendChild(svgEl("circle", { cx: 26, cy: H / 2, r: 18 }));
        g.appendChild(cp);
        // kruh míří na obličej; bez známého středu ukáže u fotky na výšku její horní část
        var r = p.focus ? p.focus[2] : 1, iw = 36 * Math.max(r, 1), ih = 36 / Math.min(r, 1);
        var shift = function (size, center) { return Math.min(Math.max(size * center - 18, 0), size - 36); };
        var im = svgEl("image", {
          x: 8 - (p.focus ? shift(iw, p.focus[0]) : 0), y: H / 2 - 18 - (p.focus ? shift(ih, p.focus[1]) : 0),
          width: iw, height: ih, "clip-path": "url(#" + clip + ")", preserveAspectRatio: "xMidYMin slice"
        });
        picture(p, function (url) { im.setAttribute("href", url); });
        g.appendChild(im);
        tx = 50;
      }
      var t = svgEl("text", { x: tx, y: 22 });
      t.textContent = fit(p.name, p.img ? 19 : 24);
      g.appendChild(t);
      var y = svgEl("text", { x: tx, y: 40, "class": "y" });
      y.textContent = p.years;
      g.appendChild(y);
      var title = svgEl("title", {});
      title.textContent = p.name + (p.years ? " (" + p.years + ")" : "");
      g.appendChild(title);
      // klik jen označí, strom zůstane stát: druhý klik dvojkliku tak patří téže osobě
      g.addEventListener("click", function () { if (!moved) mark(b.id, g); });
      g.addEventListener("dblclick", function () { if (!moved) location.href = personUrl(b.id); });
      g.addEventListener("keydown", function (e) {
        if (e.key !== "Enter") return;
        if (marked === g) location.href = personUrl(b.id); else mark(b.id, g);
      });
      layer.appendChild(g);
      if (b.root) mark(b.id, g);
    });
    bounds = { x: minX - 30, y: minY - 30, w: maxX - minX + 60, h: maxY - minY + 60 };
    host.appendChild(svg);
    if (!keepView) fitView(rootBox);
    apply();
  }

  // panel pod stromem: označená osoba, její karta a strom od ní
  var marked = null, panel = el("div", { "class": "tree-panel" });
  function mark(id, box) {
    if (marked) marked.classList.remove("marked");
    marked = box;
    box.classList.add("marked");
    var p = byId[id];
    panel.innerHTML = "";
    var who = el("a", { "class": "who " + p.sex, href: personUrl(id) });
    who.appendChild(portrait(p));
    var text = el("span", { "class": "who-text" });
    text.appendChild(el("b", {}, p.name));
    text.appendChild(el("small", {}, p.years));
    who.appendChild(text);
    panel.appendChild(who);
    var buttons = el("div", { "class": "tree-actions" });
    buttons.appendChild(el("a", { "class": "button", href: personUrl(id) }, T.openCard));
    if (id !== current()) buttons.appendChild(el("a", { "class": "button plain", href: treeUrl(id) }, T.fromHere));
    panel.appendChild(buttons);
  }
  host.parentNode.appendChild(panel);

  /** Místo pro strom: plocha bez panelu. */
  function area() {
    var r = host.getBoundingClientRect();
    return { width: r.width, height: Math.max(120, r.height - panel.offsetHeight - 10) };
  }
  function fitAll() {
    var r = area();
    view.k = Math.min(1.2, r.width / bounds.w, r.height / bounds.h);
    view.x = (r.width - bounds.w * view.k) / 2 - bounds.x * view.k;
    view.y = (r.height - bounds.h * view.k) / 2 - bounds.y * view.k;
  }
  function fitView(rootBox) {
    fitAll();
    if (view.k >= 0.62) return;
    // velký strom: čitelně, s hlavní osobou uprostřed
    var r = area();
    view.k = 0.82;
    view.x = r.width / 2 - (rootBox.x + W / 2) * view.k;
    view.y = r.height * 0.6 - (rootBox.y + H / 2) * view.k;
  }
  function apply() {
    if (layer) layer.setAttribute("transform", "translate(" + view.x + "," + view.y + ") scale(" + view.k + ")");
  }
  function zoom(f, cx, cy) {
    var r = host.getBoundingClientRect();
    if (cx == null) { cx = r.width / 2; cy = r.height / 2; }
    var k = Math.max(0.15, Math.min(3, view.k * f));
    view.x = cx - (cx - view.x) * (k / view.k);
    view.y = cy - (cy - view.y) * (k / view.k);
    view.k = k;
    apply();
  }

  // posun tažením, přiblížení kolečkem a dvěma prsty
  var pointers = {}, last = null, moved = false, pinch = null;
  host.addEventListener("pointerdown", function (e) {
    pointers[e.pointerId] = { x: e.clientX, y: e.clientY };
    last = { x: e.clientX, y: e.clientY };
    moved = false;
    host.classList.add("dragging");
  });
  host.addEventListener("pointermove", function (e) {
    if (!pointers[e.pointerId]) return;
    pointers[e.pointerId] = { x: e.clientX, y: e.clientY };
    var ids = Object.keys(pointers);
    if (ids.length === 2) {
      var a = pointers[ids[0]], b = pointers[ids[1]];
      var dist = Math.hypot(a.x - b.x, a.y - b.y);
      if (pinch) {
        var r = host.getBoundingClientRect();
        zoom(dist / pinch, (a.x + b.x) / 2 - r.left, (a.y + b.y) / 2 - r.top);
      }
      pinch = dist;
      moved = true;
      return;
    }
    var dx = e.clientX - last.x, dy = e.clientY - last.y;
    if (Math.abs(dx) + Math.abs(dy) > 3) moved = true;
    if (moved && !host.hasPointerCapture(e.pointerId)) host.setPointerCapture(e.pointerId);
    view.x += dx; view.y += dy;
    last = { x: e.clientX, y: e.clientY };
    apply();
  });
  function release(e) {
    delete pointers[e.pointerId];
    pinch = null;
    if (!Object.keys(pointers).length) host.classList.remove("dragging");
  }
  host.addEventListener("pointerup", release);
  host.addEventListener("pointercancel", release);
  host.addEventListener("wheel", function (e) {
    e.preventDefault();
    var r = host.getBoundingClientRect();
    zoom(Math.exp(-e.deltaY * 0.0015), e.clientX - r.left, e.clientY - r.top);
  }, { passive: false });
  host.addEventListener("keydown", function (e) {
    var step = 60;
    if (e.key === "+" || e.key === "=") zoom(1.2);
    else if (e.key === "-") zoom(1 / 1.2);
    else if (e.key === "ArrowLeft") view.x += step;
    else if (e.key === "ArrowRight") view.x -= step;
    else if (e.key === "ArrowUp") view.y += step;
    else if (e.key === "ArrowDown") view.y -= step;
    else return;
    e.preventDefault();
    apply();
  });
  byPage("strom", "strom-vetsi").addEventListener("click", function () { zoom(1.25); });
  byPage("strom", "strom-mensi").addEventListener("click", function () { zoom(0.8); });
  byPage("strom", "strom-cely").addEventListener("click", function () {
    fitAll();
    apply();
  });
  upSel.addEventListener("change", function () { draw(false); });
  downSel.addEventListener("change", function () { draw(false); });
  window.addEventListener("hashchange", function () { draw(false); });
  if (narrow.addEventListener) narrow.addEventListener("change", function () { draw(false); });
  if (single) {
    // Stránku vybírá CSS podle :target, takže strom od osoby musí mít v dokumentu svoje místo.
    var place = function (hash) {
      if (!/^#strom--\d+$/.test(hash) || document.getElementById(hash.slice(1))) return;
      page.insertBefore(el("i", { id: hash.slice(1), "class": "tree-place" }), page.firstChild);
      return true;
    };
    document.addEventListener("click", function (e) {
      var a = e.target.closest && e.target.closest('a[href^="#strom--"]');
      if (a) place(a.getAttribute("href"));
    }, true);
    // spodní lišta je jedna pro celý soubor: ze stránky osoby vede do stromu od ní
    var toTree = document.querySelector(".dock .to-tree");
    var follow = function () {
      var m = /^#osoba-(\d+)/.exec(location.hash);
      if (toTree) toTree.setAttribute("href", m ? treeUrl(m[1]) : "#strom");
    };
    window.addEventListener("hashchange", follow);
    follow();
    // soubor otevřený rovnou na stromu osoby; na zaheslovaném webu adresu zopakuje lock.js
    var start = location.hash;
    if (place(start) && !LOCK) { location.replace("#"); location.replace(start); }
  }
  draw(false);
})();

// Mapa míst (stránka míst): podklad OpenStreetMap, body míst, klepnutí přejde na místo v seznamu.
(function () {
  "use strict";
  var host = document.getElementById("mapa");
  var P = window.ATAVIA_MAP;
  if (!host || !P || !P.length) return;
  var TILE = 256, MIN = 2, MAX = 17;
  var view = { z: 7, cx: 0, cy: 0 };
  var maxCount = Math.max.apply(null, P.map(function (p) { return p[3]; }).concat([1]));
  // stránky otevřené přímo z disku: OpenStreetMap dlaždice nepustí („Access blocked“),
  // proto se místo nich ukáže vysvětlení; body míst a seznam zůstanou
  var local = location.protocol === "file:";

  function project(lat, lon, z) {
    var size = TILE * Math.pow(2, z);
    var s = Math.sin(Math.max(-85, Math.min(85, lat)) * Math.PI / 180);
    return [(lon + 180) / 360 * size, (0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)) * size];
  }
  function unproject(x, y, z) {
    var size = TILE * Math.pow(2, z);
    var n = Math.PI - 2 * Math.PI * y / size;
    return [180 / Math.PI * Math.atan(0.5 * (Math.exp(n) - Math.exp(-n))), x / size * 360 - 180];
  }

  var tiles = document.createElement("div");
  tiles.className = "map-tiles";
  var svgNs = "http://www.w3.org/2000/svg";
  var svg = document.createElementNS(svgNs, "svg");
  host.appendChild(tiles);
  host.appendChild(svg);
  var tools = document.createElement("div");
  tools.className = "map-tools";
  [["+", host.dataset.zoomIn, function () { setZoom(view.z + 1); }],
   ["−", host.dataset.zoomOut, function () { setZoom(view.z - 1); }],
   ["⤢", host.dataset.fit, fit]].forEach(function (b) {
    var btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = b[0];
    btn.title = b[1] || "";
    btn.setAttribute("aria-label", b[1] || b[0]);
    btn.addEventListener("click", b[2]);
    btn.addEventListener("pointerdown", function (e) { e.stopPropagation(); });
    tools.appendChild(btn);
  });
  host.appendChild(tools);
  var attr = document.createElement("div");
  attr.className = "map-attribution";
  var link = document.createElement("a");
  link.href = "https://www.openstreetmap.org/copyright";
  link.target = "_blank";
  link.rel = "noopener";
  link.textContent = host.dataset.attribution || "© OpenStreetMap";
  attr.appendChild(link);
  host.appendChild(attr);
  if (local && host.dataset.fileNote) {
    var note = document.createElement("div");
    note.className = "map-file-note";
    note.textContent = host.dataset.fileNote;
    host.appendChild(note);
  }

  function size() { return [host.clientWidth || 600, host.clientHeight || 400]; }

  function fit() {
    var wh = size();
    var z = MAX - 4;
    for (; z > MIN; z--) {
      var xs = [], ys = [];
      P.forEach(function (p) { var q = project(p[1], p[2], z); xs.push(q[0]); ys.push(q[1]); });
      if (Math.max.apply(null, xs) - Math.min.apply(null, xs) <= wh[0] - 60 &&
          Math.max.apply(null, ys) - Math.min.apply(null, ys) <= wh[1] - 60) break;
    }
    if (P.length === 1) z = 11;
    var lats = P.map(function (p) { return p[1]; }), lons = P.map(function (p) { return p[2]; });
    var c = project((Math.min.apply(null, lats) + Math.max.apply(null, lats)) / 2,
      (Math.min.apply(null, lons) + Math.max.apply(null, lons)) / 2, z);
    view = { z: z, cx: c[0], cy: c[1] };
    draw();
  }

  function setZoom(z, ax, ay) {
    var wh = size();
    z = Math.max(MIN, Math.min(MAX, z));
    if (z === view.z) return;
    if (ax == null) { ax = wh[0] / 2; ay = wh[1] / 2; }
    var ll = unproject(view.cx - wh[0] / 2 + ax, view.cy - wh[1] / 2 + ay, view.z);
    var q = project(ll[0], ll[1], z);
    view = { z: z, cx: q[0] - ax + wh[0] / 2, cy: q[1] - ay + wh[1] / 2 };
    draw();
  }

  function draw() {
    var wh = size(), w = wh[0], h = wh[1], n = Math.pow(2, view.z);
    tiles.textContent = "";
    var x0 = Math.floor((view.cx - w / 2) / TILE), x1 = Math.floor((view.cx + w / 2) / TILE);
    if (local) x1 = x0 - 1; // bez dlaždic
    var y0 = Math.max(0, Math.floor((view.cy - h / 2) / TILE)), y1 = Math.min(n - 1, Math.floor((view.cy + h / 2) / TILE));
    for (var x = x0; x <= x1; x++) {
      for (var y = y0; y <= y1; y++) {
        var img = document.createElement("img");
        img.alt = "";
        img.draggable = false;
        // bez internetu se dlaždice neukáže (zůstane jen podklad a body míst)
        img.onerror = function () { this.style.visibility = "hidden"; };
        img.src = "https://tile.openstreetmap.org/" + view.z + "/" + (((x % n) + n) % n) + "/" + y + ".png";
        img.style.left = (x * TILE - view.cx + w / 2) + "px";
        img.style.top = (y * TILE - view.cy + h / 2) + "px";
        tiles.appendChild(img);
      }
    }
    svg.setAttribute("width", w);
    svg.setAttribute("height", h);
    svg.textContent = "";
    P.forEach(function (p) {
      var q = project(p[1], p[2], view.z);
      var x = q[0] - view.cx + w / 2, y = q[1] - view.cy + h / 2;
      if (x < -20 || y < -20 || x > w + 20 || y > h + 20) return;
      var r = 4 + 8 * Math.sqrt(p[3] / maxCount);
      var a = document.createElementNS(svgNs, "a");
      a.setAttribute("href", "#" + p[4]);
      var c = document.createElementNS(svgNs, "circle");
      c.setAttribute("cx", x);
      c.setAttribute("cy", y);
      c.setAttribute("r", r);
      var t = document.createElementNS(svgNs, "title");
      t.textContent = p[0];
      c.appendChild(t);
      a.appendChild(c);
      if (view.z >= 9) {
        var l = document.createElementNS(svgNs, "text");
        l.setAttribute("x", x + r + 3);
        l.setAttribute("y", y + 4);
        l.textContent = p[0];
        a.appendChild(l);
      }
      svg.appendChild(a);
    });
  }

  var drag = null;
  host.addEventListener("pointerdown", function (e) {
    if (e.button !== 0 || e.target.closest("a")) return;
    drag = { x: e.clientX, y: e.clientY };
    host.setPointerCapture(e.pointerId);
  });
  host.addEventListener("pointermove", function (e) {
    if (!drag) return;
    view.cx -= e.clientX - drag.x;
    view.cy -= e.clientY - drag.y;
    drag = { x: e.clientX, y: e.clientY };
    draw();
  });
  host.addEventListener("pointerup", function () { drag = null; });
  var acc = 0;
  host.addEventListener("wheel", function (e) {
    e.preventDefault();
    acc += e.deltaY;
    if (Math.abs(acc) < 40) return;
    var r = host.getBoundingClientRect();
    setZoom(view.z + (acc < 0 ? 1 : -1), e.clientX - r.left, e.clientY - r.top);
    acc = 0;
  }, { passive: false });
  host.addEventListener("keydown", function (e) {
    var k = e.key;
    if (k === "+" || k === "=") setZoom(view.z + 1);
    else if (k === "-") setZoom(view.z - 1);
    else if (k === "ArrowLeft") { view.cx -= 80; draw(); }
    else if (k === "ArrowRight") { view.cx += 80; draw(); }
    else if (k === "ArrowUp") { view.cy -= 80; draw(); }
    else if (k === "ArrowDown") { view.cy += 80; draw(); }
    else return;
    e.preventDefault();
  });
  window.addEventListener("resize", draw);
  fit();
})();
