/* Manbitna timetable grid island (feature 003 US4 T084; research R10). Loaded on the timetable editor page
   only. It makes the week grid the editor on a wide screen: drag a block to another time or day, drag its bottom
   edge to resize, or focus it and press an arrow key (Shift+Up/Down resizes). Times snap to 5 minutes. Each
   gesture posts the same form the slot's page posts (revision, weekday, start_time, end_time) and the server's
   answer, a clash included, replaces the grid; a clash comes back with a toast header and the block returns to
   its place. This file holds no timetable rule: the server decides everything. No words of its own: the wrapper's
   data attributes carry them. Without JavaScript, or on a phone, the day-by-day list is the editor. */
(() => {
  const STEP = 5;
  let wrap, savedGrid, drag, busy, timer, quiet, observer;
  const $ = (s, r = document) => r.querySelector(s);
  const pad = (n) => String(n).padStart(2, "0");
  const fmt = (m) => pad(Math.floor(m / 60)) + ":" + pad(m % 60);
  const mins = (t) => +t.slice(0, 2) * 60 + +t.slice(3);
  const dig = (s) => (wrap.dataset.digits === "arab" ? s.replace(/\d/g, (d) => "٠١٢٣٤٥٦٧٨٩"[d]) : s);
  const cols = () => [...wrap.querySelectorAll(".wg-col")];
  const bounds = () => {
    const g = $(".wg", wrap);
    return [+g.dataset.from * 60, (+g.dataset.from + +g.dataset.hours) * 60];
  };

  const place = (el, s, e) => {
    el.className =
      el.className.replace(/\bwg-(h|m|lh|lm)\d+\b/g, "").replace(/\s+/g, " ").trim() +
      ` wg-h${Math.floor(s / 60)} wg-m${(s % 60) / 5} wg-lh${Math.floor((e - s) / 60)} wg-lm${((e - s) % 60) / 5}`;
    el.dataset.start = fmt(s);
    el.dataset.end = fmt(e);
    const t = $(".wg-time", el);
    if (t) {
      const start = document.createElement("span"), end = document.createElement("span");
      start.textContent = dig(fmt(s));
      end.textContent = dig(fmt(e));
      t.replaceChildren(start, "–", end);
    }
  };

  const say = (el, kind) => {
    const l = $(".wg-live", wrap);
    if (l) l.textContent = wrap.dataset[kind] + " " + dig(el.dataset.start + "–" + el.dataset.end);
  };

  const send = async (el) => {
    clearTimeout(timer);
    const id = el.dataset.slot;
    busy = true;
    try {
      const r = await fetch(wrap.dataset.post + id, {
        method: "POST",
        credentials: "same-origin",
        headers: { "HX-Request": "true" },
        body: new URLSearchParams({
          revision: el.dataset.revision,
          weekday: el.dataset.weekday,
          start_time: el.dataset.start,
          end_time: el.dataset.end,
        }),
      });
      const toast = r.headers.get("HX-Trigger");
      if (!r.ok) {
        if (!toast || ![503, 504].includes(r.status)) return location.reload();
        wrap.replaceWith(savedGrid);
        init();
        window.mbToast?.(JSON.parse(toast).toast);
        $(`[data-slot="${id}"]`, wrap)?.focus();
        return;
      }
      wrap.outerHTML = await r.text();
      init();
      if (toast) window.mbToast?.(JSON.parse(toast).toast);
    } catch (_) {
      return location.reload();
    } finally {
      busy = false;
    }
    $(`[data-slot="${id}"]`, wrap)?.focus();
  };

  const init = () => {
    observer?.disconnect();
    wrap = $('[data-island="timetable-grid"]');
    if (!wrap) return;
    savedGrid = wrap.cloneNode(true);
    const size = () => wrap.toggleAttribute("data-ready", matchMedia("(min-width: 900px)").matches && cols().every(c => c.offsetParent));
    size();
    if (window.ResizeObserver) {
      observer = new ResizeObserver(size);
      observer.observe(wrap);
    }
  };

  const target = (e) => {
    const el = e.target.closest?.(".wg-slot[data-slot]");
    return el && el.parentElement?.matches(".wg-col") && wrap?.hasAttribute("data-ready") && wrap.contains(el) && !busy ? el : null;
  };

  document.addEventListener("pointerdown", (e) => {
    const el = target(e);
    if (!el || e.button) return;
    drag = {
      el, x: e.clientX, y: e.clientY, s: mins(el.dataset.start), e: mins(el.dataset.end),
      grip: !!e.target.closest(".wg-grip"),
      row: $(".wg-col", wrap).offsetHeight / (+$(".wg", wrap).dataset.hours * 12),
    };
  });

  document.addEventListener("pointermove", (e) => {
    if (!drag || (!drag.moved && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5)) return;
    drag.moved = true;
    drag.el.dataset.dragging = "";
    const d = Math.round((e.clientY - drag.y) / drag.row) * STEP;
    const [lo, hi] = bounds();
    let s = drag.s, en = drag.e;
    if (drag.grip) en = Math.min(hi, Math.max(s + STEP, en + d));
    else {
      s = Math.min(hi - (en - s), Math.max(lo, s + d));
      en = s + drag.e - drag.s;
      const col = cols().find((c) => e.clientX >= c.getBoundingClientRect().left && e.clientX < c.getBoundingClientRect().right);
      if (col && col !== drag.el.parentNode) {
        col.append(drag.el);
        drag.el.dataset.weekday = col.dataset.weekday;
      }
    }
    place(drag.el, s, en);
  });

  document.addEventListener("pointerup", () => {
    const d = drag;
    drag = null;
    if (!d?.moved) return;
    delete d.el.dataset.dragging;
    quiet = true;
    setTimeout(() => (quiet = false));
    say(d.el, d.grip ? "resized" : "moved");
    send(d.el);
  });

  // A drag must not follow the block's link when the pointer is released.
  document.addEventListener("click", (e) => quiet && e.preventDefault(), true);

  document.addEventListener("keydown", (e) => {
    const el = target(e);
    if (!el || !e.key.startsWith("Arrow") || e.altKey || e.ctrlKey || e.metaKey) return;
    let s = mins(el.dataset.start), en = mins(el.dataset.end);
    const [lo, hi] = bounds();
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      const d = (e.key === "ArrowUp" ? -1 : 1) * STEP;
      if (e.shiftKey) en = Math.min(hi, Math.max(s + STEP, en + d));
      else if (s + d >= lo && en + d <= hi) [s, en] = [s + d, en + d];
      place(el, s, en);
    } else {
      const all = cols();
      const i = all.indexOf(el.parentNode);
      const rtl = getComputedStyle(wrap).direction === "rtl";
      const next = all[i + (e.key === "ArrowRight" ? 1 : -1) * (rtl ? -1 : 1)];
      if (e.shiftKey || !next) return;
      next.append(el);
      el.dataset.weekday = next.dataset.weekday;
    }
    e.preventDefault();
    el.focus();
    say(el, e.shiftKey ? "resized" : "moved");
    clearTimeout(timer);
    timer = setTimeout(() => send(el), 600);
  });

  init();
})();
