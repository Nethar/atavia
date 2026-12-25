// Nápověda: zvětšení obrázku po kliknutí, hledání a obsah na úzké obrazovce.
(function () {
  function close(box, from) {
    box.remove();
    document.removeEventListener("keydown", box._key);
    if (from) from.focus();
  }
  document.querySelectorAll(".fig > a").forEach(function (a) {
    a.addEventListener("click", function (e) {
      e.preventDefault();
      var img = a.querySelector("img");
      var box = document.createElement("div");
      box.className = "zoom";
      box.setAttribute("role", "dialog");
      box.setAttribute("aria-label", img.alt);
      var big = document.createElement("img");
      big.src = a.getAttribute("href");
      big.alt = img.alt;
      var x = document.createElement("button");
      x.type = "button";
      x.textContent = "×";
      x.setAttribute("aria-label", "Zavřít");
      box.appendChild(big);
      box.appendChild(x);
      box.addEventListener("click", function () { close(box, a); });
      // celá stránka matriky: další kliknutí ji ukáže v plné velikosti na místě, kam se kliklo
      if (a.closest(".scan")) {
        box.classList.add("page");
        big.addEventListener("click", function (e) {
          e.stopPropagation();
          var r = big.getBoundingClientRect();
          var x = (e.clientX - r.left) / r.width;
          var y = (e.clientY - r.top) / r.height;
          if (!box.classList.toggle("big")) return;
          box.scrollLeft = x * big.offsetWidth - box.clientWidth / 2;
          box.scrollTop = y * big.offsetHeight - box.clientHeight / 2;
        });
      }
      box._key = function (k) { if (k.key === "Escape") close(box, a); };
      document.addEventListener("keydown", box._key);
      document.body.appendChild(box);
      x.focus();
    });
  });

  // ukázka v návodu: před spuštěním jedno velké tlačítko, ovládání až při přehrávání (zakrývá spodek obrazu)
  document.querySelectorAll(".clip video").forEach(function (video) {
    var play = document.createElement("button");
    play.type = "button";
    play.className = "play";
    play.setAttribute("aria-label", "Přehrát: " + (video.getAttribute("aria-label") || "ukázku"));
    video.controls = false;
    function start() {
      play.remove();
      video.controls = true;
      video.focus();
      var started = video.play();
      if (started) started.catch(function () {});
    }
    play.addEventListener("click", start);
    video.parentNode.appendChild(play);
  });

  // odkaz na místo uvnitř sbalených podrobností je rozbalí
  function unfold() {
    var el = location.hash.length > 1 && document.getElementById(location.hash.slice(1));
    var box = el && el.closest("details");
    if (box && !box.open) {
      box.open = true;
      el.scrollIntoView();
    }
  }
  window.addEventListener("hashchange", unfold);
  unfold();

  var button = document.querySelector(".toc-button");
  if (button) {
    button.addEventListener("click", function () {
      var on = document.querySelector(".toc").classList.toggle("on");
      button.setAttribute("aria-expanded", on);
    });
  }

  // Hledání nezáleží na diakritice ani velikosti písmen; podklad (hledani.js) se načte až při prvním použití.
  function norm(s) { return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase(); }
  // Kmen slova bez koncovky, aby „flashka“ našla i „flashku“ a „tiskárna“ „tiskárny“.
  function stem(w) { return w.length < 5 ? w : w.replace(/[aeiouy]+[mhv]?$/, ""); }
  var SMALL = ["a", "i", "k", "o", "s", "u", "v", "z", "do", "na", "od", "po", "se", "si", "ze", "ke", "ve", "mi", "je", "to", "jak", "pro", "muj", "moje", "mam", "chci", "kde", "kdyz"];
  var index = null;
  var loading = false;
  function load(base, done) {
    if (index) return done();
    waiting.push(done);
    if (loading) return;
    loading = true;
    var s = document.createElement("script");
    s.src = base + "hledani.js";
    s.onload = function () {
      index = window.HELP_INDEX.map(function (r) {
        return { url: r[0], page: r[1], part: r[2], text: r[3], title: norm(r[1] + " " + r[2]), body: norm(r[3]), words: norm(r[4] || "") };
      });
      waiting.splice(0).forEach(function (f) { f(); });
    };
    s.onerror = function () { loading = false; };
    document.head.appendChild(s);
  }
  var waiting = [];

  document.querySelectorAll(".find").forEach(function (box) {
    var input = box.querySelector("input");
    var hits = box.querySelector(".hits");
    var base = box.dataset.pages;
    function search() {
      var all = norm(input.value).split(/[^a-z0-9]+/).filter(Boolean);
      var words = all.filter(function (w) { return SMALL.indexOf(w) < 0; }).map(stem);
      if (!words.length) words = all;
      hits.textContent = "";
      hits.hidden = !words.length;
      if (!words.length) return;
      function has(r, w) { return r.title.includes(w) || r.words.includes(w) || r.body.includes(w); }
      // když všechna slova nikde nejsou, nabídnou se stránky aspoň s některými
      var need = words.length;
      var hit = [];
      while (need && !hit.length) {
        hit = index.filter(function (r) { return words.filter(function (w) { return has(r, w); }).length >= need; });
        if (!hit.length) need--;
      }
      var found = hit
        .map(function (r) {
          var score = words.reduce(function (n, w) {
            return n + (r.title.includes(w) ? 20 : 0) + (r.words.includes(w) ? 25 : 0) + Math.min(r.body.split(w).length - 1, 5);
          }, 0);
          return { score: score, r: r };
        })
        .sort(function (a, b) { return b.score - a.score; })
        .slice(0, 10);
      if (!found.length) {
        var none = document.createElement("p");
        none.textContent = "Nic se nenašlo. Zkuste jiné slovo.";
        hits.appendChild(none);
      }
      if (found.length && need < words.length) {
        var near = document.createElement("p");
        near.textContent = "Všechna slova nikde nejsou, nejblíž je tohle:";
        hits.appendChild(near);
      }
      found.forEach(function (f) {
        var a = document.createElement("a");
        a.href = base + f.r.url;
        a.textContent = f.r.part ? f.r.page + " › " + f.r.part : f.r.page;
        // ukázka začíná na celém slově kousek před nálezem
        var at = Math.max(0, f.r.body.indexOf(words[0]));
        var from = at > 40 ? f.r.text.indexOf(" ", at - 40) + 1 : 0;
        var sample = document.createElement("small");
        sample.textContent = (from ? "… " : "") + f.r.text.slice(from, from + 120) + (f.r.text.length > from + 120 ? " …" : "");
        a.appendChild(sample);
        a.addEventListener("click", function () { hits.hidden = true; });
        hits.appendChild(a);
      });
    }
    input.addEventListener("focus", function () { load(base, search); });
    input.addEventListener("input", function () { load(base, search); });
    input.addEventListener("keydown", function (e) {
      var first = hits.querySelector("a");
      if (e.key === "Escape") hits.hidden = true;
      if (e.key === "Enter" && first) first.click();
      if (e.key === "ArrowDown" && first) { e.preventDefault(); first.focus(); }
    });
    hits.addEventListener("keydown", function (e) {
      var a = document.activeElement;
      var to = e.key === "ArrowDown" ? a.nextElementSibling : e.key === "ArrowUp" ? a.previousElementSibling || input : null;
      if (to && to.tagName === "P") to = input;
      if (e.key === "Escape") { hits.hidden = true; input.focus(); }
      if (to) { e.preventDefault(); to.focus(); }
    });
    document.addEventListener("click", function (e) { if (!box.contains(e.target)) hits.hidden = true; });
  });
})();
