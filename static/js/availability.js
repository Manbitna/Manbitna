/* The week of a teacher's free times (048 FR-009–FR-012). Drawn over the availability form's own rows
   (win-{i}_day/_from/_to): every change is written back to them, so saving, the server's checks and the
   typed times stay as they are. Without JavaScript the rows are the editor. No words of its own: the
   form's data attributes and the rows' day choices carry them. */
(() => {
  const form = document.querySelector("form[data-week]");
  if (!form) return;
  const box = form.querySelector("[data-week-rows]");
  const list = box.querySelector("ul");
  const blank = list.querySelector("li").cloneNode(true);
  const days = [...blank.querySelectorAll("option")].filter((o) => o.value).map((o) => [o.value, o.text]);
  const lang = document.documentElement.lang || "ar";
  // 2023-01-01 is a Sunday; weekday 7 is Sunday.
  const narrow = (d) => new Intl.DateTimeFormat(lang, { weekday: "narrow" }).format(new Date(2023, 0, 1 + (d % 7)));
  const STEP = 30, MAX = 40, SPARE = 3;
  const pad = (n) => String(n).padStart(2, "0");
  const hhmm = (m) => pad(Math.floor(m / 60)) + ":" + pad(m % 60);
  const dig = (s) => (form.dataset.digits === "arab" ? s.replace(/\d/g, (d) => "٠١٢٣٤٥٦٧٨٩"[d]) : s);
  const mins = (t) => +t.slice(0, 2) * 60 + +t.slice(3, 5);
  const el = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls, textContent: text || "" });
  const button = (cls, text) => Object.assign(el("button", cls, text), { type: "button" });

  const read = () =>
    [...list.children]
      .map((li) => ({ day: li.querySelector("select").value, from: li.querySelector("[name$=_from]").value, to: li.querySelector("[name$=_to]").value }))
      .filter((w) => w.day && w.from && w.to && w.from < w.to)
      .map((w) => ({ day: w.day, s: mins(w.from), e: mins(w.to) }));
  const key = (all) => all.map((w) => `${w.day}:${w.s}-${w.e}`).sort().join();

  // Overlapping or touching times of one day are one.
  const merge = (all) => {
    const out = [];
    for (const w of all.slice().sort((a, b) => a.day - b.day || a.s - b.s)) {
      const last = out[out.length - 1];
      if (last && last.day === w.day && w.s <= last.e) last.e = Math.max(last.e, w.e);
      else out.push({ ...w });
    }
    return out;
  };

  const write = () => {
    const rows = [...windows, ...Array.from({ length: SPARE }, () => null)].slice(0, MAX);
    list.replaceChildren(
      ...rows.map((w, i) => {
        const li = blank.cloneNode(true);
        for (const field of li.querySelectorAll("select, input")) {
          const part = field.name.slice(field.name.indexOf("_"));
          field.name = field.id = `win-${i}${part}`;
          field.value = !w ? "" : part === "_day" ? w.day : hhmm(part === "_from" ? w.s : w.e);
        }
        for (const label of li.querySelectorAll("label")) label.htmlFor = label.htmlFor.replace(/^win-\d+/, `win-${i}`);
        return li;
      }),
    );
  };

  let windows = read(), selected = null, copying = false, drag = null, timer = 0, press = null;
  const saved = key(windows);
  const initial = windows.map((w) => ({ ...w }));
  const week = el("div", "freeweek");
  const hint = el("p", "t-small", form.dataset.hint);
  box.before(hint, week);
  box.open = false;

  const range = () => [
    Math.min(7 * 60, ...windows.map((w) => Math.floor(w.s / 60) * 60)),
    Math.max(20 * 60, ...windows.map((w) => Math.ceil(w.e / 60) * 60)),
  ];
  let [lo, hi] = range();
  const same = (a, b) => Boolean(a && b && a.day === b.day && a.s === b.s && a.e === b.e);
  const label = (w) => `${days.find(([d]) => d === w.day)[1]} \u2066${dig(hhmm(w.s))}\u200e–\u200e${dig(hhmm(w.e))}\u2069`;

  const place = (block, w) => {
    block.style.top = `${((w.s - lo) / (hi - lo)) * 100}%`;
    block.style.height = `${((w.e - w.s) / (hi - lo)) * 100}%`;
    block.setAttribute("aria-label", label(w));
    block.title = label(w);
  };

  // Never called while dragging: replacing the column under a finger would let the page scroll.
  const draw = () => {
    [lo, hi] = range();
    const grid = el("div", "freeweek-grid");
    grid.append(el("span", "freeweek-day"));
    for (const [d, name] of days) {
      const head = el("span", "freeweek-day t-small");
      head.append(el("span", "freeweek-full", name), el("span", "freeweek-narrow", narrow(+d)));
      grid.append(head);
    }
    const hours = el("div", "freeweek-hours t-caption");
    for (let m = lo; m < hi; m += 60) hours.append(el("span", "", dig(hhmm(m))));
    grid.append(hours);
    for (const [d] of days) {
      const col = el("div", "freeweek-col");
      col.dataset.day = d;
      col.style.height = `calc(var(--week-h) * ${(hi - lo) / 60})`;
      for (const w of windows) {
        if (w.day !== d) continue;
        const block = button("freeweek-block");
        place(block, w);
        block.setAttribute("aria-pressed", String(same(w, selected)));
        block.addEventListener("click", () => { selected = w; copying = false; draw(); });
        if (same(w, selected)) {
          for (const edge of ["s", "e"]) {
            const handle = el("span", "freeweek-handle");
            handle.dataset.edge = edge;
            handle.addEventListener("pointerdown", (e) => {
              e.preventDefault();
              e.stopPropagation();
              drag = { w, edge, anchor: edge === "s" ? w.e : w.s, col: d, block };
            });
            block.append(handle);
          }
        }
        col.append(block);
      }
      col.addEventListener("pointerdown", (e) => {
        if (e.target !== col || e.button) return;
        const at = Math.floor(minutesAt(d, e.clientY) / STEP) * STEP;
        const start = () => {
          const w = { day: d, s: at, e: Math.min(at + 60, hi) };
          const block = button("freeweek-block");
          block.setAttribute("aria-pressed", "true");
          place(block, w);
          col.append(block);
          drag = { w, edge: "new", anchor: at, col: d, block };
        };
        press = { x: e.clientX, y: e.clientY };
        // A finger scrolls the page unless it is held first.
        if (e.pointerType === "touch") timer = setTimeout(start, 350);
        else { e.preventDefault(); start(); }
      });
      // Once drawing, the finger no longer scrolls.
      col.addEventListener("touchmove", (e) => { if (drag) e.preventDefault(); }, { passive: false });
      grid.append(col);
    }
    week.replaceChildren(grid);
    if (selected) week.append(panel());
    const dirty = key(windows) !== saved;
    form.querySelector("[data-week-dirty]").hidden = !dirty;
    form.querySelector("[data-week-discard]").hidden = !dirty;
  };

  const minutesAt = (day, y) => {
    const r = week.querySelector(`.freeweek-col[data-day="${day}"]`).getBoundingClientRect();
    return Math.max(lo, Math.min(hi, lo + ((y - r.top) / r.height) * (hi - lo)));
  };

  const commit = () => { windows = merge(windows).slice(0, MAX); selected = windows.find((w) => selected && w.day === selected.day && w.s <= selected.s && w.e >= selected.e) || null; write(); draw(); };

  const panel = () => {
    const bar = el("div", "freeweek-bar");
    const copy = button("btn", form.dataset.copy);
    copy.dataset.variant = "secondary";
    copy.setAttribute("aria-expanded", String(copying));
    copy.addEventListener("click", () => { copying = !copying; draw(); });
    const remove = button("btn", form.dataset.delete);
    remove.dataset.variant = "danger";
    remove.addEventListener("click", () => { windows = windows.filter((w) => !same(w, selected)); selected = null; commit(); });
    bar.append(el("strong", "t-body", label(selected)), copy, remove);
    if (copying) {
      for (const [d, name] of days.filter(([d]) => d !== selected.day)) {
        const to = button("btn", name);
        to.dataset.variant = "secondary";
        to.addEventListener("click", () => { windows.push({ day: d, s: selected.s, e: selected.e }); commit(); });
        bar.append(to);
      }
    }
    return bar;
  };

  document.addEventListener("pointermove", (e) => {
    if (!drag) {
      if (press && Math.hypot(e.clientX - press.x, e.clientY - press.y) > 8) clearTimeout(timer);
      return;
    }
    const at = Math.round(minutesAt(drag.col, e.clientY) / STEP) * STEP;
    const { w, anchor, edge } = drag;
    if (edge === "s") w.s = Math.min(at, anchor - STEP);
    else if (edge === "e") w.e = Math.max(at, anchor + STEP);
    else if (at !== anchor) {
      w.s = Math.min(at, anchor);
      w.e = Math.max(at, anchor, w.s + STEP);
    }
    place(drag.block, w);
  });
  const release = () => {
    clearTimeout(timer);
    press = null;
    if (!drag) return;
    const { w, edge } = drag;
    drag = null;
    if (edge === "new") windows.push(w);
    selected = w;
    commit();
  };
  document.addEventListener("pointerup", release);
  document.addEventListener("pointercancel", release);

  list.addEventListener("change", () => { windows = read(); selected = null; draw(); });
  form.querySelector("[data-week-discard]").addEventListener("click", () => {
    windows = initial.map((w) => ({ ...w }));
    selected = null;
    write();
    draw();
  });
  draw();
})();
