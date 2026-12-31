// Interactive controls for the public website (feature 064).
(function () {
  "use strict";

  const THEME_KEY = "mb_vitrine_theme";
  const canvas = document.querySelector(".vitrine-canvas");
  if (!canvas) return;

  const menuBtn = canvas.querySelector(".menu");
  const nav = canvas.querySelector(".v-nav");
  const zoom = document.getElementById("zoom");
  let activePlatform = "ios";

  function readSavedTheme() {
    try {
      const saved = localStorage.getItem(THEME_KEY);
      if (saved === "dark" || saved === "light") return saved;
    } catch (_) {}
    return "light";
  }

  function applyTheme(theme) {
    document.documentElement.dataset.theme = theme;
    canvas.dataset.theme = theme;
    document.querySelectorAll(".preview-layout").forEach((el) => {
      el.dataset.theme = theme;
    });
    document.querySelectorAll("img[data-screen]").forEach((img) => {
      img.src = "/vitrine/screens/" + img.dataset.screen + "-" + theme + ".webp";
    });
  }

  function keepViewportAnchor(control, update) {
    const beforeTop = control.getBoundingClientRect().top;
    update();
    control.focus({ preventScroll: true });
    const delta = control.getBoundingClientRect().top - beforeTop;
    if (delta !== 0) window.scrollBy(0, delta);
  }

  function selectTab(btn, group, panelAttr, tabAttr) {
    const id = btn.getAttribute(tabAttr);
    group.querySelectorAll('[role="tab"]').forEach((t) => {
      const active = t === btn;
      t.setAttribute("aria-selected", String(active));
      t.tabIndex = active ? 0 : -1;
    });
    group.querySelectorAll("[" + panelAttr + "]").forEach((panel) => {
      panel.hidden = panel.getAttribute(panelAttr) !== id;
    });
  }

  function syncPlatform() {
    const mobile = canvas.querySelector("[data-mobile-group]");
    if (!mobile) return;
    mobile.querySelectorAll("[data-platform]").forEach((b) => {
      b.setAttribute("aria-pressed", String(b.dataset.platform === activePlatform));
    });
    mobile.querySelectorAll("[data-platform-panel]").forEach((p) => {
      p.hidden = p.dataset.platformPanel !== activePlatform;
    });
  }

  applyTheme(readSavedTheme());

  canvas.addEventListener("click", (e) => {
    if (e.target.closest('[data-action="toggle-theme"]')) {
      const next = canvas.dataset.theme === "dark" ? "light" : "dark";
      try {
        localStorage.setItem(THEME_KEY, next);
      } catch (_) {}
      applyTheme(next);
      return;
    }

    if (menuBtn && e.target.closest(".menu")) {
      const open = nav.classList.toggle("open");
      menuBtn.setAttribute("aria-expanded", String(open));
      return;
    }

    if (nav && nav.classList.contains("open") && e.target.closest(".v-nav a")) {
      nav.classList.remove("open");
      if (menuBtn) menuBtn.setAttribute("aria-expanded", "false");
      return;
    }

    const tab = e.target.closest("[data-tab]");
    if (tab) {
      const group = tab.closest("[data-tab-group]");
      if (group) keepViewportAnchor(tab, () => selectTab(tab, group, "data-panel", "data-tab"));
      return;
    }

    const roleTab = e.target.closest("[data-role]");
    if (roleTab) {
      const group = roleTab.closest("[data-mobile-group]");
      if (group) keepViewportAnchor(roleTab, () => selectTab(roleTab, group, "data-role-panel", "data-role"));
      return;
    }

    const platformBtn = e.target.closest("[data-platform]");
    if (platformBtn) {
      keepViewportAnchor(platformBtn, () => {
        activePlatform = platformBtn.dataset.platform;
        syncPlatform();
      });
      return;
    }

    const palBtn = e.target.closest("[data-palette-btn]");
    if (palBtn) {
      const group = palBtn.closest("[data-palette-group]");
      if (!group) return;
      keepViewportAnchor(palBtn, () => {
        const id = palBtn.dataset.paletteBtn;
        group.querySelectorAll("[data-palette-btn]").forEach((b) => {
          b.setAttribute("aria-pressed", String(b === palBtn));
        });
        group.querySelectorAll("[data-palette-panel]").forEach((p) => {
          p.hidden = p.dataset.palettePanel !== id;
        });
      });
      return;
    }

    const enlarge = e.target.closest("button.enlarge");
    if (enlarge && zoom && enlarge.firstElementChild) {
      const holder = zoom.querySelector("div");
      const clone = enlarge.firstElementChild.cloneNode(true);
      const img = clone.tagName === "IMG" ? clone : clone.querySelector("img");
      if (img) img.loading = "eager";
      holder.replaceChildren(clone);
      zoom.showModal();
      holder.scrollTo(0, 0);
    }
  });

  canvas.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && nav && nav.classList.contains("open") && (!zoom || !zoom.open)) {
      nav.classList.remove("open");
      if (menuBtn) {
        menuBtn.setAttribute("aria-expanded", "false");
        menuBtn.focus();
      }
      return;
    }

    const tab = e.target.closest('[role="tab"]');
    if (!tab || !["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
    e.preventDefault();
    const tabs = Array.from(tab.parentElement.querySelectorAll('[role="tab"]'));
    const isRtl = canvas.dir === "rtl";
    const delta = (e.key === "ArrowRight") === !isRtl ? 1 : -1;
    const nextIdx =
      e.key === "Home"
        ? 0
        : e.key === "End"
          ? tabs.length - 1
          : (tabs.indexOf(tab) + delta + tabs.length) % tabs.length;
    tabs[nextIdx].click();
  });

  if (zoom) {
    zoom.addEventListener("click", (e) => {
      if (e.target === zoom || e.target.closest("button")) zoom.close();
    });
  }
})();
