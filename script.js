// Slab site interactions: mobile menu, copy-to-clipboard, scroll reveal.
(function () {
  "use strict";

  // Website appearance. Does not change desktop app settings.
  var accents = document.querySelectorAll("[data-site-accent]");
  function selectAccent(id) {
    document.documentElement.dataset.accent = id;
    accents.forEach(function (button) {
      button.setAttribute("aria-pressed", button.dataset.siteAccent === id ? "true" : "false");
    });
  }
  accents.forEach(function (button) {
    button.addEventListener("click", function () {
      var id = button.dataset.siteAccent;
      selectAccent(id);
      try { localStorage.setItem("slab.site.accent.v1", id); } catch (_) {}
    });
  });
  selectAccent(document.documentElement.dataset.accent || "orange");

  // Enhance the static feature showcase with task filters and search.
  var featureControls = document.getElementById("featureControls");
  var featureSearch = document.getElementById("featureSearch");
  var featureCards = Array.from(document.querySelectorAll("[data-feature-category]"));
  var featureFilters = document.querySelectorAll("[data-feature-filter]");
  var featureCount = document.getElementById("featureCount");
  var featureEmpty = document.getElementById("featureEmpty");
  var featureReset = document.getElementById("featureReset");
  if (featureControls && featureSearch && featureCount && featureEmpty && featureReset && featureCards.length) {
    var featureCategory = "all";
    function filterFeatures() {
      var words = featureSearch.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      var count = 0;
      featureCards.forEach(function (card) {
        var content = card.textContent.toLowerCase();
        var matches = (featureCategory === "all" || card.dataset.featureCategory === featureCategory) && words.every(function (word) { return content.indexOf(word) !== -1; });
        card.hidden = !matches;
        if (matches) count++;
      });
      featureFilters.forEach(function (button) {
        button.setAttribute("aria-pressed", String(button.dataset.featureFilter === featureCategory));
      });
      featureCount.textContent = count + (count === 1 ? " feature" : " features") + " shown";
      featureEmpty.hidden = count > 0;
    }
    featureFilters.forEach(function (button) {
      button.addEventListener("click", function () {
        featureCategory = button.dataset.featureFilter;
        filterFeatures();
      });
    });
    featureSearch.addEventListener("input", filterFeatures);
    featureReset.addEventListener("click", function () {
      featureSearch.value = "";
      featureCategory = "all";
      filterFeatures();
      featureSearch.focus();
    });
    filterFeatures();
    featureControls.hidden = false;
  }

  // Mobile menu
  var menuBtn = document.getElementById("menuBtn");
  var mobileLinks = document.getElementById("mobileLinks");
  if (menuBtn && mobileLinks) {
    menuBtn.addEventListener("click", function () {
      var open = mobileLinks.classList.toggle("open");
      menuBtn.setAttribute("aria-expanded", open ? "true" : "false");
      menuBtn.setAttribute("aria-label", open ? "Close menu" : "Open menu");
    });
    mobileLinks.querySelectorAll("a").forEach(function (a) {
      a.addEventListener("click", function () {
        mobileLinks.classList.remove("open");
        menuBtn.setAttribute("aria-expanded", "false");
        menuBtn.setAttribute("aria-label", "Open menu");
      });
    });
  }

  // Copy to clipboard
  var toast = document.getElementById("toast");
  var toastTimer = null;
  function showToast(msg) {
    if (!toast) return;
    toast.textContent = msg || "Copied to clipboard";
    toast.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { toast.classList.remove("show"); }, 1800);
  }
  function copyText(text, done) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(done, function () { fallback(); });
    } else {
      fallback();
    }
    function fallback() {
      var ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand("copy"); } catch (e) {}
      document.body.removeChild(ta);
      done();
    }
  }
  document.querySelectorAll("[data-copy]").forEach(function (el) {
    el.addEventListener("click", function () {
      copyText(el.getAttribute("data-copy"), function () { showToast("Copied to clipboard"); });
    });
  });

  // Sticky mobile CTA: show after the hero, hide at the download section
  var stickyCta = document.getElementById("stickyCta");
  var downloadSec = document.getElementById("download");
  if (stickyCta) {
    var past = false, atDownload = false;
    function renderCta() {
      stickyCta.classList.toggle("show", past && !atDownload);
    }
    window.addEventListener("scroll", function () {
      past = window.scrollY > window.innerHeight * 0.75;
      renderCta();
    }, { passive: true });
    if (downloadSec && "IntersectionObserver" in window) {
      new IntersectionObserver(function (entries) {
        atDownload = entries[0].isIntersecting;
        renderCta();
      }, { threshold: 0.15 }).observe(downloadSec);
    }
  }

  // Image loading states
  document.querySelectorAll("img").forEach(function (img) {
    if (!img.complete) {
      img.classList.add("is-loading");
      img.addEventListener("load", function () { img.classList.remove("is-loading"); });
      img.addEventListener("error", function () { img.classList.remove("is-loading"); });
    }
  });

  // Scroll reveal
  var revealEls = document.querySelectorAll(".reveal");
  if ("IntersectionObserver" in window && revealEls.length) {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          entry.target.classList.add("in");
          io.unobserve(entry.target);
        }
      });
    }, { threshold: 0.12, rootMargin: "0px 0px -40px 0px" });
    revealEls.forEach(function (el) { io.observe(el); });
  } else {
    revealEls.forEach(function (el) { el.classList.add("in"); });
  }

  // Live GitHub star count (graceful fallback keeps the static label)
  var ghStar = document.getElementById("ghStar");
  if (ghStar) {
    fetch("https://api.github.com/repos/Sanjays2402/slab")
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (d) {
        if (d && typeof d.stargazers_count === "number") {
          var n = d.stargazers_count;
          var s = n >= 1000 ? (n / 1000).toFixed(1).replace(/\.0$/, "") + "k" : String(n);
          ghStar.textContent = "\u2605 " + s + " \u2014 Star on GitHub";
          var dlStars = document.getElementById("dlStars");
          if (dlStars) {
            dlStars.textContent = "\u2605 " + s + " on GitHub";
            dlStars.hidden = false;
          }
        }
      })
      .catch(function () {});
  }

  // Total installer downloads across every release (checksum files not counted).
  var dlCount = document.getElementById("dlCount");
  if (dlCount) {
    var total = 0;
    var addPage = function (page) {
      return fetch("https://api.github.com/repos/Sanjays2402/slab/releases?per_page=100&page=" + page)
        .then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); })
        .then(function (releases) {
          releases.forEach(function (release) {
            release.assets.forEach(function (asset) {
              if (/\.(dmg|msi|exe|deb|appimage|rpm)$/i.test(asset.name)) total += asset.download_count;
            });
          });
          if (releases.length === 100) return addPage(page + 1);
        });
    };
    addPage(1)
      .then(function () {
        if (!total) return;
        // Shown under the hero buttons and again in the Download section.
        [dlCount, document.getElementById("dlTotal")].forEach(function (el) {
          if (!el) return;
          el.textContent = "\u2193 " + total.toLocaleString("en-US") + " downloads";
          el.hidden = false;
        });
      })
      // A partial total would be wrong, so show nothing when GitHub is unavailable.
      .catch(function () {});
  }

  // Count-up stats
  document.querySelectorAll(".num[data-count]").forEach(function (el) {
    var target = parseInt(el.dataset.count, 10) || 0;
    var seen = new IntersectionObserver(function (entries, ob) {
      entries.forEach(function (e) {
        if (!e.isIntersecting) return;
        ob.disconnect();
        var start = null, dur = 1100;
        function step(ts) {
          if (!start) start = ts;
          var p = Math.min((ts - start) / dur, 1);
          el.textContent = Math.round(target * (1 - Math.pow(1 - p, 3)));
          if (p < 1) requestAnimationFrame(step);
        }
        requestAnimationFrame(step);
      });
    }, { threshold: 0.4 });
    seen.observe(el);
  });

  // Playground: the real 74-tool palette, filterable
  var TOOLS = ["Toolbox","Reader","Library","Search Library","Beacon AI","Beacon Search","PII Redact","Citations","Study","Glossary","Voice","Merge","Interleave","Split","Split by Chapter","Booklet","Resize Pages","Pages","Pages (list)","Edit Text","Compress","Extract","Extract Images","Attachments","Encrypt","Watermark","Convert","Metadata","Numbers","Sign","Loom (PDF/UA)","Crop","Rotate","PDF \u2192 Images","Remove Blank Pages","Insert","Header/Footer","Bates","Legal Stamp","Signet","Batch Sign","Redact","Veil","Compact","Streamline (Fast Web View)","Reflow (PDF \u2192 Word)","Tabulate (PDF \u2192 Excel)","Markdown (PDF \u2192 MD / HTML)","Bind (PDF \u2192 EPUB)","Auto-Redact","N-up","Markdown \u2192 PDF","Grayscale","Invert Colors","Page Labels","Flatten","Sanitize","Repair","OCR","Tables \u2192 CSV","Diff","Compare 3-way","Compare","Archive (PDF/A)","Press (PDF/X-4)","Forms","Quill Batch (CSV merge)","Quill Designer (author fields)","Quill Auto-Detect (\u2728 propose fields)","Atelier (Recipes)","Hopper (Watched Folders)","Loupe (PDF/A check)","Slides","Theater"];
  var pInput = document.getElementById("paletteInput");
  var pList = document.getElementById("paletteList");
  var pCount = document.getElementById("paletteCount");
  function esc(s) { return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  if (pInput && pList) {
    var matches = [], sel = 0;
    function paint() {
      pList.innerHTML = matches.length
        ? matches.map(function (t, i) {
            return '<li data-i="' + i + '" class="' + (i === sel ? "on" : "") + '"><span class="k">\u29c9</span>' + esc(t) + "</li>";
          }).join("")
        : '<li class="empty">No tool matches &mdash; <a href="#download">it&rsquo;s still free though.</a></li>';
      if (pCount) pCount.textContent = matches.length + " of " + TOOLS.length + " tools";
    }
    function filter() {
      var q = pInput.value.trim().toLowerCase();
      matches = TOOLS.filter(function (t) { return t.toLowerCase().indexOf(q) !== -1; }).slice(0, 8);
      sel = 0;
      paint();
    }
    function pick(i) {
      var t = matches[i];
      if (t) showToast("\u201c" + t + "\u201d lives in the app \u2014 download Slab to use it.");
    }
    pList.addEventListener("click", function (e) {
      var li = e.target.closest("li[data-i]");
      if (li) pick(parseInt(li.dataset.i, 10));
    });
    pList.addEventListener("mousemove", function (e) {
      var li = e.target.closest("li[data-i]");
      if (li) { sel = parseInt(li.dataset.i, 10); paint(); }
    });
    pInput.addEventListener("input", filter);
    pInput.addEventListener("keydown", function (e) {
      if (e.key === "ArrowDown") { e.preventDefault(); sel = Math.min(sel + 1, matches.length - 1); paint(); }
      else if (e.key === "ArrowUp") { e.preventDefault(); sel = Math.max(sel - 1, 0); paint(); }
      else if (e.key === "Enter") { e.preventDefault(); pick(sel); }
    });
    filter();
  }

})();
