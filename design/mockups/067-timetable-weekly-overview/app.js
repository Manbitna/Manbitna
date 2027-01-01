/* 067 mockup engine: unified whole-week overview + day focus + 066 edit dialogs
   across Office, Group, Teacher, Room, Regular, Draft, Teacher (جدولي), Guardian, Android & iPhone.
   100% fictional data only. Week: Mon 28 Dec 2026 to Sun 3 Jan 2027. Today: Fri 1 Jan 2027. */

const MIN = (t) => +t.slice(0, 2) * 60 + +t.slice(3);
const HM = (m) => String((m / 60) | 0).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0");
const MONTHS = ["جانفي", "فيفري", "مارس", "أفريل", "ماي", "جوان", "جويلية", "أوت", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
const DAYS = ["الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد"];
const DAYS_SHORT = ["اثن", "ثلا", "أرب", "خمي", "جمع", "سبت", "أحد"];
const TODAY_IDX = 4; // Friday 1 Jan 2027

const TEACH = [
  { n: "أمينة بن علي", k: "معلّمة الحفظ والتجويد", days: [0, 1, 2, 3, 4, 5], a: 480, b: 1020 },
  { n: "رشيد قاسمي", k: "معلّم التجويد", days: [4, 5, 6], a: 480, b: 1020 },
  { n: "فاطمة زروقي", k: "معلّمة الحفظ", days: [1, 4, 5], a: 480, b: 1020 },
  { n: "يوسف بوزيد", k: "معلّم القراءات", days: [0, 2, 4, 5, 6], a: 840, b: 1200 },
  { n: "سميرة حداد", k: "معلّمة اللغة العربية", days: [1, 3, 4, 5], a: 480, b: 1170 },
  { n: "كريم منصوري", k: "معلّم الحفظ", days: [0, 1, 3, 4, 5, 6], a: 840, b: 1200 },
  { n: "هند راشدي", k: "معلّمة نور البيان", days: [1, 4, 5], a: 840, b: 1020 },
  { n: "خالد بن صالح", k: "معلّم التلاوة", days: [1, 3, 4, 5, 6], a: 1050, b: 1200 },
  { n: "نادية حمدي", k: "معلّمة الحفظ", days: [0, 2, 4, 5], a: 840, b: 1170 },
  { n: "طارق عيادي", k: "معلّم العربية", days: [1, 4, 5, 6], a: 840, b: 1200 },
];
const ROOMS = ["قاعة 1", "قاعة 2", "قاعة 3", "قاعة 4", "قاعة 5", "المكتبة"];
const GROUPS = [
  { n: "الأولى أ", t: 0, r: 0, c: 16 },
  { n: "الثانية أ", t: 1, r: 1, c: 15 },
  { n: "الثالثة أ", t: 2, r: 2, c: 14 },
  { n: "الرابعة أ", t: 3, r: 3, c: 12 },
  { n: "الخامسة أ", t: 4, r: 4, c: 13 },
  { n: "نور البيان 1", t: 6, r: 5, c: 14 },
  { n: "نور البيان 2", t: 8, r: 0, c: 12 },
  { n: "الحفظ الميسّر", t: 0, r: 1, c: 11 },
  { n: "صفوة القراءات", t: 5, r: 2, c: 15 },
  { n: "العربية للمبتدئين", t: 9, r: 3, c: 10 },
  { n: "العربية المتقدمة", t: 7, r: 4, c: 12 },
  { n: "رياض القرآن", t: 0, r: 1, c: 13 },
];

// 100% fictional busy weekly schedule matching the density of the problem statement
const BASE = [
  // Friday (d=4) & Saturday (d=5): 3 concurrent lessons 08:00-10:00
  { id: "f08a", g: 0, d: 4, s: 480, e: 600, t: 0, r: 0, mod: "معدّلة" },
  { id: "f08b", g: 1, d: 4, s: 480, e: 600, t: 1, r: 1, mod: "معدّلة" },
  { id: "f08c", g: 2, d: 4, s: 480, e: 600, t: 2, r: 2, mod: "معدّلة" },
  { id: "s08a", g: 0, d: 5, s: 480, e: 600, t: 0, r: 0 },
  { id: "s08b", g: 1, d: 5, s: 480, e: 600, t: 1, r: 1 },
  { id: "s08c", g: 2, d: 5, s: 480, e: 600, t: 2, r: 2 },

  // Monday (d=0): 1 cancelled 14:00-16:00 + 1 active 15:00-17:00
  { id: "m14a", g: 3, d: 0, s: 840, e: 960, t: 3, r: 1, off: true },
  { id: "m15a", g: 11, d: 0, s: 900, e: 1020, t: 0, r: 0 },

  // Tuesday (d=1): 4 overlapping 14:00-16:00 + 2 evening 18:00-19:30
  { id: "t14a", g: 4, d: 1, s: 840, e: 960, t: 4, r: 4 },
  { id: "t14b", g: 5, d: 1, s: 840, e: 960, t: 6, r: 5 },
  { id: "t14c", g: 7, d: 1, s: 840, e: 960, t: 0, r: 0 },
  { id: "t14d", g: 9, d: 1, s: 840, e: 960, t: 9, r: 3 },
  { id: "t18a", g: 8, d: 1, s: 1080, e: 1170, t: 5, r: 2 },
  { id: "t18b", g: 10, d: 1, s: 1080, e: 1170, t: 7, r: 4 },

  // Thursday (d=3): 1 afternoon + 2 evening
  { id: "th14a", g: 4, d: 3, s: 840, e: 960, t: 4, r: 0 },
  { id: "th18a", g: 8, d: 3, s: 1080, e: 1170, t: 5, r: 2 },
  { id: "th18b", g: 10, d: 3, s: 1080, e: 1170, t: 7, r: 4 },

  // Friday (d=4): 5 overlapping 14:00-16:00 (core problem slot)
  { id: "f14a", g: 7, d: 4, s: 840, e: 960, t: 0, r: 1, mod: "معدّلة" },
  { id: "f14b", g: 4, d: 4, s: 840, e: 960, t: 4, r: 2 },
  { id: "f14c", g: 5, d: 4, s: 840, e: 960, t: 6, r: 0 },
  { id: "f14d", g: 6, d: 4, s: 840, e: 960, t: 8, r: 3 },
  { id: "f14e", g: 11, d: 4, s: 840, e: 960, t: 9, r: 4, extra: true },

  // Saturday (d=5): 4 overlapping 14:00-16:00
  { id: "s14a", g: 7, d: 5, s: 840, e: 960, t: 0, r: 1 },
  { id: "s14b", g: 4, d: 5, s: 840, e: 960, t: 4, r: 2 },
  { id: "s14c", g: 5, d: 5, s: 840, e: 960, t: 6, r: 0 },
  { id: "s14d", g: 6, d: 5, s: 840, e: 960, t: 8, r: 3 },

  // Friday (d=4): 4 overlapping 18:00-19:30
  { id: "f18a", g: 8, d: 4, s: 1080, e: 1170, t: 5, r: 0 },
  { id: "f18b", g: 9, d: 4, s: 1080, e: 1170, t: 9, r: 1 },
  { id: "f18c", g: 10, d: 4, s: 1080, e: 1170, t: 7, r: 2 },
  { id: "f18d", g: 3, d: 4, s: 1080, e: 1170, t: 3, r: 3 },

  // Saturday (d=5): 2 evening
  { id: "s18a", g: 8, d: 5, s: 1080, e: 1170, t: 5, r: 0 },
  { id: "s18b", g: 10, d: 5, s: 1080, e: 1170, t: 7, r: 2 },

  // Sunday (d=6): 2 evening
  { id: "su18a", g: 8, d: 6, s: 1080, e: 1170, t: 5, r: 0 },
  { id: "su18b", g: 9, d: 6, s: 1080, e: 1170, t: 9, r: 3 },
];

const LESSON_HOURS = [[480, 600], [840, 960], [1080, 1170]]; // 08:00-10:00, 14:00-16:00, 18:00-19:30
const I = (n, c = "icon icon-sm") => `<svg class="${c}" aria-hidden="true"><use href="#i-${n}"/></svg>`;
const span = (s, e) => `<bdi dir="ltr">${HM(s)}–${HM(e)}</bdi>`;
const dayDate = (week, d) => {
  const x = new Date(Date.UTC(2026, 11, 28 + week * 7 + d));
  return { day: x.getUTCDate(), month: MONTHS[x.getUTCMonth()], year: x.getUTCFullYear() };
};
const fullDate = (week, d) => {
  const x = dayDate(week, d);
  return `${DAYS[d]} ${x.day} ${x.month}`;
};
const shortDate = (week, d) => {
  const x = dayDate(week, d);
  return `${x.day} ${x.month}`;
};
const weekMonthTag = (week) => {
  const a = dayDate(week, 0), b = dayDate(week, 6);
  if (a.month === b.month) return `${a.month} ${a.year}`;
  return `${a.month} / ${b.month} ${b.year}`;
};
const hit = (a, d, s, e) => a.d === d && a.s < e && s < a.e;
const norm = (t) => t.replace(/[\u064B-\u0652\u0640]/g, "").replace(/[أإآ]/g, "ا").replace(/ة/g, "ه").replace(/ى/g, "ي").toLowerCase().trim();

function boot(root, cfg) {
  const phone = cfg.os === "and" || cfg.os === "ios";
  const page = cfg.page || "office"; // office | group | teacher-record | room | regular | draft | teacher-self | guardian
  const readOnly = page === "teacher-self" || page === "guardian" || !!cfg.readOnly;
  const isRegular = page === "regular";
  const showWeekNav = !isRegular && page !== "draft";

  const S = {
    week: cfg.week ?? 0,
    mode: cfg.mode || "week", // "week" | "focus"
    focusDay: cfg.focusDay ?? TODAY_IDX,
    by: cfg.by || "all",
    child: cfg.child ?? 0,
    version: cfg.version || "live",
    step: cfg.step || "",
    clusterIds: cfg.clusterIds || null,
    id: cfg.id || null,
    scope: isRegular ? "weekly" : "once",
    notify: true,
    changes: [],
    toast: "",
    hl: [],
    phoneDay: cfg.focusDay ?? TODAY_IDX,
    q: "",
    n: 0,
  };
  const isDraftMode = () => page === "draft" || (page === "group" && S.version === "draft");

  const weekData = (w = S.week) => {
    const m = new Map(BASE.map((l) => [l.id, { ...l }]));
    if (isDraftMode()) {
      // Shift lesson times subtly to represent Ramadan draft
      for (const [k, l] of m) {
        if (l.s === 480) m.set(k, { ...l, s: 510, e: 600 });
        if (l.s === 840) m.set(k, { ...l, s: 810, e: 900 });
        if (l.s === 1080) m.set(k, { ...l, s: 1200, e: 1260 });
      }
    }
    for (const c of S.changes) {
      if (isDraftMode() || isRegular || c.scope === "weekly" ? c.week <= w || isRegular || isDraftMode() : c.week === w) {
        for (const it of c.items) {
          const prev = m.get(it.id);
          if (!it.to) {
            if (c.scope === "once" && !isRegular && !isDraftMode()) m.set(it.id, { ...prev, off: true, mod: "ملغاة", c });
            else m.delete(it.id);
          } else {
            m.set(it.id, { ...prev, ...it.to, id: it.id, mod: c.scope === "once" ? "هذه المرة" : "معدّلة", c });
          }
        }
      }
    }
    return [...m.values()].sort((a, b) => a.s - b.s || a.g - b.g);
  };

  const seen = (l) => {
    if (page === "teacher-self") return l.t === 0;
    if (page === "guardian") return l.g === (S.child === 0 ? 0 : 7) || (S.child === 0 && l.id === "f14a");
    if (S.by === "all") return true;
    const [k, i] = S.by.split(":");
    return l[k] === +i;
  };

  const L = () => weekData().find((x) => x.id === S.id);

  // Split day lessons into connected overlap groups
  const overlapGroups = (ls) => {
    const out = [];
    let cur = [], end = -1;
    for (const l of ls) {
      if (l.s >= end && cur.length) {
        out.push(cur);
        cur = [];
      }
      cur.push(l);
      end = Math.max(end, l.e);
    }
    if (cur.length) out.push(cur);
    return out;
  };

  const lanes = (ls) => {
    const out = [];
    let grp = [], end = -1;
    const flush = () => {
      const n = Math.max(1, ...grp.map((x) => x.i + 1));
      grp.forEach((x) => {
        let w = 1;
        while (x.i + w < n && !grp.some((o) => o.i === x.i + w && hit(o.l, x.l.d, x.l.s, x.l.e))) w++;
        out.push({ ...x, n, w });
      });
      grp = [];
    };
    for (const l of ls) {
      if (l.s >= end && grp.length) flush();
      let i = 0;
      while (grp.some((o) => o.i === i && hit(o.l, l.d, l.s, l.e))) i++;
      grp.push({ l, i });
      end = Math.max(grp.length > 1 ? end : 0, l.e);
    }
    if (grp.length) flush();
    return out;
  };

  const scale = () => {
    const ls = weekData();
    const lo = isDraftMode() ? 480 : Math.min(450, ...ls.map((l) => l.s));
    const hi = isDraftMode() ? 1290 : Math.max(1200, ...ls.map((l) => l.e));
    const totalH = isDraftMode() ? 540 : 560;
    const ppm = totalH / (hi - lo);
    return { lo, hi, h: totalH, ppm, at: (m) => (m - lo) * ppm };
  };

  const activeHours = () => isDraftMode() ? [[510, 600], [810, 900], [1200, 1260]] : LESSON_HOURS;

  const box = (title, sub, body, foot = "") => `
    <div class="u-scrim" data-a="close">
      <section class="u-box" role="dialog" aria-modal="true" aria-labelledby="bx">
        ${phone ? '<div class="sheet-handle"></div>' : ""}
        <header>
          <div><h2 id="bx" tabindex="-1">${title}</h2>${sub ? `<p>${sub}</p>` : ""}</div>
          <button type="button" class="sheet-close" data-a="close" aria-label="إغلاق">${I("x", "icon icon-lg")}</button>
        </header>
        <div class="u-body">${body}</div>
        ${foot ? `<footer>${foot}</footer>` : ""}
      </section>
    </div>`;

  const rowBtn = (icon, title, hint, a, extra = "", tone = "") => `
    <button type="button" class="u-row-btn" data-a="${a}"${tone ? ` data-tone="${tone}"` : ""}>
      <span class="u-ic">${I(icon, "icon icon-md")}</span>
      <span class="u-tx"><b>${title}</b>${hint ? `<small>${hint}</small>` : ""}</span>
      ${extra || I("chevron-left", "icon icon-sm")}
    </button>`;

  const lessonLabel = (l) => {
    if (l.off) return `<span class="u-chip" data-tone="absent">ملغاة</span>`;
    if (l.extra) return `<span class="u-chip" data-tone="present">إضافية</span>`;
    if (l.mod) return `<span class="u-chip" data-tone="late">${l.mod}</span>`;
    return "";
  };

  const dialogs = {
    cluster() {
      const ls = (S.clusterIds || []).map((id) => weekData().find((x) => x.id === id)).filter(Boolean);
      if (!ls.length) return "";
      const d = ls[0].d;
      const minS = Math.min(...ls.map((x) => x.s)), maxE = Math.max(...ls.map((x) => x.e));
      const headTime = span(minS, maxE);
      const when = isRegular ? DAYS[d] : fullDate(S.week, d);
      const body = `<div class="u-list">${ls.map((l) =>
        rowBtn(
          l.off ? "circle-x" : "calendar-days",
          GROUPS[l.g].n,
          `${HM(l.s)}–${HM(l.e)} · ${TEACH[l.t].n} · ${ROOMS[l.r]}`,
          readOnly ? "none" : `open:${l.id}`,
          lessonLabel(l) + (readOnly ? "" : I("chevron-left", "icon icon-sm")),
          l.off ? "danger" : ""
        )
      ).join("")}</div>`;
      const foot = `${!phone ? `<button type="button" class="btn" data-variant="tinted" data-a="zoom:${d}">${I("maximize-2")}<span>تكبير يوم ${DAYS[d]}</span></button>` : `<span></span>`}
        <div class="u-f-end"><button type="button" class="btn" data-variant="secondary" data-a="close">إغلاق</button></div>`;
      return box(`${ls.length} حصص متزامنة`, `${when} · ${headTime}`, body, foot);
    },
    menu() {
      const l = L();
      if (!l) return "";
      const when = isRegular ? DAYS[l.d] : fullDate(S.week, l.d);
      const sub = `${when} · ${HM(l.s)}–${HM(l.e)} · ${TEACH[l.t].n} · ${ROOMS[l.r]}`;
      if (l.off) {
        return box(`حصة ${GROUPS[l.g].n}`, sub, `<p class="u-p">هذه الحصة ملغاة.</p>`,
          `<button type="button" class="btn" data-variant="secondary" data-a="close">إغلاق</button><div class="u-f-end"><button type="button" class="btn" data-variant="primary" data-a="restore:${l.id}">إعادة الحصة</button></div>`);
      }
      const note = isRegular ? `<p class="u-p">أي تعديل هنا يُطبّق على الجدول المعتاد كل أسبوع.</p>` : "";
      return box(`حصة ${GROUPS[l.g].n}`, sub,
        note + `<div class="u-list">
          ${rowBtn("clock", "نقلها إلى وقت آخر", "نعرض لك الأوقات المناسبة", "move")}
          ${rowBtn("user", "تغيير المعلّم", `الآن: ${TEACH[l.t].n}`, "teacher")}
          ${rowBtn("door-open", "تغيير الغرفة", `الآن: ${ROOMS[l.r]}`, "room")}
          ${rowBtn("circle-x", "إلغاؤها", "", "cancel", "", "danger")}
        </div>
        ${!isRegular && !isDraftMode() ? `<p class="u-p" style="margin-top:4px"><a href="#" data-a="none" style="color:var(--mb-main-text);font-weight:600;text-underline-offset:3px">فتح صفحة الحصة وسجل الحضور</a></p>` : ""}`
      );
    },
    move() {
      const l = L();
      const opts = activeHours().map(([s, e]) => ({ d: l.d, s, e })).filter((o) => o.s !== l.s);
      const body = `<p class="u-p">الأوقات المتاحة يوم ${DAYS[l.d]}:</p>
        <div class="u-2">${opts.map((o) => `<button type="button" class="btn" data-variant="secondary" data-a="confirmMove:${o.d}:${o.s}:${o.e}">${span(o.s, o.e)}</button>`).join("")}
        <button type="button" class="btn" data-variant="secondary" data-a="confirmMove:${(l.d + 1) % 7}:${l.s}:${l.e}">${DAYS[(l.d + 1) % 7]} ${span(l.s, l.e)}</button></div>`;
      return box(`نقل حصة ${GROUPS[l.g].n}`, `${TEACH[l.t].n} · الآن ${DAYS[l.d]} ${HM(l.s)}–${HM(l.e)}`, body,
        `<button type="button" class="btn" data-variant="secondary" data-a="open:${l.id}">رجوع</button>`);
    },
    teacher() {
      const l = L();
      const q = norm(S.q);
      const rows = TEACH.map((t, i) => ({ t, i })).filter(({ i }) => i !== l.t).filter(({ t }) => !q || norm(t.n + " " + t.k).includes(q));
      const body = `<div class="dv-search">${I("search")}<input type="search" data-find placeholder="ابحث عن معلّم أو مادة" value="${S.q}"></div>
        <div class="u-list">${rows.map(({ t, i }) => rowBtn("user", t.n, t.k, `confirmTeacher:${i}`, `<span class="u-chip" data-tone="present">متفرّغ</span>`)).join("")}</div>`;
      return box("من سيدرّس هذه الحصة؟", `${GROUPS[l.g].n} · ${DAYS[l.d]} ${HM(l.s)}–${HM(l.e)}`, body,
        `<button type="button" class="btn" data-variant="secondary" data-a="open:${l.id}">رجوع</button>`);
    },
    room() {
      const l = L();
      const busy = (i) => weekData().find((x) => !x.off && x.id !== l.id && x.r === i && hit(x, l.d, l.s, l.e));
      const body = `<div class="u-list">${ROOMS.map((r, i) => ({ r, i, b: busy(i) })).filter((x) => x.i !== l.r).sort((a, b) => !!a.b - !!b.b).map(({ r, i, b }) =>
        b ? `<div class="u-row-btn" style="opacity:.65;cursor:default"><span class="u-ic">${I("lock")}</span><span class="u-tx"><b>${r}</b><small>${GROUPS[b.g].n} · ${TEACH[b.t].n} حتى ${HM(b.e)}</small></span><span class="u-chip" data-tone="absent">مشغولة</span></div>`
          : rowBtn("door-open", r, "فارغة في هذا الوقت", `confirmRoom:${i}`, `<span class="u-chip" data-tone="present">فارغة</span>`)
      ).join("")}</div>`;
      return box("في أي غرفة؟", `${GROUPS[l.g].n} · ${DAYS[l.d]} ${HM(l.s)}–${HM(l.e)}`, body,
        `<button type="button" class="btn" data-variant="secondary" data-a="open:${l.id}">رجوع</button>`);
    },
    confirm() {
      const ch = S.pending;
      const l = ch.from;
      const to = ch.to;
      const scopeBlock = (isRegular || isDraftMode())
        ? `<p class="u-p"><strong>التطبيق:</strong> ${isDraftMode() ? "داخل جدول رمضان الجاري إعداده فقط." : "كل أسبوع في الجدول المعتاد ابتداءً من تاريخ السريان."}</p>`
        : `<fieldset class="u-whens"><legend>متى؟</legend>
            <label class="u-when"><input class="radio-input" type="radio" name="sc" value="once" data-a="scope:once"${S.scope === "once" ? " checked" : ""}><span class="u-tx"><b>هذه المرة فقط</b><small>${fullDate(S.week, l.d)}، ثم يعود الجدول كما كان</small></span></label>
            <label class="u-when"><input class="radio-input" type="radio" name="sc" value="weekly" data-a="scope:weekly"${S.scope === "weekly" ? " checked" : ""}><span class="u-tx"><b>كل أسبوع</b><small>ابتداءً من ${fullDate(S.week, to.d ?? l.d)}</small></span></label>
          </fieldset>`;
      const body = `
        <div class="u-ba"><span>كانت</span><b>${DAYS[l.d]} ${span(l.s, l.e)} · ${TEACH[l.t].n} · ${ROOMS[l.r]}</b></div>
        ${ch.kind === "cancel" ? "" : `<div class="u-ba" data-new><span>تصبح</span><b>${DAYS[to.d ?? l.d]} ${span(to.s ?? l.s, to.e ?? l.e)} · ${TEACH[to.t ?? l.t].n} · ${ROOMS[to.r ?? l.r]}</b></div>`}
        ${scopeBlock}
        <label class="check"><input class="check-input" type="checkbox" data-a="notify"${S.notify ? " checked" : ""}><span class="check-mark" aria-hidden="true">${I("check")}</span><span class="check-label">إشعار أولياء أمور ${GROUPS[l.g].n} (${GROUPS[l.g].c} تلميذًا)</span></label>`;
      const verb = ch.kind === "cancel" ? "إلغاء" : "حفظ";
      const label = isRegular ? `${verb} كل أسبوع` : isDraftMode() ? `${verb} في المسوّدة` : `${verb} ${S.scope === "once" ? "هذه المرة فقط" : "كل أسبوع"}`;
      return box(ch.title, "", body,
        `<button type="button" class="btn" data-variant="secondary" data-a="open:${l.id}">رجوع</button><div class="u-f-end"><button type="button" class="btn" data-variant="${ch.kind === "cancel" ? "danger-fill" : "primary"}" data-a="commit">${label}</button></div>`);
    },
    add() {
      const preG = page === "group" ? 0 : (S.by.startsWith("g:") ? +S.by.slice(2) : 0);
      const preT = page === "teacher-record" ? 0 : (S.by.startsWith("t:") ? +S.by.slice(2) : GROUPS[preG].t);
      const body = `<div class="u-2">
        <label class="field"><span class="field-label">المجموعة</span><span class="u-select" style="display:flex"><select style="max-inline-size:none;inline-size:100%">${GROUPS.map((g, i) => `<option${i === preG ? " selected" : ""}>${g.n}</option>`).join("")}</select>${I("chevron-down")}</span></label>
        <label class="field"><span class="field-label">المعلّم</span><span class="u-select" style="display:flex"><select style="max-inline-size:none;inline-size:100%">${TEACH.map((t, i) => `<option${i === preT ? " selected" : ""}>${t.n}</option>`).join("")}</select>${I("chevron-down")}</span></label>
      </div>
      <div class="u-2">
        <label class="field"><span class="field-label">اليوم</span><span class="u-select" style="display:flex"><select style="max-inline-size:none;inline-size:100%">${DAYS.map((d, i) => `<option${i === S.focusDay ? " selected" : ""}>${d}</option>`).join("")}</select>${I("chevron-down")}</span></label>
        <label class="field"><span class="field-label">الغرفة</span><span class="u-select" style="display:flex"><select style="max-inline-size:none;inline-size:100%">${ROOMS.map((r) => `<option>${r}</option>`).join("")}</select>${I("chevron-down")}</span></label>
      </div>
      <p class="u-p">المعلومات الأساسية مملوءة حسب الجدول الذي تتصفحه.</p>`;
      return box(page === "teacher-self" ? "إضافة حصة إضافية" : "إضافة حصة", isRegular ? "تتكرر كل أسبوع في الجدول المعتاد." : "", body,
        `<button type="button" class="btn" data-variant="secondary" data-a="close">إلغاء</button><div class="u-f-end"><button type="button" class="btn" data-variant="primary" data-a="closeToast:أُضيفت الحصة.">حفظ الحصة</button></div>`);
    },
    hours() {
      const hrs = activeHours();
      const body = `<div class="u-hours"><span></span><b>تبدأ في</b><b>تنتهي في</b>${hrs.map(([a, b]) =>
        `<span>${span(a, b)}</span><span class="u-select"><select>${[480, 510, 810, 840, 1080, 1200].map((m) => `<option${m === a ? " selected" : ""}>${HM(m)}</option>`).join("")}</select>${I("chevron-down")}</span><span class="u-select"><select>${[540, 600, 900, 960, 1170, 1260].map((m) => `<option${m === b ? " selected" : ""}>${HM(m)}</option>`).join("")}</select>${I("chevron-down")}</span>`
      ).join("")}</div>`;
      return box("أوقات الحصص", "غيّر الأوقات هنا فتتبعها كل حصص المسوّدة.", body,
        `<button type="button" class="btn" data-variant="secondary" data-a="close">رجوع</button><div class="u-f-end"><button type="button" class="btn" data-variant="primary" data-a="closeToast:حُدّثت أوقات الحصص.">تطبيق</button></div>`);
    },
  };

  // Unified toolbar (matching PR #196 .of-week-nav, removing verbose range text)
  const renderToolbar = () => {
    const showFilter = page === "office" || page === "regular" || page === "draft";
    const isCurrent = S.week === 0;
    const filterHtml = showFilter ? `<label class="u-select" aria-label="عرض جدول">
      <select data-c="by">
        <option value="all"${S.by === "all" ? " selected" : ""}>كل المدرسة</option>
        <optgroup label="المجموعات">${GROUPS.map((g, i) => `<option value="g:${i}"${S.by === `g:${i}` ? " selected" : ""}>${g.n}</option>`).join("")}</optgroup>
        <optgroup label="المعلّمون">${TEACH.map((t, i) => `<option value="t:${i}"${S.by === `t:${i}` ? " selected" : ""}>${t.n}</option>`).join("")}</optgroup>
        <optgroup label="الغرف">${ROOMS.map((r, i) => `<option value="r:${i}"${S.by === `r:${i}` ? " selected" : ""}>${r}</option>`).join("")}</optgroup>
      </select>${I("chevron-down")}
    </label>` : page === "group" ? `<label class="u-select" aria-label="نسخة الجدول">
      <select data-c="ver">
        <option value="live"${S.version === "live" ? " selected" : ""}>الجدول الحالي</option>
        <option value="draft"${S.version === "draft" ? " selected" : ""}>مسوّدة رمضان</option>
      </select>${I("chevron-down")}
    </label>` : "";

    const modeSeg = `<div class="u-seg" role="group" aria-label="طريقة العرض">
      <button type="button" data-a="mode:week" aria-pressed="${S.mode === "week"}">${I("layers")}<span>الأسبوع</span></button>
      <button type="button" data-a="mode:focus" aria-pressed="${S.mode === "focus"}">${I("maximize-2")}<span>تركيز يوم</span></button>
    </div>`;

    const monthTag = !isCurrent && showWeekNav ? `<span class="u-month-tag">${weekMonthTag(S.week)}</span>` : "";
    const metaTag = isRegular ? `<span class="u-meta-note">${BASE.filter((x) => !x.off).length} حصة متكررة · ${GROUPS.length} مجموعة</span>`
      : page === "draft" ? `<button type="button" class="btn" data-variant="secondary" data-a="hours" style="min-block-size:40px;padding-inline:12px">${I("clock")}<span>أوقات الحصص</span></button>` : "";

    const weekNav = showWeekNav ? `<nav class="of-week-nav" aria-label="التنقل بين الأسابيع">
      <button type="button" class="of-week-btn" data-a="wk:-1">${I("arrow-right")}<span>الأسبوع السابق</span></button>
      <button type="button" class="of-week-btn" data-a="wk:0"${isCurrent ? ' aria-current="true"' : ""}>هذا الأسبوع</button>
      <button type="button" class="of-week-btn" data-a="wk:1"><span>الأسبوع التالي</span>${I("arrow-left")}</button>
    </nav>` : "";

    return `<div class="u-bar">
      <div class="u-bar-start">${filterHtml}${modeSeg}${monthTag}</div>
      <div class="u-bar-end">${metaTag}${weekNav}</div>
    </div>`;
  };

  const renderLessonCard = (y, { l, i, n, w }) => {
    const top = y.at(l.s), height = Math.max(28, y.at(l.e) - y.at(l.s));
    const widthPct = (w * 100) / n;
    const startPct = (i * 100) / n;
    const showTime = n <= 3 || height >= 54;
    const mark = l.off ? `<em data-tone="absent">ملغاة</em>` : l.extra ? `<em data-tone="extra">إضافية</em>` : l.mod ? `<em>${l.mod}</em>` : "";
    const sub = page === "teacher-record" || page === "teacher-self"
      ? `<span>${ROOMS[l.r]}</span>`
      : page === "room" ? `<span>${TEACH[l.t].n}</span>`
      : `<span>${TEACH[l.t].n} · ${ROOMS[l.r]}</span>`;
    const tooltip = `${GROUPS[l.g].n} · ${HM(l.s)}–${HM(l.e)} · ${TEACH[l.t].n} · ${ROOMS[l.r]}`;
    return `<button type="button" class="u-lesson"${n > 4 ? " data-tight" : ""}${l.off ? " data-cancelled" : ""}${S.hl.includes(l.id) ? " data-hl" : ""}${!readOnly && !l.off ? ` data-drag="${l.id}"` : ""}
      data-a="${readOnly ? "none" : `open:${l.id}`}" title="${tooltip}"
      style="top:${top}px;height:${height}px;inset-inline-start:${startPct}%;inline-size:${widthPct}%">
      <span><strong>${GROUPS[l.g].n}</strong>${mark}${showTime ? `<bdi dir="ltr">${HM(l.s)}–${HM(l.e)}</bdi>` : ""}${sub}</span>
      ${!readOnly && !l.off ? `<i class="u-grip" aria-hidden="true"></i>` : ""}
    </button>`;
  };

  const renderClusterCard = (y, grp) => {
    const s = Math.min(...grp.map((x) => x.s));
    const e = Math.max(...grp.map((x) => x.e));
    const top = y.at(s), height = Math.max(66, y.at(e) - y.at(s));
    const ids = grp.map((x) => x.id).join(",");
    const hasMod = grp.some((x) => x.mod && !x.off);
    const hasOff = grp.some((x) => x.off);
    const hasExtra = grp.some((x) => x.extra);
    const dots = `${hasMod ? '<i class="u-dot" title="معدّلة"></i>' : ""}${hasOff ? '<i class="u-dot" data-tone="absent" title="ملغاة"></i>' : ""}${hasExtra ? '<i class="u-dot" data-tone="present" title="إضافية"></i>' : ""}`;
    const showMax = height >= 92 ? 2 : 1;
    const names = grp.slice(0, showMax).map((x) => `<span>${GROUPS[x.g].n}</span>`).join("");
    const more = grp.length > showMax ? `<span class="u-cl-more">+${grp.length - showMax} أخرى</span>` : "";
    return `<button type="button" class="u-cluster" data-a="cluster:${ids}"
      title="${grp.length} حصص متزامنة · ${HM(s)}–${HM(e)}"
      style="top:${top}px;height:${height}px;inset-inline-start:1px;inline-size:calc(100% - 2px)">
      <span>
        <div class="u-cl-head"><span class="u-cl-badge">${grp.length} حصص</span><span class="u-cl-dots">${dots}</span></div>
        <bdi class="u-cl-time" dir="ltr">${HM(s)}–${HM(e)}</bdi>
        <div class="u-cl-list">${names}${more}</div>
      </span>
    </button>`;
  };

  const renderCalendar = () => {
    const y = scale();
    const lsAll = weekData().filter(seen);
    const byDay = DAYS.map((_, d) => lsAll.filter((l) => l.d === d));
    const focusMode = S.mode === "focus";
    const focused = S.focusDay;
    const isThin = (d) => focusMode && d !== focused;

    const cols = DAYS.map((_, d) => {
      if (!focusMode) return "minmax(100px,1fr)";
      if (d === focused) return "minmax(460px,1fr)";
      return "60px";
    }).join(" ");

    const heads = DAYS.map((name, d) => {
      const cnt = byDay[d].length;
      const today = !isRegular && page !== "draft" && S.week === 0 && d === TODAY_IDX;
      const rest = d === 6 && cnt === 0;
      const zoomed = focusMode && d === focused;
      const thin = isThin(d);
      const sd = shortDate(S.week, d);
      const dNum = dayDate(S.week, d).day;
      const cntPill = cnt ? `<span class="u-cnt">${cnt}</span>` : "";
      if (thin) {
        return `<div class="u-dh u-dh-thin"${today ? " data-today" : ""}${rest ? " data-rest" : ""}>
          <button type="button" data-a="zoom:${d}" aria-label="تركيز يوم ${name}">
            <span class="u-dh-top">${DAYS_SHORT[d]}</span>
            <span class="u-dh-date">${isRegular ? cntPill || "—" : dNum}</span>
          </button>
        </div>`;
      }
      return `<div class="u-dh"${today ? " data-today" : ""}${rest ? " data-rest" : ""}${zoomed ? " data-zoomed" : ""}>
        <button type="button" data-a="toggleDay:${d}" aria-label="${zoomed ? "العودة لعرض الأسبوع" : `تركيز يوم ${name}`}">
          <span class="u-dh-top"><span>${name}</span>${I(zoomed ? "minimize-2" : "maximize-2", "icon icon-sm u-zoom-ic")}</span>
          <span class="u-dh-sub">
            ${isRegular ? "" : `<span>${sd}</span>`}
            ${today ? `<span>اليوم</span>` : ""}
            ${cntPill}
            ${zoomed ? `<span class="u-dh-hint">عودة للأسبوع</span>` : ""}
          </span>
        </button>
      </div>`;
    }).join("");

    const hours = activeHours();
    const edge = [[y.lo, y.lo], ...hours, [y.hi, y.hi]];
    const shut = edge.slice(1).map((p, i) => [edge[i][1], p[0]]).filter(([a, b]) => b > a);

    const body = DAYS.map((_, d) => {
      const ls = byDay[d];
      const thin = isThin(d);
      const rest = d === 6 && ls.length === 0;
      let inner = "";
      if (thin) {
        inner = lanes(ls).map(({ l, i, n, w }) => {
          const top = y.at(l.s), height = Math.max(12, y.at(l.e) - y.at(l.s));
          return `<i class="u-bar1"${l.off ? " data-cancelled" : ""}${S.hl.includes(l.id) ? " data-hl" : ""} style="top:${top}px;height:${height}px;inset-inline-start:${(i * 100) / n}%;inline-size:${(w * 100) / n}%">${n === 1 ? GROUPS[l.g].n.split(" ")[0] : ""}</i>`;
        }).join("");
      } else if (focusMode) {
        inner = lanes(ls).map((x) => renderLessonCard(y, x)).join("");
      } else {
        // Whole-Week Overview: 1-2 overlapping lessons show cards; 3+ become a cluster card
        inner = overlapGroups(ls).map((grp) => {
          const laned = lanes(grp);
          const peak = Math.max(...laned.map((x) => x.n));
          if (peak >= 3) return renderClusterCard(y, grp);
          return laned.map((x) => renderLessonCard(y, x)).join("");
        }).join("");
      }

      // Teacher unavailable band (07:30-13:30 shaded on teacher-record for demo realism)
      const unavail = page === "teacher-record" && (d === 0 || d === 2 || d === 6)
        ? `<div class="u-unavail" style="top:${y.at(y.lo)}px;height:${y.at(840) - y.at(y.lo)}px" title="غير متاح"></div>` : "";
      const nowLine = !isRegular && page !== "draft" && S.week === 0 && d === TODAY_IDX
        ? `<div class="u-now" style="top:${y.at(735)}px"></div>` : "";

      return `<section class="u-day"${rest ? " data-rest" : ""}${thin ? ' data-thin data-a="zoom:' + d + '"' : ""} data-day="${d}" aria-label="${DAYS[d]}">
        ${shut.map(([a, b]) => `<div class="u-shut" style="top:${y.at(a)}px;height:${y.at(b) - y.at(a)}px"></div>`).join("")}
        ${unavail}
        <div class="u-in">${inner}</div>
        ${nowLine}
      </section>`;
    }).join("");

    const ticks = [];
    for (let m = Math.ceil(y.lo / 60) * 60; m < y.hi; m += 60) ticks.push(m);

    return `<div class="u-scroll">
      <div class="u-cal"${focusMode ? ` data-focus="${focused}"` : ""} style="grid-template-columns:54px ${cols}">
        <div class="u-corner">الوقت</div>${heads}
        <div class="u-ax" style="height:${y.h}px">${ticks.map((m) => `<span style="top:${y.at(m)}px">${HM(m)}</span>`).join("")}</div>
        ${body}
        <div class="u-lines" style="height:${y.h}px">${ticks.map((m) => `<i style="top:${y.at(m)}px"></i>`).join("")}</div>
      </div>
    </div>`;
  };

  const renderFooterLegend = () => {
    const modeHint = S.mode === "focus"
      ? `عرض مركّز ليوم ${DAYS[S.focusDay]} · اضغط على أي يوم جانبي للانتقال إليه أو على «الأسبوع» للعودة`
      : readOnly
        ? "اضغط على أي يوم لتكبير تفاصيله"
        : "اضغط على حصة لتغييرها أو على بطاقة مجمّعة لعرض كل الحصص وتكبير اليوم";
    return `<div class="u-foot">
      <span>${modeHint}</span>
      <span class="u-legend">
        <span class="u-leg-i"><i class="u-swatch"></i>حصة</span>
        <span class="u-leg-i"><i class="u-swatch" data-k="cluster"></i>٣+ حصص متزامنة</span>
        <span class="u-leg-i"><i class="u-swatch" data-k="shut"></i>خارج أوقات الحصص</span>
        ${page === "teacher-record" ? `<span class="u-leg-i"><i class="u-swatch" data-k="unavail"></i>غير متاح</span>` : ""}
      </span>
    </div>`;
  };

  const renderWeb = () => {
    let hTitle = "الجدول", hSub = "", hActs = "", tabsHtml = "", extraTop = "";
    if (page === "office") {
      tabsHtml = `<nav class="u-tabs"><a class="tab" href="#" aria-current="page">الأسبوع</a><a class="tab" href="#">الأنشطة</a><a class="tab" href="#">العطل والإغلاق</a><a class="tab" href="#">النسخ والمسوّدات</a></nav>`;
      hActs = `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-md")}<span>إضافة حصة</span></button><button type="button" class="hdr-btn header-action" data-a="none">${I("calendar", "icon icon-md")}<span>إعداد جدول جديد</span></button></div>`;
    } else if (page === "group") {
      hTitle = "الأولى أ";
      hSub = "16 تلميذًا · أمينة بن علي · قاعة 1";
      tabsHtml = `<nav class="u-tabs"><a class="tab" href="#">الطلاب</a><a class="tab" href="#" aria-current="page">الجدول</a><a class="tab" href="#">متابعة الحصص</a></nav>`;
      hActs = `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-md")}<span>إضافة حصة</span></button></div>`;
    } else if (page === "teacher-record") {
      hTitle = "أمينة بن علي";
      hSub = "معلّمة الحفظ والتجويد · 3 مجموعات";
      tabsHtml = `<nav class="u-tabs"><a class="tab" href="#">الملف</a><a class="tab" href="#" aria-current="page">الجدول</a><a class="tab" href="#">المجموعات</a></nav>`;
      hActs = `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-md")}<span>إضافة حصة</span></button></div>`;
    } else if (page === "room") {
      hTitle = "قاعة 1";
      hSub = "الطابق الأرضي · السعة 20 تلميذًا";
      tabsHtml = `<nav class="u-tabs"><a class="tab" href="#">المعلومات</a><a class="tab" href="#" aria-current="page">الجدول</a><a class="tab" href="#">العتاد</a></nav>`;
      hActs = `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-md")}<span>إضافة حصة</span></button></div>`;
    } else if (page === "regular") {
      hTitle = "الجدول المعتاد";
      hSub = "الحصص الأسبوعية المتكررة لكل المدرسة";
      tabsHtml = `<nav class="u-tabs"><a class="tab" href="#">الأسبوع</a><a class="tab" href="#">الأنشطة</a><a class="tab" href="#">العطل والإغلاق</a><a class="tab" href="#" aria-current="page">النسخ والمسوّدات</a></nav>`;
      hActs = `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-md")}<span>إضافة حصة</span></button><button type="button" class="hdr-btn header-action" data-a="none">${I("calendar", "icon icon-md")}<span>إعداد جدول جديد</span></button></div>`;
    } else if (page === "draft") {
      hTitle = "جدول رمضان (مسوّدة)";
      hSub = "من 8 فيفري إلى 9 مارس 2027 · لا يراه أحد قبل النشر";
      hActs = `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="closeToast:تم نشر جدول رمضان."><span>مراجعة ونشر</span></button><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-md")}<span>إضافة حصة</span></button></div>`;
      extraTop = `<div class="u-draft-banner"><div><strong>التعديلات في هذه المسوّدة: 3</strong><small>الأوقات معدّلة مؤقتًا لفترة رمضان. اضغط على أي حصة لتعديلها مباشرة.</small></div><button type="button" class="btn" data-variant="secondary" data-a="hours">تغيير أوقات الحصص</button></div>`;
    } else if (page === "teacher-self") {
      hTitle = "جدولي";
      hSub = "أمينة بن علي · عرض للقراءة فقط";
      hActs = `<div class="page-actions band-actions"><button type="button" class="hdr-btn header-action" data-a="add">${I("plus", "icon icon-md")}<span>إضافة حصة إضافية</span></button></div>`;
    } else if (page === "guardian") {
      hTitle = "الجدول";
      hSub = "مواعيد أبنائك هذا الأسبوع";
      extraTop = `<div class="u-versions"><button type="button" class="u-pill-tab" data-a="child:0" aria-current="${S.child === 0}">آدم (الأولى أ)</button><button type="button" class="u-pill-tab" data-a="child:1" aria-current="${S.child === 1}">سارة (الحفظ الميسّر)</button></div>`;
    }

    return `<header class="page-header band lattice">
        <div class="page-titles band-titles"><h1 class="page-title t-title">${hTitle}</h1>${hSub ? `<p class="page-sub">${hSub}</p>` : ""}</div>
        ${hActs}
      </header>
      ${tabsHtml}
      ${extraTop}
      <section class="of-panel">
        ${renderToolbar()}
        ${renderCalendar()}
        ${renderFooterLegend()}
      </section>`;
  };

  // Phone layout (Android + iPhone parity)
  const renderPhone = () => {
    const status = `<div class="ph-st"><span>09:15</span><span>●●●</span></div>`;
    const title = page === "group" ? "الأولى أ" : page === "regular" ? "الجدول المعتاد" : page === "guardian" ? "الجدول" : "جدولي";
    const back = page === "group" || page === "regular";
    const addBtn = !readOnly ? `<button type="button" class="icon-btn" data-a="add" aria-label="إضافة حصة">${I("plus", "icon icon-lg")}</button>` : "";
    const bar = `<header class="ph-app">${back ? `<button type="button" class="icon-btn" data-a="none" aria-label="رجوع">${I("arrow-right", "icon icon-lg")}</button>` : ""}<h1>${title}</h1>${addBtn}</header>`;

    const weekNav = showWeekNav ? `<nav class="of-week-nav" aria-label="الأسابيع">
      <button type="button" class="of-week-btn" data-a="wk:-1">${I("arrow-right")}<span>السابق</span></button>
      <button type="button" class="of-week-btn" data-a="wk:0"${S.week === 0 ? ' aria-current="true"' : ""}>هذا الأسبوع</button>
      <button type="button" class="of-week-btn" data-a="wk:1"><span>التالي</span>${I("arrow-left")}</button>
    </nav>` : "";

    const childSwitch = page === "guardian"
      ? `<div class="u-versions"><button type="button" class="u-pill-tab" data-a="child:0" aria-current="${S.child === 0}">آدم</button><button type="button" class="u-pill-tab" data-a="child:1" aria-current="${S.child === 1}">سارة</button></div>`
      : "";

    const lsAll = weekData().filter(seen);
    const daysStrip = `<div class="ph-days">${DAYS.map((_, d) => {
      const cnt = lsAll.filter((l) => l.d === d).length;
      const isToday = !isRegular && S.week === 0 && d === TODAY_IDX;
      return `<button type="button" data-a="pday:${d}"${isToday ? " data-today" : ""}${S.phoneDay === d ? ' aria-current="true"' : ""}>
        <span>${DAYS_SHORT[d]}</span>
        <b>${isRegular ? (cnt || "—") : dayDate(S.week, d).day}</b>
        ${!isRegular ? `<span class="ph-dc">${cnt ? `${cnt}` : "·"}</span>` : ""}
      </button>`;
    }).join("")}</div>`;

    const dayLessons = lsAll.filter((l) => l.d === S.phoneDay);
    const rows = dayLessons.length
      ? dayLessons.map((l) => `<button type="button" class="ph-row" data-a="${readOnly ? "none" : `open:${l.id}`}"${l.off ? " data-cancelled" : ""}>
          ${span(l.s, l.e)}
          <span class="u-tx"><b>${GROUPS[l.g].n}</b><small>${TEACH[l.t].n} · ${ROOMS[l.r]}</small></span>
          ${lessonLabel(l)}${!readOnly ? I("chevron-left") : ""}
        </button>`).join("")
      : `<p class="u-p" style="padding:18px;text-align:center">لا توجد حصص هذا اليوم.</p>`;

    const navItems = readOnly && page === "guardian"
      ? [["house", "الرئيسية"], ["clipboard-check", "الحضور"], ["calendar-days", "الجدول"], ["message-circle", "الرسائل"]]
      : readOnly
        ? [["house", "الرئيسية"], ["calendar-days", "جدولي"], ["users", "مجموعاتي"], ["message-circle", "الرسائل"]]
        : [["house", "الرئيسية"], ["sun", "اليوم"], ["camera", "المسح"], ["message-circle", "الرسائل"], ["layout-grid", "المدرسة"]];
    const activeTab = readOnly ? (page === "guardian" ? "الجدول" : "جدولي") : "المدرسة";
    const bottom = `<nav class="ph-nav">${navItems.map(([ic, t]) => `<span${t === activeTab ? ' aria-current="page"' : ""}><i>${I(ic, "icon icon-md")}</i>${t}</span>`).join("")}</nav>`;

    const monthTag = !isRegular && S.week !== 0 ? `<p class="u-p" style="margin-top:-2px">${weekMonthTag(S.week)}</p>` : "";
    return `${status}${bar}<div class="ph-top">${weekNav}${childSwitch}${daysStrip}</div>
      <div class="ph-sc">${monthTag}<div class="ph-card">${rows}</div>
      <p class="u-p">${isRegular ? "تُطبّق التعديلات كل أسبوع." : readOnly ? "مواعيد أبنائك وحالات التغيير." : "اضغط على حصة لتغيير الوقت أو المعلّم أو الغرفة."}</p></div>${bottom}`;
  };

  const renderToast = () => S.toast ? `<div class="u-toast"><div class="toast" role="status"><span>${S.toast}</span>${S.changes.length ? `<button type="button" class="toast-undo" data-a="undo">تراجع</button>` : ""}</div></div>` : "";

  const render = () => {
    root.innerHTML = (phone ? renderPhone() : renderWeb()) + (dialogs[S.step]?.() || "") + renderToast();
  };

  const act = (raw) => {
    const [k, ...rest] = raw.split(":");
    const arg = rest.join(":");
    if (k === "none") return;
    if (k === "close") { S.step = ""; S.pending = null; return; }
    if (k === "closeToast") { S.step = ""; S.toast = arg; return; }
    if (k === "mode") { S.mode = arg; if (arg === "focus" && S.focusDay == null) S.focusDay = TODAY_IDX; return; }
    if (k === "zoom") { S.mode = "focus"; S.focusDay = +arg; S.step = ""; return; }
    if (k === "toggleDay") {
      if (S.mode === "focus" && S.focusDay === +arg) S.mode = "week";
      else { S.mode = "focus"; S.focusDay = +arg; }
      return;
    }
    if (k === "wk") { S.week = arg === "0" ? 0 : S.week + +arg; S.hl = []; return; }
    if (k === "pday") { S.phoneDay = +arg; return; }
    if (k === "child") { S.child = +arg; return; }
    if (k === "ver") { S.version = arg; return; }
    if (k === "cluster") { S.clusterIds = arg.split(","); S.step = "cluster"; return; }
    if (k === "open") { S.id = arg; S.step = "menu"; return; }
    if (k === "move") { S.step = "move"; return; }
    if (k === "teacher") { S.q = ""; S.step = "teacher"; return; }
    if (k === "room") { S.step = "room"; return; }
    if (k === "add") { S.step = "add"; return; }
    if (k === "hours") { S.step = "hours"; return; }
    if (k === "cancel") {
      S.pending = { kind: "cancel", title: `إلغاء حصة ${GROUPS[L().g].n}`, from: L(), to: null };
      S.scope = isRegular ? "weekly" : "once"; S.step = "confirm"; return;
    }
    if (k === "confirmMove") {
      const [d, s, e] = rest.map(Number);
      S.pending = { kind: "move", title: `نقل حصة ${GROUPS[L().g].n}`, from: L(), to: { d, s, e } };
      S.scope = isRegular ? "weekly" : "once"; S.step = "confirm"; return;
    }
    if (k === "confirmTeacher") {
      S.pending = { kind: "teacher", title: `تغيير المعلّم لـ ${GROUPS[L().g].n}`, from: L(), to: { t: +arg } };
      S.scope = isRegular ? "weekly" : "once"; S.step = "confirm"; return;
    }
    if (k === "confirmRoom") {
      S.pending = { kind: "room", title: `تغيير الغرفة لـ ${GROUPS[L().g].n}`, from: L(), to: { r: +arg } };
      S.scope = isRegular ? "weekly" : "once"; S.step = "confirm"; return;
    }
    if (k === "scope") { S.scope = arg; return; }
    if (k === "notify") { S.notify = !S.notify; return; }
    if (k === "commit") {
      const ch = S.pending;
      S.changes.push({ week: S.week, scope: (isRegular || isDraftMode()) ? "weekly" : S.scope, items: [{ id: ch.from.id, to: ch.to }] });
      S.hl = [ch.from.id];
      S.toast = isRegular ? "حُدّث الجدول المعتاد." : isDraftMode() ? "حُفظ في مسوّدة رمضان." : "تم التغيير.";
      S.step = ""; S.pending = null; return;
    }
    if (k === "restore") {
      S.changes.push({ week: S.week, scope: "once", items: [{ id: arg, to: { off: false } }] });
      S.toast = "أُعيدت الحصة."; S.step = ""; return;
    }
    if (k === "undo") {
      S.changes.pop(); S.hl = []; S.toast = "عاد الجدول كما كان."; return;
    }
  };

  root.addEventListener("click", (ev) => {
    const b = ev.target.closest("[data-a]");
    if (!b) return;
    if (b.classList.contains("u-scrim") && ev.target !== b) return;
    if (b.tagName === "A") ev.preventDefault();
    act(b.dataset.a);
    render();
  });
  root.addEventListener("change", (ev) => {
    if (ev.target.dataset.c === "by") {
      S.by = ev.target.value;
      // Switch cleanly to full Week Overview when filtering to a single subject
      if (S.by !== "all") S.mode = "week";
      render();
    } else if (ev.target.dataset.c === "ver") {
      S.version = ev.target.value;
      render();
    }
  });
  root.addEventListener("input", (ev) => {
    if (ev.target.matches("[data-find]")) {
      S.q = ev.target.value;
      render();
      const inp = root.querySelector("[data-find]");
      if (inp) { inp.focus(); inp.setSelectionRange(99, 99); }
    }
  });
  document.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape" && S.step) { S.step = ""; S.pending = null; render(); }
  });

  render();
}
