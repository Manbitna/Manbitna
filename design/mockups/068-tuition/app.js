const steps = {
  month: [
    "Monthly desk",
    "Find a pupil or payer. Open a row to see the account, or collect directly.",
  ],
  prep: [
    "Set fees",
    "Preview February charges by class. Existing charges stay untouched.",
  ],
  account: [
    "Payer account",
    "One payer covers three children. Review each balance before allocating a payment.",
  ],
  pay: [
    "Take payment",
    "Drag the slider or type an exact amount. Choose a sibling or tap the last child’s name to add them.",
  ],
  journal: [
    "Reconcile",
    "Compare cash with transfers. Open a payment to reprint or reverse it.",
  ],
  reminders: [
    "Reminders",
    "Each row is one pupil. Print pending slips together. The example uses simulated delivery dates.",
  ],
  paper: [
    "Print flyers",
    "Filter pending reminders by class or select pupils. Confirm printing to update the list.",
  ],
  message: [
    "Payer preview",
    "Compare email and notification copy. No messages leave this demo.",
  ],
};
const frames = [...document.querySelectorAll("iframe")];
const role = document.querySelector("#role");
const director = () => !role.selectedIndex;
const school = "مدرسة النور النموذجية";
const groups = ["الأولى أ", "الثانية ب", "الثالثة أ"];
const pupils = [
  ["ريم منصوري", 0, "سمير منصوري", 2000],
  ["يوسف بن علي", 0, "بلا حساب", 0],
  ["آدم منصوري", 1, "سمير منصوري", 0],
  ["سلمى بوخاري", 1, "بلا حساب", 0],
  ["سارة منصوري", 2, "سمير منصوري", 3500],
  ["أنس قادري", 2, "بلا حساب", 0],
  ["هدى رحماني", 0, "بلا حساب", 1000],
  ["مريم بلال", 2, "بلا حساب", 0],
  ["مالك مراد", 1, "ياسين مراد", 5000],
  ["إياد سعدي", 0, "مريم سعدي", 5000],
  ["لينا بلقاسم", 1, "علي بلقاسم", 5000],
  ["نور زروقي", 2, "عمر زروقي", 5000],
  ["موسى حداد", 0, "جميلة حداد", 5000],
  ["رنا عثمان", 1, "هشام عثمان", 5000],
  ["علي عباس", 2, "خالد عباس", 5000],
  ["كوثر سالم", 0, "أمين سالم", 5000],
  ["آية عمار", 1, "عادل عمار", 5000],
  ["مهدي يزيد", 2, "فاطمة يزيد", 5000],
].map(([name, g, payer, paid], id) => ({
  name,
  g,
  payer,
  paid,
  id,
  fee: 5000,
}));
const roster = pupils.slice();
const journal = pupils
  .filter((x) => x.paid)
  .map((x, i) => ({
    n: 142 - i,
    date: "2027-01-0" + Math.max(1, 8 - i),
    cash: i % 3 !== 1,
    amount: x.paid,
    lines: [[x.id, x.paid]],
    credit: 0,
  }));
const offline = (x) => x.payer === "بلا حساب";
const due = (x) => x.fee - x.paid;
const sum = (a) => a.reduce((s, n) => s + n, 0);
const da = (n) => `<bdi>${n.toLocaleString("fr-FR")} دج</bdi>`;
const icon = (i) =>
  `<svg class="icon icon-md" aria-hidden="true"><use href="#i-${i}"/></svg>`;
const btn = (a, t, c = "") =>
  `<button class="${c}" data-act="${a}">${t}</button>`;
const primary = (a, t) => btn(a, t, "solid");
function iconButton(action, label, name, cls = "") {
  const glyph =
    name === "percent"
      ? '<svg class="icon icon-md" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M5 19 19 5"/><circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="18" r="2.5"/></svg>'
      : icon(name);
  return `<button type="button" class="icon-control ${cls}" data-act="${action}" title="${safe(label)}" aria-label="${safe(label)}">${glyph}</button>`;
}
const row = (a, b) => `<div class="line"><div>${a}</div>${b}</div>`;
const box = (s) => `<section class="panel">${s}</section>`;
const options = (a, v) =>
  a
    .map(
      (x, i) =>
        `<option value="${i}" ${i == v ? "selected" : ""}>${x}</option>`,
    )
    .join("");
let page = location.hash === "#reminders" ? "reminders" : "month",
  id = 0,
  filter = 0,
  group = 0,
  q = "",
  modal = "",
  selected = new Set(),
  printed = new Set(),
  schedule = [1, 10, 20],
  payment = journal[0],
  draft,
  notice = "",
  feb = {};
const pupil = () => pupils[id];
const owner = (x) => (offline(x) ? x.name : x.payer);
const family = () => pupils.filter((x) => owner(x) === owner(pupil()));
const eligible = () => roster.filter((x) => due(x) > 0);
const paper = () =>
  eligible()
    .filter(offline)
    .sort((a, b) => a.g - b.g);
const electronicLog = new Map([
  ["سمير منصوري", { status: 2, date: "1 جانفي" }],
]);
const days = () => schedule.join("، ");
const normalize = (s) =>
  s.replace(/[أإآ]/g, "ا").replace(/ة/g, "ه").replace(/[ً-ْ]/g, "");
function studentPicker() {
  return `<div class="student-picker">
 <h2 id="picker-title">اختر الطالب</h2><small>رسوم ${months[2]}</small>
 <div class="picker-filters">
 <div class="dv-search">${icon("search")}<input type="search" id="student-search" aria-label="اسم الطالب أو الدافع" placeholder="اسم الطالب أو الدافع"></div>
 <select id="student-class" aria-label="القسم">${options(["كل الأقسام", ...groups], 0)}</select>
 </div>
 <div class="picker-columns"><span>الطالب</span><span>المتبقي</span></div>
 <div class="charge-picker" aria-live="polite">${studentRows("", 0)}</div></div>`;
}
function studentRows(query, groupId) {
  const term = normalize(query.trim());
  const matches = pupils.filter(
    (x) =>
      due(x) > 0 &&
      (!groupId || x.g === groupId - 1) &&
      normalize(x.name + " " + (offline(x) ? "" : x.payer)).includes(term),
  );
  return (
    matches
      .map(
        (
          x,
        ) => `<div class="line"><div><b>${x.name}</b><small>${[groups[x.g], x.kind, offline(x) ? "" : x.payer].filter(Boolean).join(" · ")}</small></div>
 <strong>${da(due(x))}</strong>${iconButton("collect:" + x.id, "تحصيل رسوم " + chargeLabel(x) + "، " + due(x) + " دج", "banknote")}</div>`,
      )
      .join("") ||
    `<p>${query || groupId ? "لا توجد رسوم مستحقة تطابق البحث." : "لا توجد رسوم مستحقة."}</p>`
  );
}
function filterStudents(d) {
  const query = d.querySelector("#student-search").value;
  const groupId = +d.querySelector("#student-class").value;
  const rows = studentRows(query, groupId);
  for (const frame of frames) {
    const picker = frame.contentDocument.querySelector(".student-picker");
    if (!picker) continue;
    if (frame.contentDocument !== d) {
      picker.querySelector("#student-search").value = query;
      picker.querySelector("#student-class").value = groupId;
    }
    const list = picker.querySelector(".charge-picker");
    list.innerHTML = rows;
    list.scrollTop = 0;
  }
}
function month() {
  const all = billingRows(),
    paid = sum(all.map((x) => x.paid)),
    total = sum(all.map((x) => x.fee)),
    pct = total ? Math.round((paid / total) * 100) : 0;
  if (billing !== 2) {
    const stats = [
      ["الرسوم", total],
      ["المحصّل", paid],
      ["المتبقي", total - paid],
    ];
    return (
      periodBar() +
      `<section class="period-summary">
 <b>${billing === 3 ? "رسوم الشهر المقبل" : icon("lock") + " شهر مقفل"}</b>
 <dl>${stats.map(([label, amount]) => `<div><dt>${label}</dt><dd>${da(amount)}</dd></div>`).join("")}</dl>
 </section>` +
      dataView()
    );
  }
  const left = paper().filter((x) => !printed.has(x.id)).length;
  return (
    periodBar() +
    `<div class="summary">${box(`${row("المحصّل من رسوم جانفي", `<strong>${pct}٪</strong>`)}<h2>${da(paid)} <small>من ${da(total)}</small></h2><progress max="${total || 1}" value="${paid}"></progress><div>متبقٍّ ${da(total - paid)} · عدد الطلاب ${eligible().length}</div>`)}
 ${box(row(`<b>${icon("printer")} التذكيرات الورقية</b><small>${left ? `بانتظار الطباعة · ${left}` : "اكتملت الطباعة"}</small>`, btn(left ? "paper" : "reminders", "عرض القائمة", "soft")) + row(`<b>${icon("bell")} التذكيرات الإلكترونية</b><small>عدد الطلاب · ${eligible().filter((x) => !offline(x)).length}</small>`, btn("reminders", "التفاصيل")))}</div>
 ${dataView()}`
  );
}
function reminders() {
  if (billing !== 2) return periodBar() + box("الشهر مقفل. توقّفت التذكيرات.");
  const next = schedule.find((day) => day > Number(today.slice(-2)));
  const upcoming = next
    ? `التذكير التلقائي القادم · ${next} جانفي`
    : "لا توجد تذكيرات تلقائية أخرى هذا الشهر";
  const scheduled = eligible().some((x) => !offline(x));
  return (
    periodBar() +
    `<div class="context-line">${icon("calendar")}${scheduled ? upcoming : "لا توجد تذكيرات إلكترونية مستحقة"}<small>${scheduled && next ? "يصل للدافع بريد وإشعار واحد لجميع أبنائه إذا بقي مبلغ مستحق." : ""}</small></div>` +
    dataView()
  );
}
function entries(a) {
  return (
    a
      .map((z) =>
        row(
          `<b>${pupils[z.lines[0][0]].name}${z.lines.length > 1 ? " وآخرون" : ""}</b> · ${da(z.amount)}<small><bdi>${z.date}</bdi> · ${z.cash ? "نقدًا" : "تحويل"} ${z.credit ? " · رصيد " + da(z.credit) : ""}${z.reason ? " · ملغاة" : ""}</small>`,
          btn("receipt:" + z.n, "وصل " + z.n),
        ),
      )
      .join("") || "لا توجد دفعات."
  );
}
const copy =
  "نرجو منكم التفضّل بزيارة مكتب المالية بالمدرسة لتسديد رسوم شهر جانفي 2027. إن كنتم قد سدّدتم الرسوم، فشكرًا لكم وتجاهلوا هذا التذكير.";
const schoolMark =
  '<svg class="mark" viewBox="7 13 50 45"><path fill="#0f5a50" d="M7 13c9 0 17.2 4 23.5 10.1v5.1C25.1 31.7 21 36.3 21 42v8.1C16.9 47.4 12.2 46 7 46V13Zm50 0c-9 0-17.2 4-23.5 10.1v5.1C38.9 31.7 43 36.3 43 42v8.1C47.1 47.4 51.8 46 57 46V13Z"/><path fill="#c4913a" d="M7 50c5.2 0 9.9 1.5 14 4.4V58c-4.1-2.9-8.8-4.4-14-4.4V50Zm50 0c-5.2 0-9.9 1.5-14 4.4V58c4.1-2.9 8.8-4.4 14-4.4V50Z"/></svg>';
function slips() {
  return batch()
    .map(
      (x) => `<article class="flyer">
 <div class="seal">${schoolMark}<b>جانفي</b><span>2027</span></div>
 <div class="letter">
 <div class="sender">${school}<span>${groups[x.g]}</span></div>
 <div class="recipient">إلى أسرة <strong>${x.name}</strong></div>
 <div>السلام عليكم، نرجو زيارة مكتب المالية لتسديد رسوم هذا الشهر.</div>
 <div class="amounts"><span>رسوم الشهر <b>${da(x.fee)}</b></span>${x.paid ? `<span>المدفوع <b>${da(x.paid)}</b></span>` : ""}<strong>المطلوب دفعه ${da(due(x))}</strong></div>
 <div class="signoff">إذا سبق لكم الدفع، فتجاهلوا هذا التذكير.<b>إدارة المدرسة</b></div>
 </div></article>`,
    )
    .join("");
}
function prep() {
  const pending = roster.filter(
    (x) => (!group || x.g === group - 1) && !feb[x.id],
  );
  return (
    setup() +
    box(`<h2>رسوم فيفري 2027</h2><p>لن تتكرّر الرسوم المسجّلة سابقًا.</p><label>القسم<select id="group">${options(["كل الأقسام", ...groups], group)}</select></label>
 ${groups.map((g, i) => (!group || group === i + 1 ? row(g, `${roster.filter((x) => x.g === i && feb[x.id]).length} من 6 مسجّلة`) : "")).join("")}
 ${pending.length ? row(`${pending.length} × ${da(tariff.amount)}<h2>${da(pending.length * tariff.amount)}</h2>`, primary("generate", "مراجعة الرسوم")) : "اكتمل تسجيل الرسوم."}`)
  );
}
const actions = (a, t) =>
  `<footer>${btn("close", "إلغاء")}${primary(a, t)}</footer>`;
const split = () =>
  draft.lines
    .filter(([, n]) => n)
    .map(([i, n]) => row(chargeLabel(pupils[i], draft.date), da(n)))
    .join("") + (draft.credit ? row("رصيد غير موزّع", da(draft.credit)) : "");
function dialog() {
  switch (modal) {
    case "choose":
      return studentPicker();
    case "schedule":
      return `<h2>جدول التذكير الشهري</h2><p>اختر الأيام من 1 إلى 28. في كل يوم محدّد، يصل بريد وإشعار إذا بقي مبلغ مستحق.</p><div class="days">${Array.from({ length: 28 }, (_, i) => `<label><input type="checkbox" value="${i + 1}" ${schedule.includes(i + 1) ? "checked" : ""}><span>${i + 1}</span></label>`).join("")}</div>${actions("save", "حفظ الأيام")}`;
    case "pickPayment":
    case "addPayment":
      return pickPayment();
    case "pay":
      return payForm();
    case "reduce":
      return reductionForm();
    case "review":
      return reviewPayment();
    case "receipt":
      return `<article><b>${school}</b><h2>وصل رقم ${payment.n} ${payment.reason ? "· ملغى" : ""}</h2>${owner(pupils[payment.lines[0][0]])} · ${payment.date} · ${payment.cash ? "نقدًا" : "تحويل"}${split()}${row("المبلغ المستلم", da(payment.amount))}${payment.reference ? "<p>المرجع · " + safe(payment.reference) + "</p>" : ""}${payment.reason ? "<p>" + safe(payment.reason) + " · " + payment.by + "</p>" : ""}</article><footer>${payment.closed ? btn("postClose", "تصحيح لاحق") : payment.reason ? "" : btn("reverse", "عكس الدفعة")}${primary("print", "طباعة الوصل")}</footer>`;
    case "reverse":
      return `<h2>عكس الدفعة ${payment.n}</h2><p>سيُعاد المبلغ المستحق إلى الكشف ويُحفظ الوصل الأصلي.</p><label>السبب<input id="reason"></label>${actions("undo", "تأكيد العكس")}`;
    case "preview":
      return `${row(`<h3>${batch().length} قصاصات · ${Math.ceil(batch().length / 4)} A4</h3>`, primary("print", "طباعة"))}<div class="sheet">${slips()}</div>${actions("mark", "تأكيد إتمام الطباعة")}`;
    default:
      return deskDialog();
    case "generate":
      return `<h2>تسجيل رسوم فيفري</h2>${roster
        .filter((x) => (!group || x.g === group - 1) && !feb[x.id])
        .map((x) => row(x.name, da(tariff.amount)))
        .join("")}${actions("confirm", "تسجيل الرسوم")}`;
  }
}
const titles = {
  month: "رسوم الدراسة",

  reminders: "التذكيرات",
  history: "التقارير",
  adjustments: "التسويات",
  journal: "مطابقة المقبوضات",
  account: "كشف الحساب",
  prep: "إعداد الرسوم",
  message: "معاينة التذكير",
};
const screens = {
  month,
  account: () => account(),
  prep,
  history: () => reports(),
  adjustments: () => adjustments(),
  journal: () => reconcile(),
  reminders,

  message: () =>
    box(
      `<h3>${icon("mail")} البريد الإلكتروني</h3><article><b>${school} · تذكير برسوم جانفي</b><p>السلام عليكم،</p>${copy}<p>إدارة المدرسة</p></article>`,
    ) +
    box(
      `<h3>${icon("bell")} الإشعار</h3><article><b>${school}</b><p>نرجو زيارة مكتب المالية لتسديد رسوم جانفي. افتح كشف الحساب للاطّلاع على التفاصيل.</p></article>`,
    ),
};
function headerActions() {
  const schedule = director()
    ? iconButton("schedule", "أيام التذكير", "settings")
    : "";
  switch (page) {
    case "month":
      if (billing < 2)
        return iconButton("openHistory", "عرض التقرير", "chart-bar");
      if (billing === 3) return iconButton("prep", "إعداد الرسوم", "calendar");
      return primary("pay", "تسجيل دفعة");
    case "account":
      return (
        (family().some(due) ? primary("collect:" + id, "تسجيل دفعة") : "") +
        iconButton("newCharge", "إضافة رسم", "plus") +
        iconButton("statement", "طباعة الكشف", "printer")
      );
    case "adjustments":
      return (
        primary("pickCharge", "تسوية جديدة") +
        iconButton("limit", "تعديل الحدّ", "settings")
      );
    case "reminders": {
      if (billing !== 2) return "";
      const count = batch().length;
      const label =
        filter === 4 ? "إعادة طباعة التذكيرات" : "طباعة التذكيرات الورقية";
      return (
        (count ? primary("preview", label + " (" + count + ")") : "") +
        iconButton("message", "معاينة الرسالة", "eye")
      );
    }
    case "message":
      return "";
    case "prep":
      return (
        iconButton("pickNew", "رسم فردي أو رصيد", "plus") +
        iconButton("tariff", "تعديل الرسوم", "pencil") +
        schedule
      );
    case "history":
    case "journal":
      return printRows().length
        ? iconButton(
            "printList",
            selected.size
              ? "طباعة المحدّد"
              : page === "history"
                ? "طباعة التقرير"
                : "طباعة المطابقة",
            "printer",
          )
        : "";
  }
}
function render(reset = false) {
  const nav =
    modal === "refund"
      ? "refund"
      : modal === "adjust"
        ? "discount"
        : ["pay", "review", "reduce", "addPayment", "pickPayment"].includes(
              modal,
            )
          ? "pay"
          : page;
  document.querySelector("#caption").textContent =
    (modal === "choose"
      ? "Search by student or payer, then select a row to enter the payment."
      : steps[page === "reminders" && filter === 1 ? "paper" : nav][1]) +
    " Changes sync across all three screens.";
  document.querySelector("nav").innerHTML = Object.entries(steps)
    .map(
      ([k, [t]]) =>
        `<button aria-pressed="${k === (page === "reminders" && filter === 1 ? "paper" : nav)}" onclick="go('${k}')">${t}</button>`,
    )
    .join("");
  const body = `<div class="hero band lattice"><div><small>${school} · ${director() ? "المديرة" : "مسؤول المالية"}</small><h1>${titles[page]} </h1></div>
 <div class="tab-actions">${headerActions()}</div></div>
 <div class="place-tabs" data-more="المزيد"><nav class="tabs">${["month", "reminders", "adjustments", "journal", "history", "prep"].map((k, i) => link(k, "<span>" + ["التحصيل", "التذكيرات", "التسويات" + (waiting.length ? " · " + waiting.length : ""), "المطابقة", "التقارير", "الإعداد"][i] + "</span>", "tab", k === page || (page === "message" && i === 1) || (page === "account" && i === 0))).join("")}</nav></div>
 ${notice ? `<p class="notice">${notice}</p>` : ""}${screens[page]()}`;
  for (const f of frames) {
    const d = f.contentDocument,
      root = d.querySelector("#desk");
    if (!root || d.readyState !== "complete") continue;
    root.innerHTML = body;
    bindView(d);
    if (d.querySelector("#query")) d.querySelector("#query").value = q;
    d.querySelector("dialog")?.remove();
    if (modal) {
      const el = d.createElement("dialog");
      el.id = "popup";
      const dismiss = ["addPayment", "reduce"].includes(modal)
        ? "edit"
        : "close";
      el.innerHTML =
        iconButton(
          dismiss,
          dismiss === "edit" ? "العودة إلى الدفعة" : "إغلاق",
          "x",
          "dismiss",
        ) +
        dialog() +
        '<p role="alert"></p>';
      d.body.append(el);
      el.oncancel = () => go(dismiss);
      el.showModal();
      if (modal === "choose")
        el.setAttribute("aria-labelledby", "picker-title");
    }
    const tabs = root.querySelector("nav.tabs");
    tabs.querySelector("[aria-current]")?.setAttribute("data-selected", "true");
    const fitter = d.createElement("script");
    fitter.src = "../../../static/js/tabs.js";
    tabs.after(fitter);
    if (reset) f.contentWindow.scrollTo(0, 0);
  }
}
function go(action, d) {
  let [k, v] = action.split(":");
  notice = "";
  const error = (t) => (d.querySelector("[role=alert]").textContent = t);
  const pendingOnly = k === "paper";
  if (pendingOnly) k = "reminders";
  if (deskAction(k, v, d, error)) return;
  if (k === "openHistory") {
    method = 0;
    scope = "month";
    from = firstDates[billing];
    to = lastDates[billing];
    k = "history";
  }
  if (k === "reminders" && (!d || billing > 2)) billing = 2;
  if (k === "student") {
    id = +v;
    k = "account";
  }
  if (k === "month" && (!d || page === "month")) billing = 2;
  if (k === "collect" || k === "pay") {
    id = k === "pay" ? (pupils.find(due)?.id ?? 0) : +v;
    if (k === "pay" && d) {
      modal = "choose";
      render();
      return;
    }
    const lines = due(pupil()) ? [[id, due(pupil())]] : [];
    if (!lines.length && family().some(due)) {
      modal = "pickPayment";
      render();
      return;
    }
    if (!lines.length) {
      notice = "لا توجد رسوم مستحقة.";
      render();
      return;
    }
    draft = {
      reductions: [],
      entered: { [id]: due(pupil()) },
      lines,
      amount: sum(lines.map((l) => l[1])),
      cash: true,
      date: "2027-01-08",
      credit: 0,
    };
    modal = "pay";
  } else if (k in screens) {
    page = k;
    modal = "";
    group = 0;
    filter = pendingOnly ? 1 : 0;
    q = "";
    selected.clear();
  } else
    switch (k) {
      case "close":
        modal = "";
        break;

      case "save": {
        const a = [...d.querySelectorAll(".days input:checked")].map(
          (e) => +e.value,
        );
        if (!a.length) return error("اختر يومًا على الأقل.");
        schedule = a;
        notice = "حُفظت أيام التذكير الشهري.";
        modal = "";
        break;
      }
      case "preview":
        if (!batch().length) {
          notice = "لا توجد قصاصات في هذه القائمة.";
          render();
          return;
        }
        modal = k;
        break;
      case "print": {
        const frame = document.createElement("iframe");
        frame.style.cssText =
          "position:fixed;left:0;top:0;opacity:0;pointer-events:none;width:210mm;height:297mm";
        document.body.append(frame);
        frame.onload = async () => {
          await frame.contentDocument.fonts.ready;
          frame.contentWindow.onafterprint = () => frame.remove();
          frame.contentWindow.print();
        };
        const content =
          modal === "printList"
            ? { outerHTML: printedTable(d.querySelector("#heading").value) }
            : d.querySelector("#popup .sheet, #popup article, #desk .report");
        const listPrint = modal === "printList";
        const style = listPrint
          ? '<link rel="stylesheet" href="../../../crates/app/templates/print/doc.css"><link rel="stylesheet" href="typography.css"><link rel="stylesheet" href="lists.css">'
          : modal === "preview"
            ? '<link rel="stylesheet" href="flyers.css">'
            : '<link rel="stylesheet" href="mock.css">';
        frame.srcdoc = `<!doctype html><html dir="rtl" lang="ar"><head><meta charset="utf-8">${style}</head><body class="printout">${listPrint || modal === "preview" ? "" : SPRITE}${content.outerHTML}</body></html>`;
        return;
      }
      case "mark":
        batch().forEach((x) => printed.add(x.id));
        notice = "تمّ تأكيد الطباعة. تجد التذكيرات في قائمة «طُبع».";
        if (filter === 1 && !viewData().rows.length) filter = 0;
        selected.clear();
        modal = "";
        break;
      case "cash":
      case "transfer":
        draft.cash = k === "cash";
        break;
      case "include":
      case "exclude":
        changeSelection(k, +v);
        modal = "pay";
        break;
      case "stage":
        return stageReductions(d, error);
      case "review":
        if (
          totalDue() &&
          !needsDirector() &&
          (!draft.date ||
            draft.credit < 0 ||
            draft.amount <= 0 ||
            !Number.isSafeInteger(draft.amount) ||
            [...d.querySelectorAll("dialog input")].some(
              (e) => e.id !== "reference" && (!e.value || !e.checkValidity()),
            ))
        )
          return error("تحقّق من التاريخ والمبلغ وتوزيع الدفعة.");
        modal = k;
        break;
      case "edit":
        modal = "pay";
        break;
      case "record":
        if (modal !== "review") return;
        if (needsDirector()) {
          waiting.unshift(...draft.reductions);
          go("adjustments");
          return;
        }
        const collect = totalDue() > 0;
        draft.reductions.forEach(approveReduction);
        if (!collect) {
          page = "account";
          modal = "";
          notice = "اعتُمدت التسويات دون تسجيل دفعة.";
          break;
        }
        payment = {
          ...draft,
          n: journal[0].n + 1,
          lines: draft.lines.filter((l) => l[1]),
        };
        if (!payment.lines.length) payment.lines = [[id, 0]];
        journal.unshift(payment);
        payment.lines.forEach(([i, n]) => (pupils[i].paid += n));
        page = "account";
        modal = "receipt";
        break;
      case "receipt":
        payment = [...journal, ...archive].find((z) => z.n === +v);
        draft = payment;
        modal = k;
        break;
      case "undo":
        if (payment.reason || payment.closed) return;
        if (payment.credit > creditOf(pupils[payment.lines[0][0]]))
          return error("استُخدم الرصيد. راجع حركات الحساب قبل العكس.");
        if (!d.querySelector("#reason").value.trim())
          return error("اكتب سبب العكس.");
        payment.by = actor();
        payment.reason = d.querySelector("#reason").value;
        payment.lines.forEach(([i, n]) => (pupils[i].paid -= n));
        modal = "";
        notice = "عُكست الدفعة وحُفظ الوصل الأصلي.";
        break;
      case "confirm":
        roster
          .filter((x) => (!group || x.g === group - 1) && !feb[x.id])
          .forEach((x) => (feb[x.id] = { ...tariff }));
        notice = "سُجّلت الرسوم. يمكنك مراجعتها في كشف الحساب.";
        modal = "";
        break;
      default:
        modal = k;
    }
  render(k in screens);
}
function mount(f) {
  const d = f.contentDocument;
  d.addEventListener("click", (e) => {
    const b = e.target.closest("[data-act]");
    if (b) go(b.dataset.act, d);
    if (e.target.closest("a")) e.preventDefault();
  });
  d.onchange = ({ target: t }) => {
    if (t.closest(".dv-fields")) {
      if (!t.closest(":popover-open")) go("applyFilters", d);
      return;
    }
    if (t.id === "group") {
      group = +t.value;
      selected.clear();
      render();
    }
    if (t.dataset.check) {
      const ids =
        t.dataset.check === "all"
          ? viewData().rows.map((x) => x.key)
          : [+t.dataset.check];
      ids.forEach((i) => (t.checked ? selected.add(i) : selected.delete(i)));
      render();
    }
  };
  d.onkeydown = stepPayment;
  d.oninput = ({ target: t }) => {
    if (t.closest(".picker-filters")) return filterStudents(d);
    if (t.id === "query") {
      q = t.value;
      selected.clear();
      render();
      const field = d.querySelector("#query");
      field.focus();
      field.setSelectionRange(q.length, q.length);
      return;
    }
    if (t.id === "kind" && modal === "adjust") {
      const a = d.querySelector("#value");
      a.disabled = t.value === "1";
      if (a.disabled) a.value = due(pupil());
    }
    if (modal === "reduce") {
      for (const frame of frames) {
        const doc = frame.contentDocument;
        if (t.dataset.reduce) {
          const field = doc.querySelector(
            '[data-reduce="' + t.dataset.reduce + '"]',
          );
          field.value = t.value;
          field.closest(".adjust-line").querySelector(".cut").hidden =
            t.value !== "1";
        } else if (t.id) doc.getElementById(t.id).value = t.value;
      }
      return;
    }
    if (modal !== "pay") return;
    if (t.id === "reference") draft.reference = t.value;
    if (t.id === "date") draft.date = t.value;

    updatePayment(t);
  };
  render();
}
function start() {
  frames.forEach((f, i) => {
    f.onload = () => mount(f);
    const shell = SHELL[0]
      .replace('aria-current="page"', "")
      .replace(
        '<a class="side-item" href="#">\n<svg class="icon icon-md" aria-hidden="true"><use href="#i-banknote"',
        '<a class="side-item" aria-current="page" href="#">\n<svg class="icon icon-md" aria-hidden="true"><use href="#i-banknote"',
      );
    const head = shell.split("<body>")[0];
    const desk = '<div id="desk"></div>';
    f.srcdoc = i
      ? head +
        `<body class="device os${i}">${SPRITE}<div class="status">9:41 <span>▴ ▴ ▴　▰</span></div>${desk}</body></html>`
      : (director()
          ? shell
          : shell
              .replaceAll("نبيلة حداد", "أمين سليم")
              .replaceAll("المديرة", "مسؤول المالية")
              .replace(/<li><a class="side-item" href="#">[^]*?<\/li>/g, (s) =>
                /الرئيسية|الإشعارات|المالية/.test(s) ? s : "",
              )) +
        desk +
        SHELL[1];
  });
}
role.onchange = () => {
  modal = "";
  notice = "";
  resetSelection();
  start();
};
