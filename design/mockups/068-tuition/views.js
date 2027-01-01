let billing = 2,
  scope = "month",
  selecting = false,
  sortBy = -1,
  order = 1;
const months = ["نوفمبر 2026", "ديسمبر 2026", "جانفي 2027", "فيفري 2027"];
const firstDates = ["2026-11-01", "2026-12-01", "2027-01-01", "2027-02-01"];
const lastDates = ["2026-11-30", "2026-12-31", today];
const isReport = () => page === "journal" || page === "history";
const hiddenColumns = {};
const hidden = () => hiddenColumns[page] || [];
const link = (k, t, c, active = false) =>
  `<a href="#" class="${c}" data-act="${k}" ${active ? 'aria-current="page"' : ""}>${t}</a>`;
function periodBar() {
  const report = isReport(),
    index = report ? firstDates.indexOf(from) : billing;
  const custom = report && scope === "custom";
  const step = (s, i, enabled) =>
    `<a class="progress-step" ${enabled ? 'href="#" data-act="step:' + s + '"' : 'aria-disabled="true"'} aria-label="${s < 0 ? "السابق" : "التالي"}">${icon(i)}</a>`;
  const day = report && scope === "day",
    term = report && scope === "term";
  return `${report ? '<div class="progress-controls"><small>تاريخ الحركة</small>' : ""}${report ? `<nav class="dv-views views-row">${["اليوم", "الشهر", "الفصل", "فترة محدّدة"].map((t, i) => link("scope:" + ["day", "month", "term", "custom"][i], t, "dv-view", scope === ["day", "month", "term", "custom"][i])).join("")}</nav></div>` : ""}
 ${custom ? box(`<div class="dates">${field("from", "من", from, "date")}${field("to", "إلى", to, "date")}${primary("range", "عرض")}</div>`) : `<div class="progress-period">${step(-1, "chevron-left", day ? from > firstDates[0] : term ? index === 2 : index > 0)}<h2 class="t-heading">${day ? from : term ? (index === 2 ? "الفصل الثاني" : "الفصل الأول") : months[index]}</h2>${step(1, "chevron-right", day ? from < today : index < (page === "month" ? 3 : 2))}</div>`}`;
}
const matching = (x) =>
  (!group || x.g === group - 1) &&
  normalize(x.name + " " + x.payer).includes(normalize(q));
function viewData() {
  let headers, views, rows;
  if (isReport()) {
    headers = ["الدافع", "التاريخ", "العملية", "الطريقة", "المبلغ"];
    views = ["الكل", "قبض", "ردّ", "عكس"];
    rows = range()
      .map((z) => {
        const x = pupils[z.type === 1 ? z.id : z.lines[0][0]];
        return {
          key: z.type * 1000 + (z.n ?? z.index),
          x,
          z,
          status: z.type + 1,
          open: z.type === 1 ? "voucher:" + z.index : "receipt:" + z.n,
          cells: [
            owner(x),
            z.date,
            views[z.type + 1],
            z.cash ? "نقدًا" : "تحويل",
            da(z.amount),
          ],
          detail: z.date + " · " + views[z.type + 1],
          num: z.amount,
        };
      })
      .filter(
        (r) => matching(r.x) || r.z.lines?.some(([i]) => matching(pupils[i])),
      );
  } else if (page === "adjustments") {
    headers = ["الطالب", "التسوية", "التاريخ", "القرار", "المبلغ"];
    views = ["الكل", "معتمدة", "مرفوضة"];
    rows = audit
      .map((z, key) => ({
        key,
        x: pupils[z.id],
        z,
        status: z.rejected ? 2 : 1,
        open: "audit:" + key,
        detail: z.kind,
        num: z.amount,
        cells: [
          pupils[z.id].name,
          z.kind,
          z.date,
          z.rejected ? "مرفوضة" : "معتمدة",
          da(z.amount),
        ],
      }))
      .filter((r) => matching(r.x));
  } else if (page === "reminders") {
    headers = ["الطالب", "القسم", "طريقة التذكير", "آخر تذكير", "الحالة"];
    views = [
      "الكل",
      "بانتظار الطباعة",
      "أُرسل إلكترونيًا",
      "تعذّر الإرسال",
      "طُبع",
      "مجدول",
    ];
    rows = (billing === 2 ? eligible() : [])
      .filter(matching)
      .map((x) => {
        const paper = offline(x),
          done = printed.has(x.id);
        const delivery = paper
          ? { status: done ? 4 : 1, date: done ? "8 جانفي" : "—" }
          : (electronicLog.get(x.payer) ?? { status: 5, date: "—" });
        const channel = paper ? "ورقي" : "بريد وإشعار";
        const status = delivery.status;
        return {
          key: x.id,
          x,
          status,
          open: "student:" + x.id,
          detail: [
            groups[x.g],
            channel,
            delivery.date === "—" ? "" : delivery.date,
          ]
            .filter(Boolean)
            .join(" · "),
          cells: [x.name, groups[x.g], channel, delivery.date, views[status]],
        };
      })
      .sort((a, b) => a.status - b.status || a.x.g - b.x.g);
    if (!rows.some((r) => r.status === 5) && filter !== 5) views.pop();
  } else {
    headers = ["الطالب", "القسم", "الدافع", "المدفوع", "التذكير", "المتبقي"];
    views = ["الكل", "لم يدفعوا", "دفع جزئي", "سُدّد", "معفى"];
    rows = billingRows()
      .filter(matching)
      .map((x) => ({
        key: x.id,
        x,
        status: due(x) ? (x.paid ? 2 : 1) : x.waived ? 4 : 3,
        open: "student:" + x.id,
        detail: groups[x.g],
        num: due(x),
        cells: [
          x.name,
          groups[x.g],
          x.payer,
          da(x.paid),
          !due(x) || billing !== 2 ? "—" : offline(x) ? "ورقي" : "إلكتروني",
          due(x) ? da(due(x)) : x.waived ? "معفى" : "سُدّد",
        ],
      }));
  }
  const counts = views.map(
    (_, i) => rows.filter((r) => !i || r.status === i).length,
  );
  rows = rows.filter((r) => !filter || r.status === filter);
  if (sortBy >= 0)
    rows.sort(
      (a, b) =>
        order *
        (sortBy === headers.length - 1 && a.num !== undefined
          ? a.num - b.num
          : String(a.cells[sortBy]).localeCompare(b.cells[sortBy], "ar", {
              numeric: true,
            })),
    );
  return { headers, views, counts, rows };
}
function billingRows() {
  if (billing === 2) return roster;
  if (billing === 3)
    return roster
      .filter((x) => feb[x.id])
      .map((x) => ({ ...x, fee: feb[x.id].amount, paid: 0, waived: false }));
  return roster.map((x) => ({ ...x, fee: 5000, paid: 5000, waived: false }));
}
const printRows = () =>
  viewData().rows.filter((r) => !selected.size || selected.has(r.key));
const batch = () =>
  printRows()
    .filter((r) => r.status === (filter === 4 ? 4 : 1))
    .map((r) => r.x);
function dataView() {
  const { headers, views, counts, rows } = viewData(),
    multi = selecting || selected.size,
    fly = page === "reminders" && batch().length > 0,
    report = isReport();
  const action = (k, i, t, c = "") =>
    `<button type="button" class="dv-tool is-icon ${c}" data-act="${k}" title="${t}" aria-label="${t}">${icon(i)}</button>`;
  const select = (k, t, items, v) =>
    `<label class="dv-filter" ${v ? "data-on" : ""}><span>${t}</span><span class="dv-sel"><select id="${k}">${options(items, v)}</select>${icon("chevron-down")}</span></label>`;
  const check = (key, on) =>
    `<label class="dv-ck"><input type="checkbox" aria-label="تحديد" data-check="${key}" ${on ? "checked" : ""}></label>`;
  const checked = check(
    "all",
    rows.length && rows.every((r) => selected.has(r.key)),
  );
  const controls = action("printList", "printer", "طباعة القائمة");
  const cols = headers.map((_, i) => i).filter((i) => !hidden().includes(i)),
    hasAction = page === "month" && billing === 2;
  const filters = report ? method : group;
  const scopeText = report
    ? ["الكل", "نقدًا", "تحويل"][method]
    : groups[group - 1];
  return `<section class="dv" data-js ${multi ? "data-selecting" : ""}>
 <div class="dv-vw"><nav class="dv-views">${views.map((t, i) => link("filter:" + i, t + " <bdi>" + counts[i] + "</bdi>", "dv-view", i === filter)).join("")}</nav>
 <button class="dv-nav is-s" aria-label="التالي" data-act="scroll:1">${icon("chevron-left")}</button><button class="dv-nav is-e" aria-label="السابق" data-act="scroll:-1">${icon("chevron-right")}</button></div>
 <div class="dv-bar" role="search"><div class="dv-search">${icon("search")}<input type="search" id="query" placeholder="${fly ? "اسم الطالب" : "اسم الطالب أو الدافع"}"></div>
 <button class="dv-tool is-icon dv-fbtn" popovertarget="filters" aria-label="تصفية">${icon("funnel")}${filters ? '<span class="dv-n">1</span>' : ""}</button>
 <div class="dv-fields" id="filters" popover>${report ? select("channel", "طريقة الدفع", ["الكل", "نقدًا", "تحويل"], method) : select("group", "القسم", ["الكل", ...groups], group)}
 <div class="dv-fok"><button class="btn dv-apply" data-variant="primary" data-act="applyFilters">تطبيق</button>${filters || q ? link("clear", "مسح", "dv-tool") : ""}</div></div>
 ${action("columns", "columns", "الأعمدة", "is-end dv-cbtn")}${controls}${action("select", "circle-check", "تحديد", "dv-picker")}</div>
 ${filters ? `<div class="dv-chips">${link("clearFilter", scopeText + icon("x"), "dv-chip")}</div>` : ""}
 <div class="dv-bulk"><span class="dv-no-wide">${checked}</span><b>المحدّد · ${selected.size}</b><span class="dv-gap"></span>${fly ? action("preview", "file-text", "طباعة التذكيرات الورقية") : ""}${controls}${action("unselect", "x", "إلغاء التحديد")}</div>
 ${
   rows.length
     ? `<table><colgroup><col class="dv-cck">${cols.map(() => "<col>").join("")}${hasAction ? '<col class="dv-cact">' : ""}</colgroup><thead><tr><th class="dv-ckc">${checked}</th>${cols.map((i) => `<th>${link("sort:" + i, headers[i] + icon(sortBy === i ? (order > 0 ? "arrow-up" : "arrow-down") : "arrow-up-down"), "dv-sort")}</th>`).join("")}${hasAction ? "<th></th>" : ""}</tr></thead>
 <tbody>${rows
   .map(
     (r) =>
       `<tr class="dv-r"><td class="dv-ckc">${check(r.key, selected.has(r.key))}</td><td class="dv-title">${link(r.open, r.cells[0], "dv-id")}<span class="dv-second">${r.detail}</span></td>${cols
         .slice(1)
         .map(
           (i) =>
             `<td class="${i === cols.at(-1) ? "dv-trail" : ""}"><span class="dv-t">${page === "reminders" && i === 4 ? `<span class="reminder-state state-${r.status}">${r.cells[i]}</span>` : r.cells[i]}</span></td>`,
         )
         .join(
           "",
         )}${hasAction ? `<td class="dv-end"><div class="dv-acts">${action(due(r.x) ? "collect:" + r.key : r.open, due(r.x) ? "banknote" : "file-text", (due(r.x) ? "تحصيل رسوم " : "كشف حساب ") + r.x.name)}</div></td>` : ""}</tr>`,
   )
   .join("")}</tbody></table>`
     : '<div class="dv-empty">لا توجد نتائج مطابقة.</div>'
 }
 <div class="dv-foot">${rows.length} سجل</div></section>`;
}
function printedTable(title) {
  const { headers, views } = viewData(),
    rows = printRows(),
    cols = headers.map((_, i) => i).filter((i) => !hidden().includes(i));
  const amounts = rows.map((r) => r.z);
  const label = isReport()
    ? `<bdi dir="ltr">${from} — ${to}</bdi>`
    : page === "adjustments"
      ? ""
      : months[billing];
  const chips = [
    label,
    filter ? views[filter] : "",
    group ? groups[group - 1] : "",
    isReport() && method ? ["", "نقدًا", "تحويل"][method] : "",
    q ? safe(q) : "",
    rows.length + " سجل",
  ];
  const cell = (tag, i, value) =>
    `<${tag} class="${["المبلغ", "المدفوع", "المتبقي"].includes(headers[i]) ? "num-col" : ""}">${value}</${tag}>`;
  const total =
    isReport() && cols.includes(headers.length - 1)
      ? `<tr class="sum"><td class="n"></td><td colspan="${cols.length - 1}">صافي المقبوضات</td><td class="num-col">${da(net(amounts))}</td></tr>`
      : "";
  const note = page === "history" ? eventsForReport() : "";
  return `<div class="head">${schoolMark}<div><div class="school">${school}</div><div class="sub">مكتب المالية · السنة الدراسية <bdi>2026 / 2027</bdi></div></div></div>
 <div class="rule"></div><div class="title"><h1>${safe(title)}</h1>${chips
   .filter(Boolean)
   .map((t) => `<span class="chip">${t}</span>`)
   .join("")}</div>
 ${
   isReport()
     ? `<div class="stats">${[
         ["صافي النقد", net(amounts.filter((z) => z.cash))],
         ["صافي التحويلات", net(amounts.filter((z) => !z.cash))],
         ["الصافي", net(amounts)],
       ]
         .map(
           ([t, n]) =>
             `<div class="stat"><span>${t}</span><b>${da(n)}</b></div>`,
         )
         .join("")}</div>`
     : ""
 }
 <table><thead><tr><th class="n">#</th>${cols.map((i) => cell("th", i, headers[i])).join("")}</tr></thead>
 <tbody>${rows.map((r, j) => `<tr><td class="n">${j + 1}</td>${cols.map((i) => cell("td", i, r.cells[i])).join("")}</tr>`).join("")}${total}</tbody></table>
 ${note ? `<section class="note">${note}</section>` : ""}`;
}
function bindView(d) {
  const nav = d.querySelector(".dv-vw nav");
  if (!nav) return;
  const update = () => {
    nav.parentNode.toggleAttribute("data-s", nav.scrollLeft < -1);
    nav.parentNode.toggleAttribute(
      "data-e",
      nav.scrollWidth - nav.clientWidth + nav.scrollLeft > 1,
    );
  };
  nav.onscroll = update;
  const active = nav.querySelector("[aria-current]");
  if (active && active.offsetLeft < 0) nav.scrollLeft = active.offsetLeft;
  update();
}
function resetSelection() {
  selected.clear();
  selecting = false;
}
function viewAction(k, v, d) {
  const done = () => {
    resetSelection();
    render();
    return true;
  };
  const setMonth = (i) => {
    from = firstDates[i];
    to = lastDates[i];
  };
  if (k in screens || ["student", "discount", "refund"].includes(k)) {
    resetSelection();
    sortBy = -1;
    filter = group = 0;
    q = "";
    return false;
  }
  switch (k) {
    case "scope":
      scope = v;
      if (v === "day") from = to = today;
      else if (v !== "custom") setMonth(2);
      return done();
    case "range": {
      const a = d.querySelector("#from").value,
        b = d.querySelector("#to").value;
      if (!a || !b || a > b) notice = "اختر فترة صحيحة.";
      else {
        from = a;
        to = b;
      }
      return done();
    }
    case "step":
      if (!isReport()) billing += +v;
      else if (scope === "day")
        from = to = new Date(Date.parse(from) + 86400000 * +v)
          .toISOString()
          .slice(0, 10);
      else if (scope === "term") {
        if (+v === 1) setMonth(2);
        else {
          from = firstDates[0];
          to = lastDates[1];
        }
      } else setMonth(firstDates.indexOf(from) + +v);
      return done();
    case "filter":
      filter = +v;
      return done();
    case "sort":
      order = sortBy === +v ? -order : 1;
      sortBy = +v;
      render();
      return true;
    case "scroll":
      d.querySelector(".dv-vw nav").scrollBy({
        left: 180 * +v,
        behavior: "smooth",
      });
      return true;
    case "applyFilters":
      if (isReport()) method = +d.querySelector("#channel").value;
      else group = +d.querySelector("#group").value;
      return done();
    case "clear":
    case "clearFilter":
      if (k === "clear") q = "";
      if (isReport()) method = 0;
      else group = 0;
      return done();
    case "select":
      selecting = true;
      render();
      return true;
    case "unselect":
      return done();
    case "printList":
      if (!printRows().length) {
        notice = "لا توجد سجلات للطباعة.";
        render();
        return true;
      }
      return false;
    case "saveColumns":
      hiddenColumns[page] = [
        ...d.querySelectorAll(".colchoice input:not(:checked)"),
      ].map((e) => +e.value);
      modal = "";
      render();
      return true;
    case "mark":
      selecting = false;
      return false;
    case "audit":
      source = +v;
      modal = "audit";
      render();
      return true;
  }
}
start();
if (location.hash === "#choose") go("choose");
if (location.hash === "#payment") go("pay");
window.addEventListener("hashchange", () => {
  if (location.hash === "#choose") go("choose");
  if (location.hash === "#payment") go("pay");
  if (location.hash === "#reminders") go("reminders");
});
