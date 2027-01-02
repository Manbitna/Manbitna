const reduction = (i) => draft.reductions.find((z) => z.id === i);
const remaining = (i) => due(pupils[i]) - (reduction(i)?.amount || 0);
const totalDue = () => sum(draft.lines.map(([i]) => remaining(i)));
const needsDirector = () =>
  !director() && sum(draft.reductions.map((z) => z.amount)) > limit;
function recalculate() {
  draft.amount = 0;
  draft.credit = 0;
  for (const line of draft.lines) {
    const entered = draft.entered[line[0]];
    line[1] = Math.min(remaining(line[0]), entered);
    draft.amount += entered;
    draft.credit += entered - line[1];
  }
}
function availableCharges() {
  return family().filter(
    (x) => due(x) && !draft.lines.some(([i]) => i === x.id),
  );
}
function pickPayment() {
  const adding = modal === "addPayment";
  const choices = adding ? availableCharges() : family().filter(due);
  return `<h2>${adding ? "إضافة إلى الدفعة" : "اختر الطالب"}</h2><p>${owner(pupil())}</p><div class="charge-picker">${choices.map((x) => row(`<b>${chargeLabel(x)}</b><small>${groups[x.g]} · المستحق ${da(due(x))}</small>`, iconButton((adding ? "include:" : "collect:") + x.id, (adding ? "إضافة " : "تحصيل رسوم ") + chargeLabel(x), adding ? "plus" : "banknote"))).join("")}</div>`;
}
function changeSelection(action, i) {
  if (action === "include" && availableCharges().some((x) => x.id === i)) {
    draft.lines.push([i, 0]);
    draft.entered[i] = 0;
  } else if (action === "exclude" && draft.lines.length > 1) {
    draft.lines = draft.lines.filter(([key]) => key !== i);
    draft.reductions = draft.reductions.filter((z) => z.id !== i);
    delete draft.entered[i];
    id = draft.lines[0][0];
  }
  recalculate();
}
const increment = 100;
function snapPayment(range) {
  const max = +range.max,
    value = +range.value;
  const rounded = Math.round(value / increment) * increment;
  range.value =
    max - value <= Math.abs(value - rounded) ? max : Math.min(max, rounded);
}
function stepPayment(event) {
  const t = event.target;
  if (!t.matches(".allocation")) return;
  const up = ["ArrowLeft", "ArrowUp"].includes(event.key);
  if (!up && !["ArrowRight", "ArrowDown"].includes(event.key)) return;
  event.preventDefault();
  const steps = +t.value / increment;
  t.value = (up ? Math.floor(steps) + 1 : Math.ceil(steps) - 1) * increment;
  updatePayment(t);
}
function updatePayment(t) {
  if (t.type === "range") snapPayment(t);
  if (t.dataset.charge !== undefined) {
    const i = +t.dataset.charge;
    draft.entered[i] = Math.max(0, +t.value);
    recalculate();
  }
  for (const frame of frames) {
    const doc = frame.contentDocument;
    for (const field of doc.querySelectorAll(
      ".checkout input,.checkout select",
    )) {
      const i = field.dataset.charge;
      if (field !== t)
        field.value =
          i !== undefined
            ? draft.entered[i]
            : field.id === "method"
              ? +!draft.cash
              : (draft[field.id] ?? "");
      if (field.type === "range") {
        field.setAttribute("aria-valuetext", field.value + " دج");
      }
    }
    for (const [i, n] of draft.lines) {
      const target = doc.querySelector('[data-balance="' + i + '"]');
      if (target) target.innerHTML = balance(i, n);
    }
    doc.querySelector("#credit").innerHTML = creditText();
    doc.querySelector(".pay-meta summary").textContent = paymentDate();
    const total = doc.querySelector("#combined");
    if (total) total.innerHTML = da(draft.amount);
  }
}
function paymentDate() {
  if (!draft.date) return "اختر التاريخ";
  return draft.date === today
    ? "اليوم، 8 جانفي"
    : Number(draft.date.slice(-2)) + " جانفي";
}
function payMeta() {
  return `${draft.cash ? "نقدًا" : "تحويل بنكي"} · ${draft.date === today ? "اليوم، 8 جانفي" : safe(draft.date)}${draft.reference ? " · " + safe(draft.reference) : ""}`;
}
function balance(i, n) {
  return remaining(i) === n ? "سداد كامل" : "يبقى " + da(remaining(i) - n);
}
function paymentLine([i, n]) {
  const x = pupils[i],
    max = remaining(i),
    z = reduction(i);
  const remove =
    draft.lines.length > 1
      ? iconButton(
          "exclude:" + i,
          "إزالة " + chargeLabel(x) + " من الدفعة",
          "minus",
        )
      : "";
  const name = chargeLabel(x);
  return `<section class="payment-line">
 <div class="pay-head"><b>${name}</b>${remove}</div>
 ${z ? `<small>${z.kind} · ${da(z.amount)}</small>` : ""}
 ${
   max && !needsDirector()
     ? `<div class="amount-row"><label>المبلغ المستلم (دج)<input type="number" inputmode="numeric" id="${i === id ? "amount" : "amount-" + i}" data-charge="${i}" min="0" value="${draft.entered[i]}" aria-label="المبلغ المستلم · ${name}"></label>
 <div>المستحق<b>${da(max)}</b></div></div>
 <input class="allocation" type="range" min="0" max="${max}" step="1" value="${n}" data-charge="${i}" aria-label="دفعة ${name}" aria-valuetext="${n} دج">
 <div class="pay-scale"><span>${da(0)}</span><strong data-balance="${i}">${balance(i, n)}</strong><span>${da(max)}</span></div>`
     : `<strong>${max ? "بعد الاعتماد · " + da(max) : "لا شيء للدفع"}</strong>`
 }
 </section>`;
}
function reductionButton() {
  return iconButton(
    "reduce",
    draft.reductions.length ? "تعديل التسويات" : "تخفيض أو إعفاء",
    "percent",
  );
}
function paymentOptions() {
  return `<section class="payment-options">
 <div role="group" aria-label="طريقة الدفع" class="pay-method">
 <button data-act="cash" aria-pressed="${draft.cash}">نقدًا</button>
 <button data-act="transfer" aria-pressed="${!draft.cash}">تحويل بنكي</button>
 </div>
 <details class="pay-meta" ${!draft.cash || draft.reference ? "open" : ""}>
 <summary>${paymentDate()}</summary>
 <div class="pay-fields">
 <label>التاريخ<input type="date" id="date" value="${draft.date}" max="${today}" min="2027-01-01"></label>
 <label>المرجع (اختياري)<input id="reference" maxlength="60" value="${safe(draft.reference || "")}"></label>
 </div></details></section>`;
}
function payForm() {
  const dueNow = totalDue(),
    request = needsDirector(),
    more = availableCharges();
  const anotherStudent = more.some(
    (x) => !draft.lines.some(([i]) => pupils[i].name === x.name),
  );
  const only = more.length === 1 ? more[0] : null;
  const add = only
    ? btn(
        "include:" + only.id,
        "إضافة " +
          (only.kind || !anotherStudent ? chargeLabel(only) : only.name),
        "soft named-add",
      )
    : more.length
      ? iconButton(
          "addPayment",
          anotherStudent ? "إضافة طالب" : "إضافة رسم",
          anotherStudent ? "user-plus" : "plus",
        )
      : "";
  const review = request
    ? "مراجعة الطلب"
    : dueNow
      ? `مراجعة الدفعة · <span id="combined">${da(draft.amount)}</span>`
      : "مراجعة التسويات";
  return `<div class="checkout"><div class="payer-line"><div><h2>تسجيل دفعة</h2><small>${offline(pupil()) ? "" : "الدافع · " + pupil().payer}</small></div><div class="payment-tools">${add}${reductionButton()}</div></div>
 ${draft.lines.map(paymentLine).join("")}
 ${request ? `<p>تجاوز مجموع التسويات حدّ الاعتماد (${da(limit)}). لن تُسجّل دفعة قبل موافقة المديرة.</p>` : dueNow ? `<div id="credit">${creditText()}</div>${paymentOptions()}` : "<p>لم يبقَ مبلغ للدفع. لن يصدر وصل.</p>"}
 ${actions("review", review)}</div>`;
}
function creditText() {
  return draft.credit < 0
    ? "التوزيع أكبر من المبلغ المستلم"
    : draft.credit
      ? "رصيد غير موزّع · " + da(draft.credit)
      : "";
}
function reductionForm() {
  return `<h2>تخفيض أو إعفاء</h2><p>اختر لكل طالب ما يناسبه. الإعفاء يشمل المبلغ المتبقي فقط.</p>
 ${draft.lines
   .map(([i]) => {
     const z = reduction(i);
     return `<div class="adjust-line">${row(`<b>${chargeLabel(pupils[i])}</b><small>المتبقي ${da(due(pupils[i]))}</small>`, `<select aria-label="${chargeLabel(pupils[i])}" data-reduce="${i}">${options(["دون تغيير", "تخفيض", "إعفاء"], z ? (z.kind === "إعفاء" ? 2 : 1) : 0)}</select>`)}
 <div class="cut" ${z?.kind === "تخفيض" ? "" : "hidden"}><label>قيمة التخفيض بالدينار<input type="number" id="cut-${i}" min="1" max="${due(pupils[i])}" value="${z?.amount || ""}"></label></div></div>`;
   })
   .join("")}
 ${field("why", "سبب التخفيض أو الإعفاء", draft.reductions[0]?.why || "")}
 <footer>${btn("edit", "إلغاء")}${primary("stage", "تحديث المبلغ")}</footer>`;
}
function stageReductions(d, error) {
  const changes = [],
    why = d.querySelector("#why").value.trim();
  for (const choice of d.querySelectorAll("[data-reduce]")) {
    const type = +choice.value,
      i = +choice.dataset.reduce;
    if (!type) continue;
    const amount =
      type === 2 ? due(pupils[i]) : +d.querySelector("#cut-" + i).value;
    if (!Number.isSafeInteger(amount) || amount <= 0 || amount > due(pupils[i]))
      return error("تحقّق من قيمة التخفيض للطالب " + pupils[i].name);
    if (!why) return error("أدخل سبب التخفيض أو الإعفاء.");
    changes.push({
      id: i,
      kind: kinds[type - 1],
      amount,
      delta: -amount,
      why,
      by: actor(),
      date: today,
    });
  }
  const before = draft.lines.map(([i]) => remaining(i));
  draft.reductions = changes;
  draft.lines.forEach(([i], j) => {
    if (before[j] !== remaining(i))
      draft.entered[i] =
        draft.entered[i] === before[j]
          ? remaining(i)
          : Math.min(draft.entered[i], remaining(i));
  });
  recalculate();
  modal = "pay";
  render();
}
function reviewPayment() {
  const request = needsDirector(),
    collect = !request && totalDue() > 0;
  const title = request
    ? "طلب اعتماد المديرة"
    : collect
      ? "تأكيد استلام " + da(draft.amount)
      : "تأكيد التسويات";
  const changes = draft.reductions
    .map((z) => row(z.kind + " · " + chargeLabel(pupils[z.id]), da(z.amount)))
    .join("");
  const warning =
    draft.credit &&
    (availableCharges().length ||
      draft.lines.some(([i, n]) => n < remaining(i)));
  return `<h2>${title}</h2><b>${owner(pupil())}</b>
 ${changes ? changes + `<p>السبب · ${safe(draft.reductions[0].why)}</p>` : ""}
 ${collect ? `<h3>${payMeta()}</h3>${split()}${warning ? "<p>سيُحفظ رصيد رغم وجود رسوم مستحقة. تأكّد من التوزيع قبل التسجيل.</p>" : ""}` : request ? "<p>يبقى الكشف كما هو إلى حين الاعتماد. لن تُسجّل دفعة.</p>" : "<p>لا يوجد مبلغ للدفع. لن يصدر وصل.</p>"}
 <footer>${btn("edit", "تعديل")}${primary("record", request ? "إرسال الطلب" : collect ? "تسجيل وإصدار وصل" : "اعتماد التسويات")}</footer>`;
}
