// Slab website: everything here is optional. The page works without it.
(function () {
  "use strict";
  var $ = function (id) { return document.getElementById(id); };
  var all = function (sel, root) { return Array.from((root || document).querySelectorAll(sel)); };
  var calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Accent color, remembered in this browser only (see theme.js).
  var accents = all("[data-site-accent]");
  function setAccent(id) {
    document.documentElement.dataset.accent = id;
    accents.forEach(function (b) { b.setAttribute("aria-pressed", String(b.dataset.siteAccent === id)); });
    var meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.content = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim();
  }
  accents.forEach(function (b) {
    b.addEventListener("click", function () {
      setAccent(b.dataset.siteAccent);
      try { localStorage.setItem("slab.site.accent.v1", b.dataset.siteAccent); } catch (_) {}
    });
  });
  setAccent(document.documentElement.dataset.accent || "orange");

  // Menu on small screens
  var menuBtn = $("menuBtn"), menu = $("mobileLinks");
  if (menuBtn && menu) {
    var setMenu = function (open) {
      menu.classList.toggle("open", open);
      menuBtn.setAttribute("aria-expanded", String(open));
      menuBtn.setAttribute("aria-label", open ? "Close menu" : "Open menu");
    };
    menuBtn.addEventListener("click", function () { setMenu(!menu.classList.contains("open")); });
    menu.addEventListener("click", function (e) { if (e.target.closest("a")) setMenu(false); });
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape" && menu.classList.contains("open")) { setMenu(false); menuBtn.focus(); }
    });
  }

  // Before-and-after sliders
  all(".compare").forEach(function (box) {
    var range = box.querySelector("input");
    var show = function () { box.style.setProperty("--pos", range.value + "%"); };
    range.addEventListener("input", function () { range.dataset.used = "1"; show(); });
  });
  all(".spread").forEach(function (box) {
    var range = box.querySelector("input");
    range.addEventListener("input", function () { range.dataset.used = "1"; box.style.setProperty("--pull", range.value / 100); });
  });
  // Sweep the slider once when a demo appears, so it is clear that it moves.
  function sweep(demo) {
    var range = demo.querySelector("input");
    if (calm || range.dataset.used || range.dataset.swept) return;
    range.dataset.swept = "1";
    var to = Number(range.value), from = demo.querySelector(".compare") ? 96 : 0, start = null;
    requestAnimationFrame(function step(t) {
      if (range.dataset.used) return;
      start = start || t;
      var p = Math.min((t - start) / 1100, 1), v = from + (to - from) * (1 - Math.pow(1 - p, 4));
      range.value = v;
      var box = range.closest(".compare");
      if (box) box.style.setProperty("--pos", v + "%");
      else range.closest(".spread").style.setProperty("--pull", v / 100);
      if (p < 1) requestAnimationFrame(step);
    });
  }
  var tabs = all('[role="tab"]');
  function pickTab(tab, focus) {
    tabs.forEach(function (t) {
      var on = t === tab;
      t.setAttribute("aria-selected", String(on));
      t.tabIndex = on ? 0 : -1;
      $(t.getAttribute("aria-controls")).hidden = !on;
    });
    if (focus) tab.focus();
    sweep($(tab.getAttribute("aria-controls")));
  }
  tabs.forEach(function (tab, i) {
    tab.addEventListener("click", function () {
      pickTab(tab);
      // On a phone the demo sits above the tabs and may be off screen.
      var stage = document.querySelector(".stage");
      if (stage.getBoundingClientRect().top < 68) stage.scrollIntoView({ block: "start", behavior: calm ? "auto" : "smooth" });
    });
    tab.addEventListener("keydown", function (e) {
      var to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key];
      if (to === undefined) return;
      e.preventDefault();
      pickTab(tabs[(to + tabs.length) % tabs.length], true);
    });
  });
  if (tabs.length) sweep($(tabs[0].getAttribute("aria-controls")));

  // Three steps and their screenshots
  var steps = all("[data-step]"), shots = all(".shot");
  steps.forEach(function (b, i) {
    b.addEventListener("click", function () {
      steps.forEach(function (x, n) { x.setAttribute("aria-pressed", String(n === i)); });
      shots.forEach(function (x, n) { x.classList.toggle("on", n === i); x.setAttribute("aria-hidden", String(n !== i)); });
    });
  });
  shots.forEach(function (x, n) { x.setAttribute("aria-hidden", String(n !== 0)); });

  // Find a tool
  var search = $("featureSearch"), filters = all("[data-filter]");
  if (search && filters.length) {
    var groups = all(".group"), current = "all";
    var refresh = function () {
      var words = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean), found = 0;
      groups.forEach(function (g) {
        var inGroup = 0, name = g.querySelector("h3").textContent.toLowerCase();
        all("[data-tool]", g).forEach(function (li) {
          var text = li.textContent.toLowerCase() + " " + li.dataset.tool + " " + name;
          var on = (current === "all" || current === g.dataset.group) && words.every(function (w) { return text.indexOf(w) !== -1; });
          li.hidden = !on;
          if (on) inGroup++;
        });
        g.hidden = !inGroup;
        found += inGroup;
      });
      filters.forEach(function (b) { b.setAttribute("aria-pressed", String(b.dataset.filter === current)); });
      $("featureCount").textContent = found + (found === 1 ? " tool" : " tools") + " shown";
      $("featureEmpty").hidden = found > 0;
    };
    filters.forEach(function (b) { b.addEventListener("click", function () { current = b.dataset.filter; refresh(); }); });
    search.addEventListener("input", function () {
      // A search looks through every tool, whatever category was open.
      if (search.value.trim()) current = "all";
      refresh();
    });
    $("featureReset").addEventListener("click", function () { search.value = ""; current = "all"; refresh(); search.focus(); });
    // The full list is long on a phone, so start with one category there.
    if (matchMedia("(max-width: 560px)").matches) current = "organize";
    $("featureControls").hidden = false;
    $("filters").hidden = false;
    refresh();
  }

  // Point the main button at the right download for this computer.
  var ua = navigator.userAgent;
  var os = /Android|iPhone|iPad/.test(ua) || (/Mac/.test(ua) && navigator.maxTouchPoints > 1) ? "" : /Windows/.test(ua) ? "windows" : /Mac/.test(ua) ? "mac" : /Linux/.test(ua) ? "linux" : "";
  var card = os && document.querySelector('[data-os="' + os + '"]');
  if (card) {
    $("getSlab").textContent = "Download for " + { windows: "Windows", mac: "macOS", linux: "Linux" }[os];
    // Two kinds of Mac look the same to a website, so Mac visitors choose below.
    if (os === "windows") $("getSlab").href = card.querySelector(".btn").href;
    var here = document.createElement("small");
    here.textContent = "Your computer";
    card.querySelector("h3").append(here);
  }

  // Copy buttons
  var toast = $("toast"), timer;
  function say(message) {
    toast.textContent = message;
    toast.classList.add("show");
    clearTimeout(timer);
    timer = setTimeout(function () { toast.classList.remove("show"); }, 2200);
  }
  all("[data-copy]").forEach(function (el) {
    el.addEventListener("click", function () {
      var done = navigator.clipboard ? navigator.clipboard.writeText(el.dataset.copy) : Promise.reject();
      done.then(function () { say("Docker command copied"); }, function () { say("Copying is blocked. Select the command and copy it."); });
    });
  });

  // Stars and downloads from GitHub. If it can't be reached, nothing is shown.
  function put(ids, text) { ids.forEach(function (id) { var el = $(id); if (el) { el.textContent = text; el.hidden = false; } }); }
  if ($("ghStar")) {
    var api = "https://api.github.com/repos/Sanjays2402/slab";
    var get = function (url) { return fetch(url).then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); }); };
    get(api).then(function (d) {
      var n = d.stargazers_count;
      if (typeof n === "number") put(["ghStar", "dlStars"], n.toLocaleString("en-US") + (n === 1 ? " star" : " stars") + " on GitHub");
    }).catch(function () {});
    var total = 0;
    var addPage = function (page) {
      return get(api + "/releases?per_page=100&page=" + page).then(function (releases) {
        releases.forEach(function (r) {
          r.assets.forEach(function (a) { if (/\.(dmg|msi|exe|deb|appimage|rpm)$/i.test(a.name)) total += a.download_count; });
        });
        if (releases.length === 100) return addPage(page + 1);
      });
    };
    // A partial total would be wrong, so it only appears once every page is in.
    addPage(1).then(function () { if (total) put(["dlCount", "dlTotal"], total.toLocaleString("en-US") + " downloads"); }).catch(function () {});
  }
})();
