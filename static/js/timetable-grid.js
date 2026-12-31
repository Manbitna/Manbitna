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
/* 064: the office's week. A mouse or the arrow keys move a lesson (`data-move` is the address of its `blocks`);
   the server says where it may go and its page confirms. Touch only scrolls. Also the search of the lists. */
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const mins = (t) => +t.slice(0, 2) * 60 + +t.slice(3);
  const hm = (m) => [m / 60, m % 60].map((n) => String(n | 0).padStart(2, "0")).join(":");
  const fold = (s) =>
    s.normalize("NFKD").replace(/[\u0300-\u036f\u064b-\u065f\u0670\u0640]/g, "")
      .replace(/ٱ/g, "ا").replace(/ة/g, "ه").replace(/ى/g, "ي").toLowerCase();

  document.addEventListener("input", (e) => {
    const box = e.target.closest?.("[data-find]");
    if (!box) return;
    const dialog = box.closest("dialog"), q = fold(box.value.trim());
    let any = false;
    for (const part of $$("[data-part]", dialog)) {
      let shown = false;
      for (const li of $$("[data-q]", part)) {
        li.hidden = !fold(li.dataset.q).includes(q);
        shown ||= !li.hidden;
      }
      part.hidden = !shown;
      any ||= shown;
    }
    $("[data-find-none]", dialog).hidden = any;
  });

  let m, quiet;
  const form = () => $("#wg-move");
  const digits = (s) => (form().dataset.digits === "arab" ? s.replace(/\d/g, (d) => "٠١٢٣٤٥٦٧٨٩"[d]) : s);
  const lesson = (e) => (form() ? e.target.closest?.(".wg-lesson[data-move]") : null);

  const start = (el) => {
    const s = mins(el.dataset.start), e = mins(el.dataset.end), col = el.parentNode;
    const lo = +el.closest("[data-from-minute]").dataset.fromMinute;
    const ppm = el.offsetHeight / (e - s);
    const mine = (m = { el, col, home: col, s, e, s0: s, e0: e, lo, ppm, hi: lo + Math.round(col.offsetHeight / ppm), blocks: [] });
    fetch(el.dataset.move, { credentials: "same-origin" })
      .then((r) => r.json())
      .then((j) => {
        if (m !== mine) return;
        m.blocks = j.blocks;
        paint();
      })
      .catch(() => {});
  };

  // Moving a node takes the focus from it.
  const put = (el, col) => {
    if (el.parentNode === col) return;
    const held = document.activeElement === el;
    col.append(el);
    if (held) el.focus();
  };

  const paint = () => {
    const known = new Set(m.blocks.map((b) => b.sessionId));
    for (const other of $$(".wg-col .wg-lesson")) {
      if (other === m.el) continue;
      other.toggleAttribute("data-red", m.blocks.some((b) => b.sessionId === other.dataset.lesson && b.severity === "block" && !b.swap));
      other.toggleAttribute("data-faded", !known.has(other.dataset.lesson));
    }
    for (const b of m.blocks) {
      const col = !b.sessionId && $(`.wg-col[data-date="${b.date}"]`);
      // Only the hours shown: a teacher's day outside their times starts at midnight.
      const from = Math.max(mins(b.start), m.lo), to = Math.min(mins(b.end), m.hi);
      if (!col || from >= to) continue;
      const mark = document.createElement("div");
      mark.className = "wg-busy";
      if (b.severity !== "block") mark.dataset.warn = "";
      mark.style.insetBlockStart = (from - m.lo) * m.ppm + "px";
      mark.style.blockSize = (to - from) * m.ppm + "px";
      col.append(mark);
    }
    if (m.moved) show();
  };

  // What dropping here does: exchange, be refused, or move (perhaps with a warning).
  const verdict = () => {
    const at = m.blocks.filter((b) => b.date === m.col.dataset.date && m.s < mins(b.end) && m.e > mins(b.start));
    const swap = !m.grip && at.find((b) => b.swap && mins(b.start) === m.s);
    const no = !swap && at.find((b) => b.severity === "block");
    return { swap, no, text: swap ? form().dataset.swap : no ? no.text : at[0]?.text || form().dataset.fits };
  };

  const show = () => {
    const { el } = m;
    put(el, m.col);
    Object.assign(el.style, { insetBlockStart: (m.s - m.lo) * m.ppm + "px", blockSize: (m.e - m.s) * m.ppm + "px", insetInline: "1px", inlineSize: "auto", zIndex: 3 });
    const words = digits(`${hm(m.s)}–${hm(m.e)}`) + " " + verdict().text;
    let tip = $(".wg-tip");
    if (!tip) document.body.append((tip = Object.assign(document.createElement("div"), { className: "wg-tip" })));
    tip.textContent = words;
    const box = el.getBoundingClientRect();
    tip.style.top = Math.max(0, box.top - tip.offsetHeight - 4) + "px";
    tip.style.left = Math.min(box.left, innerWidth - tip.offsetWidth) + "px";
    $("#wg-live").textContent = words;
  };

  const clear = () => {
    if (!m) return;
    put(m.el, m.home);
    m.el.style.cssText = "";
    delete m.el.dataset.dragging;
    for (const n of $$(".wg-busy, .wg-tip")) n.remove();
    for (const n of $$("[data-red], [data-faded]")) {
      n.removeAttribute("data-red");
      n.removeAttribute("data-faded");
    }
    m = null;
  };

  const drop = () => {
    if (m.s === m.s0 && m.e === m.e0 && m.col === m.home) return clear();
    const v = verdict(), f = form();
    if (v.no) {
      $("#wg-live").textContent = v.text;
      window.mbToast?.(v.text);
      return clear();
    }
    const { sessionId, place, swap } = f.elements;
    sessionId.value = m.el.dataset.lesson;
    place.value = `${m.col.dataset.date}|${hm(m.s)}|${hm(m.e)}`;
    swap.value = v.swap ? v.swap.sessionId : "";
    place.disabled = !!v.swap;
    swap.disabled = !v.swap;
    f.requestSubmit();
  };

  document.addEventListener("pointerdown", (e) => {
    const el = lesson(e);
    if (!el || e.button || e.pointerType === "touch") return;
    clear();
    start(el);
    Object.assign(m, { x: e.clientX, y: e.clientY, pressed: true, grip: !!e.target.closest(".wg-grip") });
  });

  document.addEventListener("pointermove", (e) => {
    if (!m?.pressed || (!m.moved && Math.hypot(e.clientX - m.x, e.clientY - m.y) < 5)) return;
    m.moved = true;
    m.el.dataset.dragging = "";
    // By quarter hours, inside the hours shown.
    const step = Math.round((e.clientY - m.y) / m.ppm / 15) * 15, long = m.e0 - m.s0;
    if (m.grip) m.e = Math.min(m.hi, Math.max(m.s + 15, m.e0 + step));
    else {
      m.s = Math.min(m.hi - long, Math.max(m.lo, m.s0 + step));
      m.e = m.s + long;
      m.col = $$(".wg-col[data-date]").find((c) => {
        const r = c.getBoundingClientRect();
        return r.width && e.clientX >= r.left && e.clientX < r.right;
      }) || m.col;
    }
    show();
  });

  document.addEventListener("pointerup", () => {
    if (!m?.pressed) return;
    m.pressed = false;
    if (!m.moved) return clear();
    quiet = true;
    setTimeout(() => (quiet = false));
    drop();
  });
  document.addEventListener("pointercancel", clear);
  // Releasing a drag must not follow the lesson's link.
  document.addEventListener("click", (e) => quiet && e.preventDefault(), true);
  document.addEventListener("dragstart", (e) => lesson(e) && e.preventDefault());

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && m) return clear();
    const el = lesson(e);
    if (!el || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === "Enter" && m?.el === el && m.moved) {
      e.preventDefault();
      return drop();
    }
    if (!e.key.startsWith("Arrow")) return;
    e.preventDefault();
    if (m?.el !== el) {
      clear();
      start(el);
    }
    const down = e.key === "ArrowUp" ? -15 : e.key === "ArrowDown" ? 15 : 0;
    if (down) {
      m.grip = e.shiftKey;
      if (m.grip) m.e = Math.min(m.hi, Math.max(m.s + 15, m.e + down));
      else if (m.s + down >= m.lo && m.e + down <= m.hi) [m.s, m.e] = [m.s + down, m.e + down];
    } else {
      const cols = $$(".wg-col[data-date]").filter((c) => c.offsetWidth);
      const way = (e.key === "ArrowRight" ? 1 : -1) * (getComputedStyle(el).direction === "rtl" ? -1 : 1);
      m.col = cols[cols.indexOf(m.col) + way] || m.col;
    }
    m.moved = true;
    show();
  });
})();
