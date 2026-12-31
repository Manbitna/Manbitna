/* 064 mockup: one small engine drives every frame (web, Android, iPhone), so each frame can be clicked on from
   where it opens. Fictional demo school. The clash checks are real, on the data below; nothing is saved. */
const MIN = (t) => +t.slice(0, 2) * 60 + +t.slice(3), HM = (m) => String(m / 60 | 0).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0");
const DAYS = ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس"];
const GROUPS = [["الأولى أ", 0, 16], ["الأولى ب", 1, 16], ["الثانية أ", 0, 16], ["الثانية ب", 2, 16], ["الثالثة أ", 3, 14], ["العربية للمبتدئين", 0, 12], ["العربية المتقدمة", 4, 11], ["حلقة القرآن", 6, 13]].map(([n, t, c]) => ({ n, t, c }));
const W5 = [0, 1, 2, 3, 4];
const TEACH = [["أمينة بوزيد", "معلّمة العربية", W5, 8, 16], ["خالد بن صالح", "معلّم الصباح", W5, 8, 12.5], ["هند راشدي", "معلّمة الحساب", W5, 8, 13], ["سعيد قدّور", "معلّم العلوم", W5, 8, 13], ["نادية حمدي", "معلّمة اللغة العربية", [0, 2, 4], 13, 17], ["يوسف مراد", "معلّم التربية البدنية", [1, 3], 8, 12], ["رشيد زيتوني", "معلّم حلقة القرآن", [1, 3], 13, 16.5], ["رشيدة العمراني", "معلّمة بديلة", W5, 8, 12]].map(([n, k, d, a, b]) => ({ n, k, d, a: a * 60, b: b * 60 }));
const ROOMS = ["غرفة 1", "غرفة 2", "غرفة 3", "غرفة 4", "غرفة 5", "المكتبة"];
const TABS = ["الأسبوع", "الأنشطة", "العطل والإغلاق", "النسخ والمسوّدات"];
const TIMES = ["08:00", "09:15", "10:30", "13:30", "14:45"].map(MIN);
const BASE = [];
[[0, 0, W5, 0], [1, 0, W5, 1], [2, 1, W5, 2], [3, 1, W5, 3], [4, 2, W5, 4], [5, 3, [0, 2, 4], 5], [6, 4, [0, 2, 4], 5], [7, 3, [1, 3], 4]]
  .forEach(([g, p, ds, r]) => ds.forEach((d) => BASE.push({ id: `g${g}d${d}`, g, d, s: TIMES[p], e: TIMES[p] + 60, t: GROUPS[g].t, r })));

/* A larger school, for the frames about crowded hours and long lists. */
const bigSchool = () => {
  [["ليلى مباركي", "معلّمة العربية"], ["كريم بلقاسم", "معلّم الحساب"], ["سامية عيادي", "معلّمة الفرنسية"], ["طارق منصوري", "معلّم العلوم"], ["نوال شريف", "معلّمة التربية الإسلامية"], ["عمر بن علي", "معلّم العربية"], ["هاجر سليماني", "معلّمة الإنجليزية"]].forEach(([n, k]) => TEACH.push({ n, k, d: W5, a: 480, b: 960 }));
  ROOMS.push("غرفة 6", "غرفة 7", "غرفة 8", "غرفة 9", "غرفة 10", "القاعة الكبرى");
  [["الرابعة أ", 8], ["الرابعة ب", 9], ["الخامسة أ", 10], ["الخامسة ب", 11], ["السادسة أ", 12], ["السادسة ب", 13]].forEach(([n, t], i) => {
    const g = GROUPS.push({ n, t, c: 15 }) - 1;
    W5.forEach((d) => (i === 5 ? [[510, 600]] : [[480, 540], [555, 615]].slice(0, i < 3 ? 2 : 1)).forEach(([s, e], j) => BASE.push({ id: `g${g}d${d}${j ? "b" : ""}`, g, d, s, e, t, r: 6 + i })));
  });
};
/* Search forgives what people do not type: hamza, taa marbuta, alef maqsura, vowels. */
const norm = (t) => t.replace(/[\u064B-\u0652\u0640]/g, "").replace(/[أإآ]/g, "ا").replace(/ة/g, "ه").replace(/ى/g, "ي").toLowerCase().trim();

const I = (n, c = "icon icon-md") => `<svg class="${c}" aria-hidden="true"${/arrow|chevron-(l|r)/.test(n) ? ' data-mirror="true"' : ""}><use href="#i-${n}"/></svg>`;
const span = (s, e) => `<bdi dir="ltr">${HM(s)}–${HM(e)}</bdi>`;
const date = (w, d) => { const x = new Date(Date.UTC(2027, 0, 10 + w * 7 + d)); return `${DAYS[d]} ${x.getUTCDate()} ${["جانفي", "فيفري", "مارس"][x.getUTCMonth()]}`; };

function boot(root, cfg) {
  if (cfg.big) bigSchool();
  const phone = cfg.os === "and" || cfg.os === "ios";
  const S = { week: 0, by: "all", step: "", scope: "once", notify: true, changes: [], prep: null, day: 2, toast: "", hl: [], n: 0, wide: 0 };
  const live = () => S.changes.filter((c) => !c.draft || S.prep);
  /* The week as people will see it: the usual week, then every change that touches it. */
  const week = (w = S.week) => {
    const m = new Map(BASE.map((l) => [l.id, { ...l }]));
    for (const c of live()) if (c.draft || (c.scope === "once" ? c.week === w : c.week <= w))
      for (const i of c.items) {
        const was = m.get(i.id);
        if (!i.to) { if (c.scope === "once" && !c.draft) m.set(i.id, { ...was, off: true, c }); else m.delete(i.id); }
        else m.set(i.id, { ...was, ...i.to, id: i.id, was: was && c.scope === "once" ? was : null, c });
      }
    return [...m.values()].sort((a, b) => a.s - b.s || a.g - b.g);
  };
  const on = (l) => !l.off, hit = (a, d, s, e) => a.d === d && a.s < e && s < a.e;
  const avail = (t, d, s, e) => TEACH[t].d.includes(d) && TEACH[t].a <= s && e <= TEACH[t].b;
  /* Can lesson `l` be at (d, s, e)? The room never blocks: a free one is taken and said. */
  const fit = (l, d, s, e, skip = []) => {
    const at = week().filter((x) => on(x) && x.id !== l.id && !skip.includes(x.id) && hit(x, d, s, e));
    const g = at.find((x) => x.g === l.g), t = at.find((x) => x.t === l.t);
    const inRoom = l.fixR && at.find((x) => x.r === l.r);
    if (g) return { ok: false, by: g, why: `${GROUPS[l.g].n}: لديها حصة` };
    if (t) return { ok: false, by: t, why: `${TEACH[l.t].n} مع ${GROUPS[t.g].n}` };
    if (inRoom) return { ok: false, by: inRoom, why: `${ROOMS[l.r]}: فيها ${GROUPS[inRoom.g].n}` };
    const taken = at.map((x) => x.r), r = taken.includes(l.r) ? ROOMS.findIndex((_, i) => !taken.includes(i)) : l.r;
    if (r < 0) return { ok: false, why: "كل الغرف مشغولة" };
    return { ok: true, r, note: r !== l.r ? `في ${ROOMS[r]}` : "", warn: [closed(s, e) ? "خارج أوقات الحصص" : "", avail(l.t, d, s, e) ? "" : `خارج أوقات ${TEACH[l.t].n}`].filter(Boolean).join("، ") };
  };
  const swap = (l, f) => { const o = f.by; return o && !l.isNew && !(o.g === l.g && o.t === l.t) && fit(l, o.d, o.s, o.s + l.e - l.s, [o.id]).ok && fit(o, l.d, l.s, l.s + o.e - o.s, [l.id]).ok ? o : null; };
  const conflicts = () => { const w = week().filter(on); return w.some((a, i) => w.some((b, j) => j > i && hit(b, a.d, a.s, a.e) && (a.g === b.g || a.t === b.t || a.r === b.r))); };
  const L = () => S.fresh || week().find((l) => l.id === S.id);
  const name = (l) => `<bdi>${GROUPS[l.g].n}</bdi>`;
  const facts = (l) => `${DAYS[l.d]} ${span(l.s, l.e)} · ${TEACH[l.t].n} · ${ROOMS[l.r]}`;
  /* The school's hours are the rows. A lesson that starts inside an hour sits in its row, with its own time written. */
  const periods = () => { const h = live().filter((c) => c.kind === "hours").pop(); return h ? h.hrs.map((x) => [x.a, x.b]) : TIMES.map((t) => [t, t + 60]); };
  /* More than a quarter of an hour outside the school's lesson hours. */
  const closed = (s, e) => e - s - periods().reduce((n, [a, b]) => n + Math.max(0, Math.min(e, b) - Math.max(s, a)), 0) > 15;
  const rowOf = (l) => (periods().find(([a, b]) => a <= l.s && l.s < b) || [l.s])[0];
  const rows = () => { const p = periods(), m = new Map(p); week().forEach((l) => { const k = rowOf(l); if (!m.has(k)) m.set(k, l.e); }); return [...m].sort((a, b) => a[0] - b[0]); };
  const odd = (l) => !rows().some(([a, b]) => a === l.s && b === l.e);
  const context = () => { const [k, i] = S.by.split(":"); return k === "all" ? {} : { [k]: +i }; };

  /* ---- words of a change ---- */
  const title = { move: "نقل", swap: "تبديل حصتين", teacher: "تغيير المعلّم", room: "تغيير الغرفة", cancel: "إلغاء", add: "حصة جديدة", hours: "أوقات الحصص", size: "تغيير مدة" };
  const say = (c) => {
    const a = c.from[0], b = c.items[0].to, g = GROUPS[(a || b).g].n;
    if (c.kind === "cancel") return `إلغاء حصة ${g}، ${DAYS[a.d]} ${span(a.s, a.e)}`;
    if (c.kind === "add") return `حصة جديدة لـ${g}، ${DAYS[b.d]} ${span(b.s, b.e)}`;
    if (c.kind === "teacher") return `${g}، ${DAYS[a.d]} ${span(a.s, a.e)}: ${TEACH[b.t].n} بدل ${TEACH[a.t].n}`;
    if (c.kind === "room") return `${g}، ${DAYS[a.d]} ${span(a.s, a.e)}: ${ROOMS[b.r]} بدل ${ROOMS[a.r]}`;
    if (c.kind === "swap") return `تبديل ${g} (${DAYS[a.d]} ${span(a.s, a.e)}) مع ${GROUPS[c.from[1].g].n} (${DAYS[c.from[1].d]} ${span(c.from[1].s, c.from[1].e)})`;
    if (c.kind === "size") return `${g}، ${DAYS[a.d]}: ${span(b.s, b.e)} بدل ${span(a.s, a.e)}`;
    if (c.kind === "hours") return `أوقات الحصص:<br>${c.hrs.filter((h) => h.a !== h.s || h.b !== h.e).map((h) => `${span(h.s, h.e)} تصبح ${span(h.a, h.b)}`).join("<br>")}`;
    return `نقل ${g} من ${DAYS[a.d]} ${span(a.s, a.e)} إلى ${DAYS[b.d]} ${span(b.s, b.e)}`;
  };
  const firstDay = (c) => Math.min(...[...c.from.map((x) => x?.d), ...c.items.map((i) => i.to?.d)].filter((x) => x != null));
  const propose = (kind, items) => {
    const from = items.map((i) => week().find((l) => l.id === i.id));
    S.ch = { kind, items, from, week: S.week, hrs: S.hrs }; S.scope = "once"; S.notify = true;
    if (S.prep) return commit();
    S.step = "confirm";
  };
  const commit = () => {
    const c = { ...S.ch, scope: S.prep ? "weekly" : S.scope, draft: !!S.prep, key: ++S.n };
    S.changes.push(c); S.hl = c.items.map((i) => i.id); S.last = c;
    const to = c.items[0].to; if (to) S.day = S.wide = to.d;
    S.toast = S.prep ? "حُفظ في الجدول الذي تُعدّه." : c.kind === "cancel" ? "أُلغيت الحصة." : c.kind === "add" ? "أُضيفت الحصة." : "تم التغيير.";
    S.step = ""; S.fresh = null; S.ch = null; S.sel = null;
  };

  const fresh = () => { const o = S.add; return { id: S.fresh?.id || `new${++S.n}`, isNew: true, g: o.g, t: o.t, r: o.r < 0 ? BASE.find((l) => l.g === o.g).r : o.r, fixR: o.r >= 0, d: o.d, s: o.s, e: o.e }; };

  /* ---- pieces ---- */
  const btn = (label, a, v = "secondary", icon = "") => `<button type="button" class="btn" data-variant="${v}" data-a="${a}">${icon ? I(icon) : ""}<span class="btn-label">${label}</span></button>`;
  const opt = (icon, label, hint, a, tone = "") => `<button type="button" class="ez-opt" data-a="${a}"${tone ? ` data-tone="${tone}"` : ""}><span class="ez-ic">${I(icon)}</span><span class="ez-tx"><b>${label}</b>${hint ? `<small>${hint}</small>` : ""}</span>${I("chevron-left", "icon icon-sm")}</button>`;
  const radio = (n, v, cur, label, hint) => `<label class="ez-when"><input class="radio-input" type="radio" name="${n}" value="${v}" data-a="${n}:${v}"${v === cur ? " checked" : ""}><span class="ez-tx"><b>${label}</b><small>${hint}</small></span></label>`;
  const box = (t, sub, body, foot = "") => `<div class="ez-scrim" data-a="close"><section class="ez-box" role="dialog" aria-modal="true" aria-labelledby="bx">${phone ? '<div class="sheet-handle"></div>' : ""}
    <header><div><h2 id="bx" tabindex="-1">${t.replace(/لـال/g, "لل")}</h2>${sub ? `<p>${sub}</p>` : ""}</div><button type="button" class="sheet-close" data-a="close" aria-label="إغلاق">${I("x", "icon icon-lg")}</button></header><div class="ez-body">${body}</div>${foot ? `<footer>${foot}</footer>` : ""}</section></div>`;
  const selectF = (label, id, opts, cur) => `<div class="field" data-kind="select"><label class="field-label" for="${id}">${label}</label><span class="field-wrap select-wrap"><select class="field-input" id="${id}" data-c="${id}">${opts.map(([v, t]) => `<option value="${v}"${String(v) === String(cur) ? " selected" : ""}>${t}</option>`).join("")}</select><span class="select-chevron" aria-hidden="true">${I("chevron-down")}</span></span></div>`;
  const pick = (id, label, opts, cur) => `<span class="field-wrap select-wrap"><select class="field-input" aria-label="${label}" data-c="${id}">${opts.map(([v, t]) => `<option value="${v}"${v === cur ? " selected" : ""}>${t}</option>`).join("")}</select><span class="select-chevron" aria-hidden="true">${I("chevron-down")}</span></span>`;
  const quarter = (from, to) => { const o = []; for (let m = from; m <= to; m += 15) o.push([m, HM(m)]); return o; };

  const finder = (label) => `<div class="ez-find"><div class="dv-search">${I("search")}<input type="search" data-find aria-label="${label}" placeholder="${label}" autocomplete="off" value="${S.q || ""}"></div><p class="ez-p" data-empty role="status" hidden>لا نتائج. جرّب كلمة أخرى.</p></div>`;
  const part = (h, xs) => xs.length ? `<section class="ez-part">${h ? `<h3>${h}</h3>` : ""}<div class="ez-list">${xs.join("")}</div></section>` : "";
  const item = (a, lead, t, hint, taken, also = "") => `<${taken ? "div" : `button type="button" data-a="${a}"`} class="ez-opt" data-q="${norm(`${t} ${also} ${hint.replace(/<[^>]*>/g, "")}`)}"${taken ? " data-taken" : ""}>${lead}<span class="ez-tx"><b>${t}</b>${hint ? `<small>${hint}</small>` : ""}</span>${taken ? `<span class="badge ez-taken">${taken}</span>` : I("chevron-left", "icon icon-sm")}</${taken ? "div" : "button"}>`;
  const find = () => { const q = norm(root.querySelector("[data-find]")?.value || ""); let n = 0; root.querySelectorAll?.(".ez-part").forEach((p) => { let k = 0; p.querySelectorAll("[data-q]").forEach((x) => { x.hidden = !q.split(/\s+/).every((w) => x.dataset.q.includes(w)); k += !x.hidden; }); p.hidden = !k; n += k; }); const e = root.querySelector("[data-empty]"); if (e) e.hidden = !!n; };

  const dialogs = {
    menu() {
      const l = L(), when = S.prep ? DAYS[l.d] : date(S.week, l.d);
      if (l.off) return box(`حصة ${name(l)}`, `${when} · ${span(l.s, l.e)}`, `<p class="ez-p">هذه الحصة ملغاة هذه المرة.</p>`, btn("إعادة الحصة", `undo:${l.c.key}`, "primary", "undo-2"));
      return box(`حصة ${name(l)}`, `${when} · ${span(l.s, l.e)} · ${TEACH[l.t].n} · ${ROOMS[l.r]}`, `<div class="ez-list">${opt("clock", "نقلها إلى وقت آخر", "نعرض لك الأوقات المناسبة", "move")}${opt("user", "تغيير المعلّم", `الآن: ${TEACH[l.t].n}`, "teacher")}${opt("house", "تغيير الغرفة", `الآن: ${ROOMS[l.r]}`, "room")}${opt("circle-x", "إلغاؤها", "", "cancel", "danger")}</div>${S.prep ? "" : `<p class="ez-links"><a href="#" data-a="none">فتح الحصة وسجل الحضور</a></p>`}`);
    },
    teacher() {
      const l = L(), busy = (i) => week().find((x) => on(x) && x.id !== l.id && x.t === i && hit(x, l.d, l.s, l.e));
      const ids = TEACH.map((_, i) => i).filter((i) => i !== l.t), free = ids.filter((i) => !busy(i) && avail(i, l.d, l.s, l.e)), out = ids.filter((i) => !busy(i) && !free.includes(i)), taken = ids.filter(busy);
      const face = (i) => `<span class="avatar" data-size="32" aria-hidden="true">${TEACH[i].n[0]}</span>`;
      return box("من سيدرّس هذه الحصة؟", `${name(l)} · ${DAYS[l.d]} ${span(l.s, l.e)}`, finder("ابحث عن معلّم أو مادة") + part("متفرّغون", free.map((i) => item(`setT:${i}`, face(i), TEACH[i].n, TEACH[i].k))) + part("خارج أوقات العمل المسجّلة", out.map((i) => item(`setT:${i}`, face(i), TEACH[i].n, TEACH[i].k))) + part("مشغولون في هذا الوقت", taken.map((i) => item("", face(i), TEACH[i].n, `مع ${GROUPS[busy(i).g].n} حتى ${HM(busy(i).e)}`, "مشغول", TEACH[i].k))));
    },
    room() {
      const l = L(), busy = (i) => week().find((x) => on(x) && x.id !== l.id && x.r === i && hit(x, l.d, l.s, l.e)), ids = ROOMS.map((_, i) => i).filter((i) => i !== l.r);
      const door = (c) => `<span class="ez-ic">${I(c)}</span>`;
      return box("في أي غرفة؟", `${name(l)} · ${DAYS[l.d]} ${span(l.s, l.e)}`, finder("ابحث عن غرفة") + part("فارغة في هذا الوقت", ids.filter((i) => !busy(i)).map((i) => item(`setR:${i}`, door("house"), ROOMS[i], ""))) + part("مشغولة في هذا الوقت", ids.filter(busy).map((i) => item("", door("lock"), ROOMS[i], `${GROUPS[busy(i).g].n} مع ${TEACH[busy(i).t].n} حتى ${HM(busy(i).e)}`, "مشغولة"))));
    },
    other() {
      const l = L(), o = S.other, now = !l.isNew && o.d === l.d && o.s === l.s, f = now ? { ok: false } : fit(l, o.d, o.s, o.s + l.e - l.s);
      return box("كتابة الوقت", `${name(l)} · مدة الحصة ${l.e - l.s} دقيقة`, `<div class="ez-2">${selectF("اليوم", "od", DAYS.map((d, i) => [i, d]), o.d)}${selectF("تبدأ في", "os", quarter(480, 960), o.s)}</div><p class="ez-say" data-ok="${f.ok && !f.warn}" role="status">${I(f.ok && !f.warn ? "circle-check" : "triangle-alert")}<span>${f.ok ? [f.warn || "الوقت مناسب للمجموعة والمعلّم", f.note].filter(Boolean).join(" · ") : now ? "هذا وقتها الآن. اختر وقتًا آخر." : `لا يناسب. ${f.why}`}</span></p>`, btn("رجوع", "move") + `<button type="button" class="btn" data-variant="primary" data-a="put:${o.d}:${o.s}"${f.ok ? "" : " disabled"}><span class="btn-label">متابعة</span></button>`);
    },
    confirm() {
      const c = S.ch, a = c.from[0], to = c.items[0].to, x = a || to, once = S.scope === "once";
      const line = (k, l, w = "") => `<div class="ez-ba"${w}><span>${k}</span><b>${facts(l)}</b></div>`;
      const body = c.kind === "swap" ? c.items.map((i, n) => line(GROUPS[c.from[n].g].n, { ...c.from[n], ...i.to }, ' data-new')).join("") : c.kind === "cancel" ? line("الحصة", a) : c.kind === "add" ? line("الحصة", to, " data-new") : line("كانت", a) + line("تصبح", { ...a, ...to }, " data-new");
      const gs = [...new Set(c.items.map((i, n) => (c.from[n] || i.to).g))], ts = [...new Set([...c.from.map((l) => l?.t), ...c.items.map((i) => i.to?.t)].filter((t) => t != null))];
      const d = firstDay(c), verb = c.kind === "cancel" ? "إلغاء" : c.kind === "add" ? "إضافة" : "تغيير";
      const assign = c.kind === "teacher" && !once ? `<p class="ez-p">تصبح ${GROUPS[a.g].n} من مجموعات ${TEACH[to.t].n}.</p>` : "";
      return box(c.kind === "swap" ? title.swap : c.kind === "add" ? `${c.extra ? "حصة استثنائية" : "حصة جديدة"} لـ${GROUPS[to.g].n}` : /move|size|cancel/.test(c.kind) ? `${title[c.kind]} حصة ${GROUPS[x.g].n}` : `${title[c.kind]} لـ${GROUPS[x.g].n}`, "", `${body}${c.warn ? `<p class="ez-say" data-ok="false">${I("triangle-alert")}<span>${c.warn}. يمكنك المتابعة.</span></p>` : ""}
        ${c.extra ? `<p class="ez-p">مرة واحدة، ${date(c.week, to.d)}. لا يتغيّر الجدول الأسبوعي.</p>` : `<fieldset class="ez-whens"><legend>متى؟</legend>${radio("scope", "once", S.scope, "هذه المرة فقط", `${date(c.week, a ? a.d : to.d)}، ثم يعود الجدول كما كان`)}${radio("scope", "weekly", S.scope, "كل أسبوع", `ابتداءً من ${date(c.week, d)}`)}</fieldset>`}${assign}
        <label class="check"><input class="check-input" type="checkbox" data-a="notify"${S.notify ? " checked" : ""}><span class="check-mark" aria-hidden="true">${I("check", "icon icon-sm")}</span><span class="check-label">إشعار أولياء أمور ${gs.map((g) => `${GROUPS[g].n} (${GROUPS[g].c} تلميذًا)`).join(" و")}</span></label>
        <p class="ez-p">يصل الإشعار دائمًا إلى ${ts.map((t) => TEACH[t].n).join(" و")}.</p>`,
        btn("رجوع", c.kind === "cancel" ? "menu" : c.back || "menu") + btn(c.extra ? "إضافة الحصة" : `${verb} ${once ? "هذه المرة فقط" : "كل أسبوع"}`, "commit", c.kind === "cancel" ? "danger-fill" : "primary"));
    },
    add() {
      const o = S.add, f = fit(fresh(), o.d, o.s, o.e), good = f.ok && !f.warn;
      return box(o.extra ? "إضافة حصة استثنائية" : "إضافة حصة", o.extra ? "مرة واحدة، ولا يتغيّر الجدول الأسبوعي" : "", `<div class="ez-2">${selectF("المجموعة", "ag", GROUPS.map((g, i) => [i, g.n]), o.g)}${selectF("المعلّم", "at", TEACH.map((t, i) => [i, t.n]), o.t)}</div><div class="ez-2">${selectF("اليوم", "ad", DAYS.map((d, i) => [i, S.prep ? d : date(S.week, i)]), o.d)}${selectF("الغرفة", "ar", [[-1, "أي غرفة فارغة"], ...ROOMS.map((x, i) => [i, x])], o.r)}</div><div class="ez-2">${selectF("من", "as", quarter(450, 1005), o.s)}${selectF("إلى", "ae", quarter(o.s + 15, 1020), o.e)}</div><p class="ez-say" data-ok="${good}" role="status">${I(good ? "circle-check" : "triangle-alert")}<span>${f.ok ? f.warn ? `${f.warn}. يمكنك المتابعة.` : "الوقت مناسب للمجموعة والمعلّم" : `لا يناسب. ${f.why}`}</span></p>`,
        btn("رجوع", "close") + `<button type="button" class="btn" data-variant="primary" data-a="addPut"${f.ok ? "" : " disabled"}><span class="btn-label">متابعة</span></button>`);
    },
    spot: () => `<div class="ez-scrim" data-a="close"><section class="ez-box ez-spot" role="dialog" aria-modal="true" aria-label="البحث والإجراءات"><div class="spotlight-field">${I("search")}<input type="text" data-spot role="combobox" aria-expanded="true" aria-controls="spot" aria-label="ابحث عن اسم أو اكتب إجراءً" placeholder="ابحث عن اسم أو اكتب إجراءً" autocomplete="off" maxlength="80" value="${S.sq || ""}"><button type="button" class="icon-btn" data-a="close" aria-label="إغلاق">${I("x")}</button></div><div class="spotlight-list" id="spot">${spotList()}</div><p class="spotlight-keys t-small" aria-hidden="true"><kbd>↑ ↓</kbd> تنقّل <kbd>Enter</kbd> فتح <kbd>Esc</kbd> إغلاق</p></section></div>`,
    prep: () => box("إعداد جدول جديد", "يبقى الجدول الحالي كما هو حتى تنشر الجديد.", `<fieldset class="ez-whens"><legend>ما الذي تحضّره؟</legend>${radio("pk", "short", S.pk || "short", "جدول لفترة محدودة", "رمضان، الامتحانات. يعود الجدول المعتاد بعدها")}${radio("pk", "term", S.pk || "short", "جدول جديد لبقية السنة", "يحلّ محلّ الجدول المعتاد")}</fieldset><div class="ez-2">${selectF("أول يوم", "p1", [[0, "الاثنين 8 فيفري 2027"]], 0)}${(S.pk || "short") === "short" ? selectF("آخر يوم", "p2", [[0, "الثلاثاء 9 مارس 2027"]], 0) : ""}</div><p class="ez-p">نبدأ بنسخة من جدولكم الحالي، فلا تُعيد إدخال شيء.</p>`, btn("رجوع", "close") + btn("بدء الإعداد", "prepGo", "primary")),
    hours() {
      const h = S.hs, bad = h.findIndex((x, i) => x.b <= x.a || (i && x.a < h[i - 1].b));
      return box("أوقات الحصص", "غيّر الأوقات هنا، فتتبعها كل الحصص في كل الأيام.", `<div class="ez-hours"><span></span><b>تبدأ في</b><b>تنتهي في</b>${h.map((x, i) => `<span>${span(x.s, x.e)}</span>${pick(`ha${i}`, `بداية ${HM(x.s)}`, quarter(480, 1020), x.a)}${pick(`hb${i}`, `نهاية ${HM(x.s)}`, quarter(480, 1080), x.b)}`).join("")}</div>${bad < 0 ? "" : `<p class="ez-say" data-ok="false" role="status">${I("triangle-alert")}<span>حصة ${HM(h[bad].a)} ${h[bad].b <= h[bad].a ? "تنتهي قبل أن تبدأ" : "تبدأ قبل نهاية الحصة التي قبلها"}.</span></p>`}`, btn("رجوع", "close") + `<button type="button" class="btn" data-variant="primary" data-a="hoursGo"${bad < 0 ? "" : " disabled"}><span class="btn-label">تغيير الأوقات</span></button>`);
    },
    review() {
      const cs = S.changes.filter((c) => c.draft), out = [...new Set(week().filter((l) => !avail(l.t, l.d, l.s, l.e)).map((l) => TEACH[l.t].n))];
      return box("مراجعة ونشر", S.prep.dates, `<h3>ما الذي تغيّر</h3><ul class="ez-hist">${cs.map((c) => `<li><span class="ez-tx"><b>${say(c)}</b></span>${btn("تراجع", `undo:${c.key}`, "quiet")}</li>`).join("") || "<li>لم تغيّر شيئًا بعد.</li>"}</ul><p class="ez-say" data-ok="true">${I("circle-check")}<span>لا تعارض بين المعلّمين أو الغرف أو المجموعات.</span></p>${out.length ? `<p class="ez-say" data-ok="false">${I("triangle-alert")}<span>حصص خارج الأوقات المسجّلة: ${out.join("، ")}. يمكنك النشر.</span></p>` : ""}<p class="ez-p">بعد النشر يراه المعلّمون وأولياء الأمور في جداولهم.</p>`, btn("متابعة الإعداد", "close") + btn("نشر الجدول", "publish", "primary"));
    },
  };

  const mark = (l) => l.off ? "ملغاة هذه المرة" : l.c && !l.c.draft && l.c.scope === "once" ? "هذه المرة فقط" : "";
  const seen = (l) => { const [k, i] = S.by.split(":"); return k === "all" || l[k] === +i; };
  const filter = () => `<label class="ez-by"><span>عرض جدول</span><span class="dv-sel"><select data-c="by"><option value="all">المدرسة كلها</option>${[["g", "مجموعة", GROUPS.map((g) => g.n)], ["t", "معلّم", TEACH.map((t) => t.n)], ["r", "غرفة", ROOMS]].map(([k, lab, xs]) => `<optgroup label="${lab}">${xs.map((x, i) => `<option value="${k}:${i}"${S.by === `${k}:${i}` ? " selected" : ""}>${x}</option>`).join("")}</optgroup>`).join("")}</select>${I("chevron-down")}</span></label>`;
  const history = () => { const cs = S.changes.filter((c) => !c.draft); return cs.length && !S.prep && S.step !== "move" ? `<section class="of-panel ez-h"><h2>آخر التغييرات</h2><ul class="ez-hist">${cs.slice().reverse().map((c) => `<li><span class="ez-tx"><b>${say(c)}</b><small>${c.scope === "once" ? `هذه المرة فقط، ${date(c.week, firstDay(c))}` : `كل أسبوع، ابتداءً من ${date(c.week, firstDay(c))}`} · نبيلة حداد، الآن</small></span>${btn("تراجع", `undo:${c.key}`, "secondary", "undo-2")}</li>`).join("")}</ul></section>` : ""; };
  const toast = () => S.toast && !cfg.view ? `<div class="toast-region ez-toast"><div class="toast" role="status"><span class="toast-text">${S.toast}</span>${S.last ? `<button type="button" class="toast-undo" data-a="undo:${S.last.key}">تراجع</button>` : ""}</div></div>` : "";
  const prepBar = () => S.prep ? `<div class="ez-bar"><span><b>${S.changes.filter((c) => c.draft).length ? `التغييرات: ${S.changes.filter((c) => c.draft).length}` : "لم تغيّر شيئًا بعد"}</b><small>لا يراها أحد قبل النشر</small></span>${btn("مراجعة ونشر", "review", "primary")}</div>` : "";

  /* ---- web ---- */
  const moveBar = (l) => `<div class="ez-move" role="status"><span>إلى أي وقت تنقل حصة <b>${name(l)}</b>؟ <small>${TEACH[l.t].n} · الآن ${DAYS[l.d]} ${span(l.s, l.e)}. اضغط على الوقت الجديد. الأخضر مناسب.</small></span>${btn("كتابة الوقت", "other", "secondary", "clock")}${btn("إلغاء النقل", "close")}</div>`;
  /* The week is a calendar, drawn to scale, and the whole day fits the window: from before the first lesson to after the last. */
  const scale = () => {
    const ls = week(), lo = Math.min(450, ...ls.map((l) => l.s)), hi = Math.max(1020, ...ls.map((l) => l.e));
    const H = Math.max(50, ((globalThis.innerHeight || 820) - (S.prep ? 366 : 262)) * 60 / (hi - lo));
    return { lo, hi, H, h: (hi - lo) * H / 60, at: (m) => (m - lo) * H / 60 };
  };
  /* Lessons that overlap share the width of the day; a lesson alone keeps all of it. */
  const lanes = (ls) => {
    const out = []; let group = [], end = -1;
    const close = () => { const n = Math.max(0, ...group.map((x) => x.i + 1)); group.forEach((x) => { let w = 1; while (x.i + w < n && !group.some((o) => o.i === x.i + w && hit(o.l, x.l.d, x.l.s, x.l.e))) w++; out.push({ ...x, n, w }); }); group = []; };
    for (const l of ls) { if (l.s >= end) close(); let i = 0; while (group.some((o) => o.i === i && hit(o.l, l.d, l.s, l.e))) i++; group.push({ l, i }); end = Math.max(group.length > 1 ? end : 0, l.e); }
    close(); return out;
  };
  const place = (y, a, b, x = 0, w = 100) => `style="top:${y.at(a)}px;height:${y.at(b) - y.at(a)}px;inset-inline-start:${x}%;inline-size:${w}%"`;
  /* While a lesson moves, the lessons that stand in its way stay strong and the others fade. */
  const moving = () => S.drag || S.step === "move" || S.step === "other";
  const busyFor = (x) => { if (!moving()) return ""; const l = L(); return x.id === l.id ? " data-from" : x.g === l.g || x.t === l.t ? " data-block" : " data-dim"; };
  const lesson = (y, { l, i, n, w }) => `<button type="button" class="ez-l"${busyFor(l)} title="${GROUPS[l.g].n} · ${TEACH[l.t].n} · ${ROOMS[l.r]} · ${span(l.s, l.e).replace(/<[^>]+>/g, "")}" ${n > 1 && i * 2 >= n ? place(y, l.s, l.e, (n - i - w) * 100 / n, w * 100 / n).replace("inline-start", "inline-end") : place(y, l.s, l.e, i * 100 / n, w * 100 / n)} ${n > 4 ? "data-tight " : ""}data-at="${l.d}:${l.s}" data-a="open:${l.id}"${l.off ? " data-cancelled" : ` data-drag="${l.id}"`}${S.hl.includes(l.id) ? " data-hl" : ""}><span><strong>${GROUPS[l.g].n}</strong>${mark(l) ? `<em>${mark(l)}</em>` : ""}${odd(l) && n < 5 ? `<em>${span(l.s, l.e)}</em>` : ""}${n > 1 && !mark(l) && (l.e - l.s) * y.H / 60 >= 54 ? `<span>${TEACH[l.t].n}</span><span>${ROOMS[l.r]}</span>` : `<span>${TEACH[l.t].n} · ${ROOMS[l.r]}</span>`}</span>${l.off || S.step ? "" : `<i class="ez-grip" data-size="${l.id}"></i>`}</button>`;
  const grid = () => {
    const mv = moving(), y = scale(), ps = periods(), days = DAYS.map((_, d) => lanes(week().filter((l) => l.d === d && (mv || seen(l))))), most = Math.max(...days.flat().map((x) => x.n), 1);
    /* More than two at once: one day opens wide and the others stay as a preview. */
    const one = most > 2, thin = (d) => one && d !== S.wide;
    const cols = DAYS.map((_, d) => thin(d) ? "70px" : `minmax(${Math.max(150, one ? most * 72 : 0)}px,1fr)`).join(" ");
    const no = (d) => S.prep ? "" : ` ${10 + S.week * 7 + d}`;
    const head = DAYS.map((n, d) => `<div class="ez-dh"${!S.prep && !S.week && !d ? " data-today" : ""}>${thin(d) ? `<button type="button" data-a="wide:${d}" aria-label="عرض حصص ${n}">${n}<small>عرض</small></button>` : `${n}${no(d)}`}</div>`).join("");
    /* Times with no lessons: before, between and after the school's hours. */
    const edge = [[y.lo, y.lo], ...ps, [y.hi, y.hi]], shut = edge.slice(1).map((p, i) => [edge[i][1], p[0]]).filter(([a, b]) => b > a);
    const zones = (d) => { if (!mv) return ""; const l = L(), len = l.e - l.s, z = []; for (let m = y.lo; m + len <= y.hi; m += 15) { const f = fit(l, d, m, m + len); if (f.ok && !f.warn) { const p = z[z.length - 1]; if (p && m <= p[1]) p[1] = m + len; else z.push([m, m + len]); } } return z.map(([a, b]) => `<div class="ez-free" ${place(y, a, b)}></div>`).join(""); };
    const body = DAYS.map((n, d) => {
      const t = thin(d), inside = t ? days[d].map((x) => `<i class="ez-bar1" ${place(y, x.l.s, x.l.e, x.i * 100 / x.n, x.w * 100 / x.n)}${S.hl.includes(x.l.id) ? " data-hl" : ""}${busyFor(x.l)}>${x.n === 1 ? GROUPS[x.l.g].n : ""}</i>`).join("") : days[d].map((x) => lesson(y, x)).join("");
      return `<section class="ez-day" data-day="${d}"${t ? " data-thin" : ""} aria-label="${n}">${shut.map(([a, b]) => `<div class="ez-shut" ${place(y, a, b)}></div>`).join("")}${zones(d)}<div class="ez-in">${inside}</div>${!S.prep && !S.week && !d ? `<div class="ez-now" style="top:${y.at(460)}px"></div>` : ""}</section>`;
    }).join("");
    const hours = []; for (let m = Math.ceil(y.lo / 60) * 60; m <= y.hi; m += 60) hours.push(m);
    return `<div class="of-scroll"><div class="ez-g" data-lo="${y.lo}" data-hi="${y.hi}" data-h="${y.H}" style="grid-template-columns:64px ${cols}"><div class="ez-dh"></div>${head}<div class="ez-ax" style="height:${y.h}px">${hours.map((m) => m === y.hi ? "" : `<span style="top:${y.at(m)}px">${HM(m)}</span>`).join("")}</div>${body}<div class="ez-lines" style="height:${y.h}px">${hours.map((m) => `<i style="top:${y.at(m)}px"></i>`).join("")}</div></div></div>`;
  };
  const web = () => {
    const mv = S.step === "move" || S.step === "other";
    const tab = (t, c) => `<a class="tab" href="#" data-a="none"${c ? ' aria-current="page" data-selected="true"' : ""}><span>${t}</span></a>`;
    const acts = S.prep || mv ? "" : `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-lg")}<span>إضافة حصة</span></button><button type="button" class="hdr-btn header-action" data-a="prep">${I("calendar", "icon icon-lg")}<span>إعداد جدول جديد</span></button></div>`;
    const how = "اضغط على حصة لتغييرها أو اسحبها. اسحب في مكان فارغ لإضافة حصة.";
    const d0 = date(S.week, 0).split(" "), d4 = date(S.week, 4).split(" ");
    const nav = S.prep ? btn("أوقات الحصص", "hours", "secondary", "clock") : `<nav class="ez-wk" aria-label="الأسابيع"><button type="button" class="icon-btn" data-variant="secondary" data-a="wk:-1" aria-label="الأسبوع السابق"${S.week ? "" : " disabled"}>${I("chevron-right")}</button><b>${d0[1]}${d0[2] === d4[2] ? "" : ` ${d0[2]}`} – ${d4[1]} ${d4[2]}</b><button type="button" class="icon-btn" data-variant="secondary" data-a="wk:1" aria-label="الأسبوع التالي">${I("chevron-left")}</button></nav>`;
    return `<header class="page-header band lattice"><div class="page-titles band-titles"><h1 class="page-title t-title">${S.prep ? S.prep.name : "الجدول"}</h1><p class="page-sub">${S.drag ? "أفلت الحصة في الوقت الذي تريده. الأخضر مناسب. Esc للإلغاء." : mv ? "" : S.prep ? `${S.prep.dates}. ${how.split(". ")[0]}.` : how}</p></div>${acts}</header>
    ${mv ? moveBar(L()) : `<div class="ez-top">${S.prep ? "" : `<nav class="tabs">${TABS.map((t, i) => tab(t, !i)).join("")}</nav>`}${nav}${filter()}</div>`}
    <section class="of-panel">${grid()}</section>${history()}${prepBar()}`;
  };

  /* ---- Spotlight (044): the two actions this mockup adds, next to what it already offers the office ---- */
  const SPOT = { extra: ["إضافة حصة استثنائية", "حصه حصص اضافه اضافيه استثنائيه موعد استدراك تعويض مره seance ajouter extra"], table: ["تغيير الجدول", "جدول جداول تغيير تعديل نقل حصه حصص توقيت emploi temps timetable"] };
  const spotList = () => {
    const text = (S.sq || "").replace(/[٠-٩]/g, (x) => "٠١٢٣٤٥٦٧٨٩".indexOf(x)), q = norm(text), row = (icon, t, sub, a, i, kind) => `<div class="spotlight-row" aria-selected="${!i}"><span class="spotlight-main"><button type="button" class="spotlight-hit" data-a="${a}">${I(icon, "icon icon-md")}<span class="row-text"><span class="row-primary">${t}</span>${sub ? `<span class="row-secondary">${sub}</span>` : ""}</span></button></span></div>`;
    const head = (t) => `<span class="spotlight-heading">${t}</span>`;
    if (!q) return head("اقتراحات لك") + [["calendar", SPOT.extra[0], "مرة واحدة", "spotAdd"], ["calendar-days", SPOT.table[0], "نقل حصة، معلّم آخر، غرفة أخرى", "spotTable:all:"], ["wallet", "تسجيل دفعة", "", "none"], ["user-plus", "تسجيل تلميذ جديد", "", "none"], ["bell", "طلب حضور الولي", "", "none"], ["printer", "طباعة أوراق الأسبوع", "", "none"]].map((x, i) => row(...x, i)).join("");
    /* What was typed: a group, a teacher, a day and a time, in any order. The rest must belong to the action. */
    const time = q.match(/\b(\d{1,2}):(\d{2})\b/), words = q.replace(/\d{1,2}:\d{2}/, " ").split(/\s+/).filter(Boolean), bare = (w) => w.replace(/^لل/, "ال").replace(/^[لب](?=ال)/, "");
    const names = (list) => list.map((x, i) => [i, norm(x.n).split(" ")]).map(([i, ps]) => [i, ps.filter((p) => words.some((w) => bare(w) === p || (w.length > 2 && p.length > 2 && p.startsWith(bare(w))))).length, ps.length]).filter(([, n]) => n);
    const top = (xs) => { const m = Math.max(0, ...xs.map((x) => x[1])); return xs.filter((x) => x[1] === m).map((x) => x[0]); };
    const gs = top(names(GROUPS)), ts = top(names(TEACH)), d = DAYS.findIndex((x) => words.some((w) => bare(w) === norm(x))), at = time ? +time[1] * 60 + Math.round(time[2] / 15) * 15 : -1;
    const used = (w) => w.length < 2 || [...gs.map((i) => GROUPS[i].n), ...ts.map((i) => TEACH[i].n), ...DAYS].some((n) => norm(n).split(" ").some((p) => p.startsWith(bare(w)))) || w === "يوم" || w === "ساعه" || w === "الساعه";
    const verbs = words.filter((w) => !used(w)), says = (k) => verbs.every((w) => (norm(SPOT[k][0]) + " " + SPOT[k][1]).split(" ").some((x) => x.startsWith(w) || x.startsWith(w.replace(/^ال/, "")) || x.replace(/^ال/, "").startsWith(w)));
    const when = [d >= 0 ? date(S.week, d) : "", at >= 0 ? `الساعة ${HM(at)}` : ""].filter(Boolean).join("، "), out = [];
    const who = gs.length ? gs.slice(0, 3).map((i) => ["g", i, GROUPS[i].n]) : ts.length ? ts.slice(0, 3).map((i) => ["t", i, TEACH[i].n]) : [["all", "", ""]];
    if (!verbs.length && who[0][0] !== "all") who.forEach(([k, i, n]) => out.push(["users", n, k === "g" ? "مجموعة" : "موظف", "none"]));
    for (const k of ["extra", "table"].sort((a, b) => k0(b) - k0(a))) if (says(k) && (verbs.length || who[0][0] !== "all" || when)) who.forEach(([w, i, n]) => out.push(k === "extra" ? ["calendar", SPOT.extra[0], [n, when].filter(Boolean).join(" · ") || "مرة واحدة", `spotAdd:${w}:${i}:${d}:${at}`] : ["calendar-days", SPOT.table[0], n || "المدرسة كلها", `spotTable:${w}:${i}`]));
    function k0(k) { return verbs.filter((w) => norm(SPOT[k][0]).split(" ").some((x) => x.replace(/^ال/, "").startsWith(w.replace(/^ال/, "")))).length; }
    return out.length ? head("أفضل نتيجة") + row(...out[0], 0) + (out[1] ? head("نتائج أخرى") + out.slice(1).map((x, i) => row(...x, i + 1)).join("") : "") : `<div class="spotlight-empty"><p>لا توجد نتائج</p><p class="t-small">جرّب جزءًا من الاسم أو إجراءً آخر</p></div>`;
  };

  /* ---- phones ---- */
  const status = `<div class="ez-st"><span>07:40</span><span>●●●</span></div>`;
  const bar = (t, back, act = "", find) => `<header class="ez-app">${back ? `<button type="button" class="icon-btn" data-a="${back}" aria-label="رجوع">${I("arrow-left", "icon icon-lg")}</button>` : ""}<h1>${t}</h1>${find ? `<button type="button" class="icon-btn" data-a="spot" aria-label="البحث والإجراءات">${I("search", "icon icon-lg")}</button>` : ""}${act}</header>`;
  const bottom = (xs, cur) => `<nav class="ez-nav">${xs.map(([i, t]) => `<span${t === cur ? ' aria-current="page"' : ""}><i>${I(i, "icon icon-lg")}</i>${t}</span>`).join("")}</nav>`;
  const OFFICE = [["house", "الرئيسية"], ["sun", "اليوم"], ["camera", "المسح"], ["message-circle", "الرسائل"], ["layout-grid", "المدرسة"]];
  const pRow = (l) => `<button type="button" class="ez-row" data-a="open:${l.id}"${l.off ? " data-off" : ""}${S.hl.includes(l.id) ? " data-hl" : ""}>${span(l.s, l.e)}<span class="ez-tx"><b>${GROUPS[l.g].n}</b><small>${TEACH[l.t].n} · ${ROOMS[l.r]}</small>${mark(l) ? `<em>${mark(l)}</em>` : ""}</span>${I("chevron-left", "icon icon-sm")}</button>`;
  const phoneWeek = () => `${status}${bar(S.prep ? S.prep.name : "الجدول", "none", S.prep ? "" : `<button type="button" class="icon-btn" data-a="add" aria-label="إضافة حصة">${I("plus", "icon icon-lg")}</button>`, true)}
    <div class="ez-pick">${filter()}<div class="ez-days">${DAYS.map((d, i) => `<button type="button" data-a="day:${i}"${S.day === i ? ' aria-current="true"' : ""}>${d}<b>${10 + S.week * 7 + i}</b></button>`).join("")}</div></div>
    <div class="ez-sc"><p class="ez-p">اضغط على حصة لتغييرها.</p><div class="ez-card">${week().filter((l) => l.d === S.day && seen(l)).map(pRow).join("") || `<p class="ez-p ez-pad">لا حصص</p>`}</div>${history()}</div>${prepBar()}${bottom(OFFICE, "المدرسة")}`;
  const phoneMove = () => {
    const l = L(), opts = [], sw = [];
    DAYS.forEach((_, d) => periods().forEach(([s]) => { if (!l.isNew && l.d === d && l.s === s) return; const f = fit(l, d, s, s + l.e - l.s), o = swap(l, f); if (f.ok) opts.push([d, s, f]); else if (o) sw.push(o); }));
    const best = [...new Set([l.isNew ? 0 : l.d, 0, 1, 2, 3, 4])];
    return `${status}${bar(l.isNew ? "أين تضع الحصة؟" : "إلى أين تنقلها؟", "menu")}<div class="ez-sc"><p class="ez-p">${name(l)} · ${TEACH[l.t].n}${l.isNew ? "" : ` · الآن ${DAYS[l.d]} ${span(l.s, l.e)}`}</p>
      ${best.map((d) => { const o = opts.filter((x) => x[0] === d); return o.length ? `<h2>${DAYS[d]}</h2><div class="ez-slots">${o.map(([, s, f]) => `<button type="button" class="ez-put"${f.warn ? " data-warn" : ""} data-a="put:${d}:${s}"><b>${span(s, s + l.e - l.s)}</b><small>${[f.warn, f.note].filter(Boolean).join(" · ")}</small></button>`).join("")}</div>` : ""; }).join("")}
      ${sw.length ? `<h2>أو بدّلها مع حصة أخرى</h2><div class="ez-card">${sw.map((o) => `<button type="button" class="ez-row" data-a="swap:${o.id}">${span(o.s, o.e)}<span class="ez-tx"><b>${GROUPS[o.g].n}</b><small>${DAYS[o.d]} · ${TEACH[o.t].n}</small></span>${I("arrow-up-down", "icon icon-sm")}</button>`).join("")}</div>` : ""}</div><div class="ez-foot">${btn("وقت آخر", "other", "secondary", "clock")}</div>`;
  };
  /* What the change looks like to the people it reaches: read only. */
  const teacherView = () => `${status}${bar("جدولي", "")}<div class="ez-pick"><div class="ez-days">${DAYS.map((d, i) => `<button type="button" data-a="none"${i === 2 ? ' aria-current="true"' : ""}>${d}<b>${10 + i}</b></button>`).join("")}</div></div><div class="ez-sc"><div class="ez-card">${week().filter((l) => l.t === 0 && l.d === 2).map((l) => `<div class="ez-row"${S.hl.includes(l.id) ? " data-hl" : ""}>${span(l.s, l.e)}<span class="ez-tx"><b>${GROUPS[l.g].n}</b><small>${ROOMS[l.r]}</small>${l.was ? `<em>كانت ${span(l.was.s, l.was.e)}</em>` : ""}</span></div>`).join("")}</div></div>${bottom([["house", "الرئيسية"], ["calendar-days", "جدولي"], ["camera", "المسح"], ["users", "مجموعاتي"], ["message-circle", "الرسائل"]], "جدولي")}`;
  const familyView = () => `${status}<div class="ez-hero"><small>مدرسة النور النموذجية</small><h1>مرحبًا، مريم</h1></div><div class="ez-sc"><section class="ez-card ez-pad"><h2>${I("calendar-days")} تغيّر في جدول آدم</h2><p>حصة <b>الأولى أ</b> يوم الثلاثاء 12 جانفي تبدأ في <b>${span(630, 690)}</b> بدل ${span(480, 540)}.</p><p class="ez-p">هذه المرة فقط.</p>${btn("جدول آدم", "none", "tinted")}</section><section class="ez-card ez-pad"><h2>اليوم</h2><p>الأولى أ · ${span(480, 540)} · غرفة 1</p></section></div>${bottom([["house", "الرئيسية"], ["clipboard-check", "الحضور"], ["calendar-days", "الجدول"], ["message-circle", "الرسائل"]], "الرئيسية")}`;

  const render = (focus) => {
    const y = root.querySelector(".ez-sc")?.scrollTop, by = root.querySelector(".ez-body")?.scrollTop, was = root.dataset.step;
    const page = cfg.view === "teacher" ? teacherView() : cfg.view === "family" ? familyView() : phone ? (S.step === "move" || S.step === "other" ? phoneMove() : phoneWeek()) : web();
    root.innerHTML = page + (dialogs[S.step]?.() || "") + toast(); root.dataset.step = S.step;
    if (was === S.step) { const a = root.querySelector(".ez-sc"), b = root.querySelector(".ez-body"); if (a) a.scrollTop = y; if (b) b.scrollTop = by; }
    find(); if (S.sel) draw(S.sel);
    if (focus) root.querySelector("#bx")?.focus({ preventScroll: true });
    const sq = focus && root.querySelector("[data-spot]"); if (sq) { sq.focus({ preventScroll: true }); sq.setSelectionRange(99, 99); }
  };
  /* The block that follows the pointer: the time being drawn, or the lesson on its way, and what would happen there. */
  const draw = (z) => {
    root.querySelector(".ez-sel")?.remove(); if (!z) return;
    const day = root.querySelector?.(`.ez-day[data-day="${z.d}"]`); if (!day) return;
    let tone = "", says = "", head = "حصة جديدة";
    if (z.kind === "hint") head = "+ إضافة حصة";
    if (z.kind === "move" || z.kind === "size") {
      const l = L(), f = fit(z.kind === "size" ? { ...l, fixR: true } : l, z.d, z.s, z.e), o = z.kind === "move" && swap(l, f), same = z.d === l.d && z.s === l.s && z.e === l.e;
      head = GROUPS[l.g].n; tone = same ? "" : f.ok ? f.warn ? "warn" : "ok" : o ? "swap" : "no"; says = same ? "مكانها الآن" : f.ok ? f.warn || f.note || "مناسب" : o ? `تبديل مع ${GROUPS[o.g].n}` : f.why;
    }
    day.insertAdjacentHTML("beforeend", `<div class="ez-sel" data-kind="${z.kind}" data-tone="${tone}" ${place(scale(), z.s, z.e)}><b>${head}</b><span>${span(z.s, z.e)}</span>${says ? `<small>${says}</small>` : ""}</div>`);
  };
  /* Where the pointer is: the day, and the time to the quarter hour. */
  const aim = (ev) => {
    const g = root.querySelector(".ez-g"), day = [...root.querySelectorAll(".ez-day")].find((x) => { const b = x.getBoundingClientRect(); return ev.clientX >= b.left && ev.clientX < b.right && ev.clientY >= b.top && ev.clientY <= b.bottom; });
    return day && { d: +day.dataset.day, m: +g.dataset.lo + (ev.clientY - day.getBoundingClientRect().top) * 60 / +g.dataset.h, lo: +g.dataset.lo, hi: +g.dataset.hi, thin: "thin" in day.dataset };
  };
  const snap = (m) => Math.round(m / 15) * 15;
  const start = (p, len, off) => Math.max(p.lo, Math.min(p.hi - len, snap(p.m - off)));
  /* One press without a drag takes the school's hour under it, else one hour. */
  const hourAt = (p) => periods().find(([a, b]) => a <= p.m && p.m < b) || (() => { const s = Math.min(p.hi - 60, Math.floor(p.m / 15) * 15); return [s, s + 60]; })();
  const A = {
    none() {}, close() { S.step = ""; S.fresh = null; S.drag = null; S.sel = null; }, menu() { S.step = S.fresh ? "add" : "menu"; },
    open(id) { S.id = id; S.fresh = null; S.step = "menu"; }, move() { S.step = "move"; }, teacher() { S.step = "teacher"; S.q = ""; }, room() { S.step = "room"; S.q = ""; },
    cancel() { propose("cancel", [{ id: S.id, to: null }]); if (S.ch) S.ch.back = "menu"; },
    other() { const l = L(); S.other = { d: l.d, s: l.s }; S.step = "other"; },
    oset(d, s) { S.other = { d: +d, s: +s }; },
    put(d, s, e) { const l = L(); d = +d; s = +s; e = e ? +e : s + l.e - l.s; const f = fit(l, d, s, e); propose(l.isNew ? "add" : "move", [{ id: l.id, to: { g: l.g, t: l.t, d, s, e, r: f.r } }]); if (S.ch) Object.assign(S.ch, { back: "move", warn: f.warn }); },
    swap(id) { const l = L(), o = week().find((x) => x.id === id); propose("swap", [{ id: l.id, to: { d: o.d, s: o.s, e: o.s + l.e - l.s, r: fit(l, o.d, o.s, o.s + l.e - l.s, [o.id]).r } }, { id: o.id, to: { d: l.d, s: l.s, e: l.s + o.e - o.s, r: fit(o, l.d, l.s, l.s + o.e - o.s, [l.id]).r } }]); if (S.ch) S.ch.back = "move"; },
    setT(i) { const l = L(); propose("teacher", [{ id: S.id, to: { t: +i } }]); if (S.ch) Object.assign(S.ch, { back: "teacher", warn: avail(+i, l.d, l.s, l.e) ? "" : `خارج أوقات ${TEACH[i].n}` }); },
    setR(i) { propose("room", [{ id: S.id, to: { r: +i } }]); if (S.ch) S.ch.back = "room"; },
    scope(v) { S.scope = v; }, notify() { S.notify = !S.notify; }, pk(v) { S.pk = v; }, commit,
    undo(k) {
      const keep = S.changes; S.changes = keep.filter((c) => c.key !== +k);
      if (conflicts()) { S.changes = keep; S.last = null; S.toast = "لا يمكن التراجع: المكان مشغول الآن بحصة أخرى."; return; }
      S.toast = "عاد كل شيء كما كان."; S.last = null; S.hl = []; if (S.step !== "review") S.step = "";
    },
    wk(n) { S.week = Math.max(0, S.week + +n); S.hl = []; }, day(d) { S.day = +d; },
    /* What the table shows is already the answer: its group, teacher or room comes filled in, with the time that was drawn. */
    add() {
      const c = context(), g = c.g ?? Math.max(0, GROUPS.findIndex((x) => x.t === c.t)); S.add = { g, t: c.t ?? GROUPS[g].t, keepT: c.t != null, r: c.r ?? -1, d: 0, s: 480, e: 540 };
      const l = fresh(), free = DAYS.flatMap((_, d) => periods().map(([a, b]) => [d, a, b])).find(([d, a, b]) => { const f = fit(l, d, a, b); return f.ok && !f.warn; });
      if (free) [S.add.d, S.add.s, S.add.e] = free; S.step = "add";
    },
    addAt(d, s, e) { A.add(); Object.assign(S.add, { d: +d, s: +s, e: +e }); S.sel = { kind: "new", d: +d, s: +s, e: +e }; },
    addPut() { const o = S.add; S.fresh = fresh(); A.put(o.d, o.s, o.e); if (S.ch) Object.assign(S.ch, { back: "menu", extra: o.extra }); },
    pick(d, s, e) { S.sel = { kind: "new", d: +d, s: +s, e: +e }; }, wide(d) { S.wide = +d; },  by(k, i) { S.by = `${k}:${i}`; }, search(q) { S.q = q; },
    /* Spotlight: what was typed is filled in; a missing group, day or time is chosen in the form. */
    spot(...q) { S.sq = q.join(":"); S.step = "spot"; },
    spotAdd(k, i, d, at) {
      S.by = k && k !== "all" ? `${k}:${i}` : "all"; A.add(); const o = S.add, len = o.e - o.s; o.extra = true;
      if (d >= 0 || at >= 0) {
        const ds = d >= 0 ? [+d] : [0, 1, 2, 3, 4], hs = at >= 0 ? [[+at, +at + len]] : periods(), all = ds.flatMap((x) => hs.map(([a, b]) => [x, a, b])), good = all.find(([x, a, b]) => { const f = fit(fresh(), x, a, b); return f.ok && !f.warn; }) || all[0];
        [o.d, o.s, o.e] = good;
      }
      S.sel = { kind: "new", d: o.d, s: o.s, e: o.e };
    },
    spotTable(k, i) { S.by = k === "all" ? "all" : `${k}:${i}`; S.step = ""; },
    /* Dragging and tapping "move" end here. Two lessons that fit in each other's place propose the swap. */
    drag(id, d, s) { S.id = id; S.fresh = null; S.drag = true; const l = L(); if (d != null) S.sel = { kind: "move", d: +d, s: +s, e: +s + l.e - l.s }; },
    land(d, s) {
      const l = L(), e = s + l.e - l.s, tap = S.step === "move"; S.drag = null; S.sel = null;
      if (d === l.d && s === l.s) { S.step = ""; return; }
      const f = fit(l, d, s, e), o = swap(l, f);
      if (f.ok) A.put(d, s); else if (o) A.swap(o.id); else { S.last = null; S.toast = `لم تُنقل. ${f.why}.`; if (!tap) S.step = ""; }
      if (S.ch && !tap) S.ch.back = "close";
    },
    size(e) { const l = L(); S.drag = null; S.sel = null; if (e === l.e) return; const f = fit({ ...l, fixR: true }, l.d, l.s, e); if (!f.ok) { S.last = null; S.toast = `لم تتغيّر المدة. ${f.why}.`; return; } propose("size", [{ id: l.id, to: { e } }]); if (S.ch) Object.assign(S.ch, { back: "close", warn: f.warn }); },
    prep() { S.step = "prep"; }, prepGo() { const sh = (S.pk || "short") === "short"; S.prep = sh ? { name: "جدول رمضان", dates: "من الاثنين 8 فيفري إلى الثلاثاء 9 مارس 2027" } : { name: "الجدول الجديد", dates: "ابتداءً من الاثنين 8 فيفري 2027" }; S.hl = []; S.step = ""; },
    hours() { S.hs = rows().map(([s, e]) => ({ s, e, a: s, b: e })); S.step = "hours"; },
    hset(...v) { S.hs.forEach((h, i) => { h.a = +v[2 * i]; h.b = +v[2 * i + 1]; }); },
    hoursGo() { const to = new Map(S.hs.map((h) => [h.s, h])); S.hrs = S.hs; propose("hours", week().map((l) => { const h = to.get(rowOf(l)), s = l.s + h.a - h.s; return { id: l.id, to: { s, e: odd(l) ? s + l.e - l.s : h.b } }; })); S.hl = []; },
    review() { S.step = "review"; }, publish() { S.changes = S.changes.filter((c) => !c.draft); S.toast = `نُشر ${S.prep.name}.`; S.last = null; S.prep = null; S.step = ""; S.hl = []; },
  };
  const act = (s) => { const [k, ...a] = s.split(":"); if (!/^(undo|commit|publish|scope|notify)$/.test(k)) S.toast = ""; A[k](...a); };
  let held = null, mute = false;
  const empty = (ev) => !phone && !cfg.view && !S.step && !ev.target.closest?.(".ez-l") && ev.target.closest?.(".ez-day:not([data-thin])");
  /* Mouse and pen only: on a touch screen a drag scrolls the page, and a tap does the same job. */
  root.addEventListener("pointerdown", (ev) => {
    if (phone || S.step || ev.button || ev.pointerType === "touch") return;
    const p = aim(ev), size = ev.target.closest("[data-size]"), b = ev.target.closest("[data-drag]");
    if (!p) return;
    if (size) held = { kind: "size", id: size.dataset.size }; else if (b) { S.id = b.dataset.drag; held = { kind: "move", id: S.id, off: p.m - L().s }; } else if (empty(ev)) held = { kind: "new", d: p.d, m: Math.floor(p.m / 15) * 15 };
    if (held) Object.assign(held, { x: ev.clientX, y: ev.clientY });
  });
  globalThis.addEventListener?.("pointermove", (ev) => {
    if (phone || cfg.view || ev.pointerType === "touch") return;
    const p = aim(ev);
    if (!held && ev.buttons) return;
    if (!held) { /* not pressed: the chosen lesson follows the pointer, or an empty place offers a new one */
      if (S.step === "move") { const l = L(), len = l.e - l.s; draw(p && { kind: "move", d: p.d, s: start(p, len, len / 2), e: start(p, len, len / 2) + len }); }
      else if (!S.step && !S.sel) { const h = p && empty(ev) && hourAt(p); draw(h && { kind: "hint", d: p.d, s: h[0], e: h[1] }); }
      return;
    }
    if (!held.on) { if (Math.hypot(ev.clientX - held.x, ev.clientY - held.y) < 5) return; held.on = true; S.toast = ""; S.sel = null; if (held.kind !== "new") { A.drag(held.id); render(); } }
    if (!p) return;
    if (held.kind === "new") { const m = snap(p.m); S.sel = { kind: "new", d: held.d, s: Math.max(p.lo, Math.min(held.m, m)), e: Math.min(p.hi, Math.max(held.m + 15, m)) }; }
    else { const l = L(), len = l.e - l.s; if (held.kind === "size") S.sel = { kind: "size", d: l.d, s: l.s, e: Math.max(l.s + 15, snap(p.m)) }; else { const s = start(p, len, held.off); S.sel = { kind: "move", d: p.d, s, e: s + len }; } }
    draw(S.sel);
  });
  globalThis.addEventListener?.("pointerup", (ev) => {
    const h = held, z = S.sel; held = null; if (!h && mute) setTimeout(() => { mute = false; }); if (!h || (!h.on && h.kind !== "new")) return;
    if (h.kind === "new") { const p = aim(ev), t = h.on && z ? [z.s, z.e] : p ? hourAt(p) : null; if (t) A.addAt(h.d, ...t); }
    else if (!z || !aim(ev)) A.close(); else if (h.kind === "size") A.size(z.e); else A.land(z.d, z.s);
    render(true); mute = true; setTimeout(() => { mute = false; });
  });
  root.addEventListener("input", (ev) => { if (ev.target.matches("[data-spot]")) { S.sq = ev.target.value; root.querySelector("#spot").innerHTML = spotList(); } if (ev.target.matches("[data-find]")) { S.q = ev.target.value; find(); } });
  root.addEventListener("click", (ev) => {
    if (mute) return;
    const p = !phone && !cfg.view && !ev.target.closest(".ez-scrim, .ez-dh") && root.querySelector(".ez-g") && aim(ev);
    if (p && S.step === "move") { const l = L(), len = l.e - l.s; A.land(p.d, start(p, len, len / 2)); return render(true); }
    if (p && p.thin && !S.step) { A.wide(p.d); return render(); }
    if (p && empty(ev)) { A.addAt(p.d, ...hourAt(p)); return render(true); }
    const b = ev.target.closest("[data-a]"); if (!b || b.disabled) return;
    if (b.classList.contains("ez-scrim") && ev.target !== b) return;
    if (b.tagName === "A") ev.preventDefault();
    act(b.dataset.a); render(true);
  });
  root.addEventListener("change", (ev) => {
    const k = ev.target.dataset.c, v = ev.target.value; if (!k) return;
    if (k === "by") S.by = v; if (k === "od") S.other.d = +v; if (k === "os") S.other.s = +v; if (k === "ag") { S.add.g = +v; if (!S.add.keepT) S.add.t = GROUPS[+v].t; } if (k === "at") { S.add.t = +v; S.add.keepT = true; } if (k === "ar") S.add.r = +v; if (k === "ad") S.add.d = +v; if (k === "ae") S.add.e = +v; if (k === "as") { const n = S.add.e - S.add.s; S.add.s = +v; S.add.e = Math.min(1020, +v + n); }
    if (/^h[ab]\d/.test(k)) S.hs[+k.slice(2)][k[1]] = +v;
    render(); root.querySelector(`[data-c="${k}"]`)?.focus();
  });
  /* Escape: a press that is still held is dropped where it began, and letting go afterwards does nothing. Otherwise it closes what is open. */
  const cancel = () => { if (held) mute = true; held = null; A.close(); render(); };
  globalThis.document?.addEventListener?.("keydown", (ev) => {
    if (cfg.view) return;
    if (ev.key === "Escape" && (held || S.step)) { ev.preventDefault(); return cancel(); }
    if (!phone && !held && (ev.ctrlKey || ev.metaKey) && ev.code === "KeyK") { ev.preventDefault(); A.spot(); return render(true); }
    const rows = S.step === "spot" ? [...root.querySelectorAll(".spotlight-row")] : []; if (!rows.length || !/^(ArrowUp|ArrowDown|Enter)$/.test(ev.key) || (ev.key === "Enter" && ev.target.tagName === "BUTTON")) return;
    ev.preventDefault(); const at = rows.findIndex((x) => x.getAttribute("aria-selected") === "true");
    if (ev.key === "Enter") return rows[at].querySelector("button").click();
    const to = (at + (ev.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length; rows.forEach((x, n) => x.setAttribute("aria-selected", n === to)); rows[to].scrollIntoView({ block: "nearest" });
  });
  globalThis.addEventListener?.("pointercancel", () => { if (held?.on) cancel(); held = null; mute = false; });
  globalThis.document?.addEventListener?.("click", (ev) => { if (!cfg.view && ev.target.closest?.("[data-spotlight]")) { ev.preventDefault(); A.spot(); render(true); } });
  for (const s of cfg.play || []) act(s);
  render();
}
