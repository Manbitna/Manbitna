/* 066: the office's week. A mouse or the arrow keys move a lesson (`data-move` is the address of its `blocks`);
   the server says where it may go and its page confirms. Dragging an empty place asks for a new lesson there. Touch only scrolls. Also the search of the lists. */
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
  const lesson = (e) => (form() && !e.target.closest?.(".wg-cluster") ? e.target.closest?.(".wg-lesson[data-move]") : null);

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
    for (const other of $$(".wg-col .wg-lesson:not(.wg-cluster)")) {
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

  // A started lesson stays where it is: say so instead of doing nothing.
  let k;
  document.addEventListener("pointerdown", (e) => {
    const el = form()?.dataset.locked && !lesson(e) && !e.target.closest(".wg-cluster") && e.target.closest(".wg-lesson");
    k = el && !el.matches("[data-cancelled]") && !e.button && e.pointerType !== "touch" ? e : null;
  });
  document.addEventListener("pointermove", (e) => {
    if (!k || !e.buttons || Math.hypot(e.clientX - k.clientX, e.clientY - k.clientY) < 5) return;
    k = null;
    quiet = true;
    addEventListener("pointerup", () => setTimeout(() => (quiet = false)), { once: true });
    $("#wg-live").textContent = form().dataset.locked;
    window.mbToast?.(form().dataset.locked);
  });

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

  // A new lesson (FR-026): a press on an empty place, or a drag over it. The server fills in the rest.
  let n;
  const forget = () => {
    n?.mark?.remove();
    n = null;
  };
  const minute = (y) => n.lo + Math.max(0, Math.floor((y - n.box.top) / n.ppm / 15) * 15);
  document.addEventListener("pointerdown", (e) => {
    const col = form()?.dataset.add && !e.target.closest("a, button, .wg-cluster") && e.target.closest(".wg-col[data-date]");
    if (!col || e.button || e.pointerType === "touch") return;
    const wrap = col.closest("[data-from-minute]"), box = col.getBoundingClientRect();
    n = { col, box, lo: +wrap.dataset.fromMinute, ppm: box.height / wrap.dataset.minutes, y: e.clientY };
    n.s = n.e = minute(e.clientY);
    e.preventDefault();
  });
  document.addEventListener("pointermove", (e) => {
    if (!n || (!n.mark && Math.abs(e.clientY - n.y) < 5)) return;
    if (!n.mark) n.col.append((n.mark = Object.assign(document.createElement("div"), { className: "wg-busy" })));
    n.mark.dataset.warn = "";
    n.e = minute(e.clientY);
    n.mark.style.insetBlockStart = (Math.min(n.s, n.e) - n.lo) * n.ppm + "px";
    n.mark.style.blockSize = (Math.abs(n.e - n.s) + 15) * n.ppm + "px";
  });
  document.addEventListener("pointerup", () => {
    if (!n) return;
    const from = Math.min(n.s, n.e), to = n.mark ? "&end=" + hm(Math.max(n.s, n.e) + 15) : "";
    location.assign(`${form().dataset.add}&date=${n.col.dataset.date}&start=${hm(from)}${to}`);
    forget();
  });
  document.addEventListener("pointercancel", forget);

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && n) return forget();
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
