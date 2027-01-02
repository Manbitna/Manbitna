Object.assign(steps, {
  discount: [
    "Discount or waiver",
    "Reduce a charge or waive its unpaid part. Switch to Finance officer to try the approval limit.",
  ],
  adjustments: [
    "Approvals",
    "Review requests and past decisions. Switch to Director to approve a request above the limit.",
  ],
  refund: [
    "Refund credit",
    "The Mansouri account has a sample advance. Return some of it or apply it to a charge from the account.",
  ],
  history: [
    "History",
    "Compare months, inspect closed receipts and print a date range. Later corrections stay separate.",
  ],
});
steps.account[1] =
  "Review both children, apply credit or add a charge. Choose a charge to reduce the balance.";
steps.journal[1] =
  "Choose dates and inspect the receipts behind cash, transfers, refunds and reversals.";
const today = "2027-01-08";
const safe = (s) =>
  String(s)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const actor = () => (director() ? "نبيلة حداد" : "أمين سليم");
const chargeLabel = (x, date = today) =>
  x.name +
  " · " +
  (x.kind || { 11: "نوفمبر", 12: "ديسمبر", "01": "جانفي" }[date.slice(5, 7)]);
let limit = 1500,
  tariff = { amount: 5000, day: 20 },
  pending,
  source,
  method = 0,
  from = "2027-01-01",
  to = today;
const waiting = [],
  audit = [],
  refunds = [],
  uses = [];
const archive = ["2026-11", "2026-12"].flatMap((month, m) =>
  roster.map((x, i) => ({
    n: 60 + m * 18 + i,
    date: month + "-" + String(1 + i).padStart(2, "0"),
    amount: 5000,
    cash: (i + m) % 3 !== 0,
    lines: [[i, 5000]],
    credit: 0,
    closed: true,
  })),
);
journal.unshift({
  n: 143,
  date: "2027-01-08",
  amount: 1500,
  cash: false,
  credit: 1500,
  lines: [[0, 0]],
});
const creditOf = (x) =>
  sum(
    journal
      .filter((z) => !z.reason && owner(pupils[z.lines[0][0]]) === owner(x))
      .map((z) => z.credit),
  ) -
  sum(
    [...refunds, ...uses]
      .filter((z) => owner(pupils[z.id]) === owner(x))
      .map((z) => z.amount),
  );
const num = (name, label, value, max = 9999999, min = 1) =>
  `<label>${label}<input required type="number" id="${name}" min="${min}" max="${max}" value="${value}"></label>`;
const field = (name, label, value = "", type = "text") =>
  `<label>${label}<input required type="${type}" id="${name}" maxlength="160" value="${safe(value)}"></label>`;
const reason = () => field("why", "السبب");
const picker = (name, label, values, current = 0) =>
  `<label>${label}<select id="${name}">${options(values, current)}</select></label>`;
const kinds = ["تخفيض", "إعفاء", "تصحيح بالزيادة", "تصحيح بالنقصان"];
function account() {
  const a = family(),
    credit = creditOf(pupil()),
    belongs = (z) => a.some((x) => x.id === z.id);
  return (
    box(
      row(
        `<b>${owner(pupil())}</b><small>${offline(pupil()) ? "لا يوجد حساب دافع مرتبط" : "حساب الدافع"}</small>`,
        `<h2>${da(sum(a.map(due)))} <small>المتبقي</small></h2>`,
      ) +
        (credit
          ? row(
              `<b>رصيد متاح · ${da(credit)}</b>`,
              `<div class="choices">${a.some(due) ? btn("apply", "تخصيص") : ""}${btn("refund", "ردّ الرصيد", "soft")}</div>`,
            )
          : ""),
    ) +
    box(
      "<h3>الرسوم والأقساط</h3>" +
        a
          .map((x) =>
            row(
              `<b>${chargeLabel(x)}</b><small>${groups[x.g]} · ${x.dueOn || "2027-01-20"}${x.ref ? " · " + safe(x.ref) : ""}</small>${da(x.fee)} · المدفوع ${da(x.paid)}`,
              btn(
                "adjust:" + x.id,
                due(x) ? da(due(x)) : x.waived ? "معفى" : "سُدّد",
                "soft",
              ),
            ),
          )
          .join("") +
        a
          .filter((x) => feb[x.id])
          .map((x) =>
            row(
              x.name + " · فيفري · " + feb[x.id].day + "/02",
              da(feb[x.id].amount),
            ),
          )
          .join(""),
    ) +
    box(
      `<h3>حركات الحساب</h3>${events([...audit, ...refunds, ...uses, ...waiting].filter(belongs))}${entries(journal.filter((z) => z.lines.some(([i]) => a.includes(pupils[i]))))}`,
    ) +
    box(
      "<h3>الوصولات السابقة</h3>" +
        entries(
          archive
            .filter((z) => a.some((x) => x.id === z.lines[0][0]))
            .reverse(),
        ),
    )
  );
}
function events(a) {
  return a
    .map((z) =>
      row(
        `<b>${z.kind} · ${pupils[z.id].name}</b> · ${da(z.amount)}
 <small>${z.date} · ${safe(z.why)} · ${z.by} ${z.approved ? " · اعتماد " + z.approved : ""}${z.rejected ? " · رفض " + z.rejected : ""}${z.cash === undefined ? "" : z.cash ? " · نقدًا" : " · تحويل"}</small>`,
        waiting.includes(z)
          ? director()
            ? btn("decide:" + waiting.indexOf(z), "مراجعة", "soft")
            : "بانتظار المديرة"
          : refunds.includes(z)
            ? btn("voucher:" + refunds.indexOf(z), "سند ردّ")
            : btn("student:" + z.id, "الكشف"),
      ),
    )
    .join("");
}
function adjustments() {
  const credit = roster.filter((x) => creditOf(x) && familyFirst(x));
  return (
    `<div class="context-line">${icon("shield-check")} حدّ اعتماد مسؤول المالية · ${da(limit)}<small>بانتظار الاعتماد · ${waiting.length}</small></div>` +
    (waiting.length ? box(events(waiting)) : "") +
    dataView() +
    (credit.length
      ? box(
          '<h3>الأرصدة المتاحة</h3><div class="choices">' +
            credit
              .map((x) =>
                btn("student:" + x.id, owner(x) + " · " + da(creditOf(x))),
              )
              .join("") +
            "</div>",
        )
      : "")
  );
}
const familyFirst = (x) => roster.find((y) => owner(x) === owner(y)) === x;
function setup() {
  return `<div class="context-line">${icon("calendar")} الرسم الشهري · ${da(tariff.amount)}<small>الاستحقاق يوم ${tariff.day} من الشهر</small></div><div class="context-line">${icon("bell")} التذكير التلقائي · ${days()}<small>بريد وإشعار في هذه الأيام من كل شهر حتى السداد.</small></div>`;
}
function movements() {
  return [...archive, ...journal]
    .flatMap((z) => [
      { ...z, type: 0 },
      ...(z.reason ? [{ ...z, date: today, type: 2 }] : []),
    ])
    .concat(refunds.map((z) => ({ ...z, type: 1 })))
    .sort((a, b) => b.date.localeCompare(a.date));
}
const net = (a) => sum(a.map((z) => (z.type ? -z.amount : z.amount)));
const range = () =>
  movements().filter(
    (z) =>
      z.date >= from && z.date <= to && (!method || z.cash === (method === 1)),
  );
const summary = (a, detail = "") =>
  `<div class="totals">${["المقبوضات", "المبالغ المردودة", "الدفعات المعكوسة", "الصافي"].map((t, i) => `<div>${t}<strong>${da(i === 3 ? net(a) : sum(a.filter((z) => z.type === i).map((z) => z.amount)))}</strong>${i === 3 ? detail : ""}</div>`).join("")}</div>`;
function eventsForReport() {
  if (filter || method || selected.size) return "";
  const records = audit
    .filter((z) => matching(pupils[z.id]))
    .filter(
      (z) =>
        !z.rejected &&
        (z.closed
          ? z.original >= from && z.original <= to
          : z.date >= from && z.date <= to),
    );
  return records.length
    ? "<h3>تسويات الرسوم خارج حركة النقد</h3>" +
        records
          .map((z) =>
            row(
              `${z.kind} · ${pupils[z.id].name}<small>${z.date} · ${safe(z.why)} · ${z.approved}</small>`,
              da(z.amount),
            ),
          )
          .join("")
    : "";
}
function reconcile() {
  const a = viewData().rows.map((r) => r.z);
  return (
    periodBar() +
    box(
      summary(a) +
        row("صافي النقد", da(net(a.filter((z) => z.cash)))) +
        row("صافي التحويلات", da(net(a.filter((z) => !z.cash)))),
    ) +
    dataView()
  );
}
function breakdown(a) {
  const buckets = [...new Set(a.map((z) => z.date.slice(0, 7)))].sort();
  if (buckets.length < 2) return "";
  return box(
    `<table class="monthly"><thead><tr><th>الشهر</th><th>نقدًا</th><th>تحويل</th><th>الصافي</th></tr></thead><tbody>${buckets
      .map((m) => {
        const entries = a.filter((z) => z.date.startsWith(m));
        return `<tr><td>${months[firstDates.findIndex((t) => t.startsWith(m))]}</td><td>${da(net(entries.filter((z) => z.cash)))}</td><td>${da(net(entries.filter((z) => !z.cash)))}</td><td>${da(net(entries))}</td></tr>`;
      })
      .join("")}</tbody></table>`,
  );
}
function reports() {
  const a = viewData().rows.map((r) => r.z);
  return (
    periodBar() +
    box(
      summary(
        a,
        method
          ? ""
          : `<small><span>نقدًا ${da(net(a.filter((z) => z.cash)))}</span> <span>تحويل ${da(net(a.filter((z) => !z.cash)))}</span></small>`,
      ),
    ) +
    breakdown(a) +
    dataView() +
    (eventsForReport() ? box(eventsForReport()) : "")
  );
}
function deskDialog() {
  const x = pupil(),
    credit = creditOf(x);
  switch (modal) {
    case "statement":
      return `<article><b>${school}</b><h2>كشف حساب · ${owner(x)}</h2><p>${today}</p>${family()
        .map((t) => row(chargeLabel(t), da(due(t))))
        .join(
          "",
        )}${row("إجمالي الرسوم بعد التسويات", da(sum(family().map((t) => t.fee))))}${row("المدفوع", da(sum(family().map((t) => t.paid))))}${row("المتبقي", da(sum(family().map(due))))}${row("رصيد غير مخصّص", da(credit))}</article><footer>${primary("print", "طباعة الكشف")}</footer>`;
    case "audit":
      return "<h2>تفاصيل التسوية</h2>" + events([audit[source]]);
    case "pickCharge":
    case "pickNew":
      return (
        "<h2>اختر الطالب</h2>" +
        (modal === "pickNew" ? roster : pupils)
          .map((t) =>
            row(
              chargeLabel(t),
              btn(
                (modal === "pickNew" ? "newCharge:" : "adjust:") + t.id,
                modal === "pickNew" ? "إضافة" : da(due(t)),
              ),
            ),
          )
          .join("")
      );
    case "limit":
      return (
        "<h2>صلاحية الاعتماد</h2>" +
        num("cap", "الحدّ لكل تسوية بالدينار", limit, 9999999, 0) +
        "<p>ما زاد عن هذا الحدّ يحتاج إلى موافقة المديرة.</p>" +
        actions("saveLimit", "حفظ")
      );
    case "tariff":
      return (
        "<h2>جدول الرسوم الجديدة</h2>" +
        num("fee", "الرسم الشهري", tariff.amount) +
        num("day", "يوم الاستحقاق", tariff.day, 28) +
        "<p>تبقى الرسوم المسجّلة كما هي.</p>" +
        actions("saveTariff", "حفظ")
      );
    case "newCharge":
      return `<h2>رسم جديد · ${x.name}</h2>${picker("kind", "النوع", ["رسم فردي", "رصيد افتتاحي"])}${field("ref", "البيان أو مرجع الرصيد")}${num("value", "المبلغ الكامل", 2000)}${field("first", "الاستحقاق", today, "date")}${num("part", "القسط الثاني (صفر للدفع دفعة واحدة)", 0, 9999999, 0)}${field("last", "استحقاق القسط الثاني", "2027-01-20", "date")}${actions("addCharge", "إضافة إلى الكشف")}`;
    case "adjust":
      return `<h2>تسوية · ${chargeLabel(x)}</h2>${row("المتبقي", da(due(x)))}${picker("kind", "التسوية", kinds, due(x) ? 0 : 2)}${num("value", "المبلغ بالدينار", Math.min(500, due(x)) || 500)}${reason()}<p>الإعفاء يشمل المتبقي فقط. تبقى الدفعات السابقة في الكشف.</p>${actions("checkAdjust", "مراجعة")}`;
    case "postClose":
      return `<h2>تصحيح بعد الإقفال</h2><p>الوصل ${payment.n} · ${payment.date} · ${da(payment.amount)}</p>سيُضاف فرق الرسم إلى كشف جانفي بعد اعتماد المديرة. يبقى الوصل الأصلي كما هو.${num("value", "رسم إضافي بالدينار", 500)}${reason()}${actions("checkAdjust", "مراجعة")}`;
    case "decide":
    case "check": {
      const z = pending,
        t = pupils[z.id],
        needs = !director() && (z.closed || z.amount > limit);
      return `<h2>${z.kind} · ${t.name}</h2>${row("المبلغ", da(z.amount))}${row("المتبقي قبل التسوية", da(due(t)))}${row("بعد التسوية", da(due(t) + z.delta))}<p>${safe(z.why)} · ${z.by}</p>${needs ? "<p>لن يتغيّر الكشف قبل موافقة المديرة.</p>" : ""}${modal === "decide" ? `<footer>${btn("reject", "رفض")}${primary("approve", "اعتماد")}</footer>` : actions("approve", needs ? "طلب الاعتماد" : "اعتماد التسوية")}`;
    }
    case "apply":
      return `<h2>تخصيص الرصيد · ${da(credit)}</h2>${picker(
        "target",
        "الرسم",
        family()
          .filter(due)
          .map((t) => chargeLabel(t) + " · " + due(t)),
      )}${num("value", "المبلغ", Math.min(credit, due(family().find(due))), credit)}${actions("useCredit", "تخصيص")}`;
    case "refund":
      return `<h2>ردّ رصيد · ${owner(x)}</h2>${row("المتاح", da(credit))}${num("value", "المبلغ المردود", credit, credit)}${picker("method", "طريقة الردّ", ["نقدًا", "تحويل"])}${field("when", "التاريخ", today, "date")}${reason()}${actions("reviewRefund", "مراجعة الردّ")}`;
    case "reviewRefund":
    case "voucher":
      return `<article><b>${school}</b><h2>${modal === "voucher" ? "سند ردّ رقم " + (pending.index + 1) : "تأكيد ردّ الرصيد"}</h2>${row(owner(pupils[pending.id]), da(pending.amount))}${pending.date} · ${pending.cash ? "نقدًا" : "تحويل"} · ${pending.by}<p>${safe(pending.why)}</p>${row("الرصيد بعد الردّ", da(pending.after))}</article>${modal === "voucher" ? primary("print", "طباعة السند") : actions("returnCredit", "تأكيد الردّ")}`;
    case "printList":
      return (
        "<h2>طباعة القائمة</h2>" +
        field(
          "heading",
          "عنوان الطباعة",
          page === "history" ? "تقرير تحصيل رسوم الدراسة" : titles[page],
        ) +
        row("عدد السجلات", printRows().length) +
        actions("print", "طباعة")
      );
    case "columns":
      return (
        "<h2>الأعمدة</h2>" +
        viewData()
          .headers.map(
            (t, i) =>
              `<label class="colchoice"><input type="checkbox" value="${i}" ${hidden().includes(i) ? "" : "checked"} ${!i ? "disabled" : ""}>${t}</label>`,
          )
          .join("") +
        actions("saveColumns", "حفظ")
      );
  }
}
function approveReduction(z) {
  const x = pupils[z.id];
  x.fee += z.delta;
  x.waived = z.kind === "إعفاء";
  audit.unshift({ ...z, approved: actor() });
}
function deskAction(k, v, d, error) {
  const value = (n) => d.querySelector("#" + n).value.trim();
  const n = (name) => +value(name);
  const finish = (msg = "", next = "") => {
    notice = msg;
    modal = next;
    render();
    return true;
  };
  const fail = (msg) => {
    error(msg);
    return true;
  };
  if (viewAction(k, v, d)) return true;
  if (
    [
      "saveLimit",
      "saveTariff",
      "checkAdjust",
      "reviewRefund",
      "addCharge",
      "useCredit",
    ].includes(k) &&
    [...d.querySelectorAll("dialog input")].some(
      (e) => !e.value.trim() || !e.checkValidity(),
    )
  )
    return fail("أكمل الحقول وتحقّق من المبالغ والتواريخ.");
  switch (k) {
    case "discount":
      id = 0;
      page = "account";
      return finish("", "adjust");
    case "adjust":
    case "newCharge":
      if (v !== undefined) id = +v;
      return finish("", k);
    case "saveLimit":
      limit = n("cap");
      return finish("حُفظ الحدّ.");
    case "saveTariff":
      tariff = { amount: n("fee"), day: n("day") };
      return finish("حُفظ الجدول.");
    case "addCharge": {
      const x = pupil(),
        part = n("part"),
        total = n("value");
      if (
        part >= total ||
        (part && value("last") <= value("first")) ||
        value("first") < "2027-01-01"
      )
        return fail(
          "راجع قيمة القسط وترتيب الاستحقاقات. تبدأ الفترة المفتوحة في جانفي.",
        );
      const add = (fee, dueOn, suffix) =>
        pupils.push({
          name: x.name,
          g: x.g,
          payer: x.payer,
          id: pupils.length,
          fee,
          paid: 0,
          kind: (n("kind") ? "رصيد افتتاحي" : "رسم فردي") + suffix,
          dueOn,
          ref: value("ref"),
        });
      add(total - part, value("first"), part ? " · 1" : "");
      if (part) add(part, value("last"), " · 2");
      page = "account";
      return finish("أُضيف الرسم.");
    }
    case "checkAdjust": {
      const closed = modal === "postClose";
      if (closed) id = payment.lines[0][0];
      const type = closed ? 2 : n("kind"),
        amount = type === 1 ? due(pupil()) : n("value");
      if (!amount || (type !== 2 && amount > due(pupil())))
        return fail("لا يمكن أن يتجاوز الخصم المبلغ المتبقي.");
      pending = {
        id,
        amount,
        delta: type === 2 ? amount : -amount,
        kind: closed ? "تصحيح بعد الإقفال · وصل " + payment.n : kinds[type],
        date: today,
        why: value("why"),
        by: actor(),
        closed,
        original: closed ? payment.date : null,
      };
      return finish("", "check");
    }
    case "decide":
      source = +v;
      pending = waiting[source];
      return finish("", "decide");
    case "approve":
    case "reject": {
      const z = pending,
        x = pupils[z.id];
      if (modal === "decide" && !director()) return true;
      if (
        k === "approve" &&
        (due(x) + z.delta < 0 || (z.kind === "إعفاء" && due(x) !== z.amount))
      )
        return fail("تغيّر المبلغ المتبقي. راجع التسوية من جديد.");
      if (modal === "decide") waiting.splice(source, 1);
      if (k === "reject") {
        audit.unshift({ ...z, rejected: actor() });
        return finish("رُفض الطلب.");
      }
      if (!director() && (z.amount > limit || z.closed)) {
        waiting.unshift(z);
        resetSelection();
        filter = group = 0;
        q = "";
        page = "adjustments";
        return finish("بانتظار اعتماد المديرة.");
      }
      approveReduction(z);
      return finish("اعتُمدت التسوية وحُدّث الكشف.");
    }
    case "apply":
      return finish("", "apply");
    case "useCredit": {
      const x = family().filter(due)[n("target")];
      if (n("value") > due(x)) return fail("المبلغ أكبر من المتبقي.");
      x.paid += n("value");
      uses.unshift({
        id: x.id,
        amount: n("value"),
        date: today,
        kind: "تخصيص رصيد",
        why: chargeLabel(x),
        by: actor(),
      });
      return finish("خُصص الرصيد.");
    }
    case "refund":
      if (!d) {
        id = 0;
        page = "account";
      }
      if (!creditOf(pupil())) return finish("لا يوجد رصيد متاح للردّ.");
      return finish("", "refund");
    case "reviewRefund":
      const available =
        sum(
          journal
            .filter(
              (z) =>
                !z.reason &&
                z.date <= value("when") &&
                owner(pupils[z.lines[0][0]]) === owner(pupil()),
            )
            .map((z) => z.credit),
        ) -
        sum(
          [...uses, ...refunds]
            .filter(
              (z) =>
                z.date <= value("when") &&
                owner(pupils[z.id]) === owner(pupil()),
            )
            .map((z) => z.amount),
        );
      if (
        value("when") > today ||
        value("when") < "2027-01-01" ||
        available < n("value")
      )
        return fail("اختر تاريخًا من الفترة المفتوحة يتوفّر فيه الرصيد المطلوب.");
      pending = {
        id,
        kind: "ردّ رصيد",
        date: value("when"),
        amount: n("value"),
        cash: !n("method"),
        why: value("why"),
        by: actor(),
        after: creditOf(pupil()) - n("value"),
        index: refunds.length,
      };
      return finish("", "reviewRefund");
    case "returnCredit":
      if (modal === "reviewRefund") refunds.push(pending);
      return finish("رُدّ المبلغ.", "voucher");
    case "voucher":
      pending = refunds[+v];
      return finish("", "voucher");
  }
  return false;
}
