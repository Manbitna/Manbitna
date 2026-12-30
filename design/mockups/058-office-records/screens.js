const $ = (s) => document.querySelector(s);
const icon = (name) =>
  `<svg aria-hidden="true"><use href="../../../static/icons.svg#i-${name}"/></svg>`;
const link = (key, label, cls = "") =>
  `<a class="${cls}" href="#${key}">${label}</a>`;
const btn = (label, i = "", task = label, cls = "") =>
  `<button class="${cls}" data-task="${task}">${i ? icon(i) : ""}${label}</button>`;
const mini = (i, label, task = label) =>
  `<button class="mini" title="${label}" aria-label="${label}" data-task="${task}">${icon(i)}</button>`;
const tag = (text, c = "", i = "") =>
  `<span class="tag ${c}">${i ? icon(i) : ""}${text}</span>`;
const heading = (title, i = "", action = "") =>
  `<header class="spread"><h2 class="t-heading">${i ? icon(i) : ""}${title}</h2>${action}</header>`;
const facts = (rows) =>
  `<dl class="facts">${rows.map(([k, v, field]) => `<div><dt>${k}</dt><dd ${field ? `data-field="${field}"` : ""}>${v}</dd></div>`).join("")}</dl>`;
const more = (task) => mini("ellipsis", "إجراءات أخرى", task);
const edit = (task) => btn("تعديل", "pencil", task, "quiet");
const printButton = mini("printer", "طباعة");
const groupName = "حلقة الريحان";
const student = "مريم بن سالم";
let unknown = "وليّ أمر بلا اسم · 083";
const phone = '<bdi dir="ltr">05•• •• 41 83</bdi>';
const views = {
  overview: [
    "Student",
    "The student’s details and account sit beside links to the group, schedule and progress.",
  ],
  family: [
    "Family links",
    "Contact order, relationship checks and permissions stay with each guardian.",
  ],
  directory: [
    "Guardians",
    "Phone verification, identity and account state have separate labels. Try the phone filter.",
  ],
  guardian: [
    "Guardian profile",
    "The phone history stays with the number. Adding an email comes before inviting.",
  ],
  group: [
    "Group roster",
    "One add action and a full-width roster keep the guardian and relationship readable.",
  ],
  progress: [
    "Progress",
    "Only the current period appears in the summary. Detail screens are outside this review.",
  ],
};
let searchText = "",
  refine = "",
  page,
  period = 0,
  previous = 0;
const nav = (items, index) =>
  `<nav class="tabs">${items.map(([name, target], j) => `<a class="tab" ${index === j ? 'aria-current="page"' : ""} ${target ? 'href="#' + target + '"' : 'href="#' + page + '" data-task="' + name + '"'}>${name}</a>`).join("")}</nav>`;
function band(name, subtitle, actions, back, face = "") {
  return `<header class="band lattice"><div class="flexrow">${back ? link(back, icon("arrow-right") + '<span class="visually-hidden">رجوع</span>', "hdr-btn") : ""}
  ${face ? `<span class="face">${face}${page === "family" || page === "overview" ? mini("camera", "تغيير الصورة") : ""}</span>` : ""}<div><h1 class="t-title">${name}</h1>${subtitle ? `<div class="sub">${subtitle}</div>` : ""}</div></div><div class="flexrow">${actions}</div></header>`;
}
function rail() {
  const items = [
    "الرئيسية",
    "الإشعارات",
    "اليوم",
    "الجدول",
    "الطلاب",
    "المجموعات",
    "المعلّمون",
    "الموظفون",
    "الرسائل",
    "المالية",
  ];
  const icons = [
    "house",
    "bell",
    "sun",
    "calendar-days",
    "graduation-cap",
    "users",
    "user",
    "id-card",
    "message-circle",
    "banknote",
  ];
  return `<div class="flexrow school">${icon("school")}<strong>مدرسة المنار<br>القرآنية</strong><span class="push">${icon("chevron-down")}</span></div>
  <div class="railitem find">${icon("search")}بحث وإجراءات <kbd class="push" dir="ltr">⌘ K</kbd></div>
  ${items.map((item, j) => `<a class="railitem" ${j === (page === "group" ? 5 : 4) ? 'aria-current="page"' : ""} ${j === 4 ? 'href="#overview"' : j === 5 ? 'href="#group"' : ""}>${icon(icons[j])}${item}</a>`).join("")}
  <div style="margin-top:auto"><hr><div class="railitem">${icon("settings")}إدارة المدرسة</div><div class="railitem">${icon("download")}تثبيت التطبيق</div>
  <div class="flexrow person"><span class="face">س</span><div>سليم مراد<div class="sub">المدير</div></div>${icon("chevron-down")}</div></div>`;
}
const jump = (i, label, target, description = "") =>
  `<a class="spread line" ${target ? 'href="#' + target + '"' : 'href="#' + page + '" data-task="' + label + '"'}><div class="flexrow">${icon(i)}<div>${label}<small class="sub">${description}</small></div></div>${icon("chevron-left")}</a>`;
const account = (who) =>
  `<section class="box">${heading("حساب الدخول", "mail")}<div class="spread line">لا يوجد حساب ${who === "وليّ الأمر" && contact.email ? "" : tag("بلا بريد")}</div>${btn("دعوة", "mail", "دعوة " + who, "full")}</section>`;
function profile() {
  return (
    band(
      student,
      "الرقم المدرسي 124　 ·　 مسجّلة منذ 14 ديسمبر 2026",
      btn("طلب حضور وليّ الأمر", "bell", "طلب حضور وليّ الأمر", "white") +
        more("إجراءات الطالبة"),
      "group",
      "م",
    ) +
    nav(
      [
        ["نظرة عامة", "overview"],
        ["أولياء الأمور", "family"],
        ["المجموعات"],
        ["السجل"],
        ["السلوك"],
      ],
      page === "family" ? 1 : 0,
    )
  );
}
const learner = {
  insurance: "غير مؤمّنة",
  latin: "Meriem Ben Salem",
  birth: "2016-10-03",
  sex: "أنثى",
};
const contact = { name: "", language: "العربية", email: "" };
const safe = (value) =>
  String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const birthLabel = () =>
  new Intl.DateTimeFormat("ar-DZ-u-nu-latn", {
    dateStyle: "long",
    timeZone: "UTC",
  }).format(new Date(learner.birth));
function inlineEdit(trigger) {
  const pupil = page === "overview";
  const record = pupil ? learner : contact;
  const panel = trigger.closest("section");
  const choices = {
    sex: ["أنثى", "ذكر"],
    insurance: ["غير مؤمّنة", "مؤمّنة"],
    language: ["العربية", "الفرنسية"],
  };
  const form = document.createElement("form");
  form.className = "flexrow inlineEdit";
  form.id = "edit-facts";
  form.innerHTML = `<button class="primary" type="submit">حفظ</button><button type="button" class="quiet" data-task="cancel">إلغاء</button>`;
  trigger.replaceWith(form);
  for (const cell of panel.querySelectorAll("dd[data-field]")) {
    const key = cell.dataset.field;
    const input = document.createElement(choices[key] ? "select" : "input");
    if (choices[key])
      for (const option of choices[key]) input.add(new Option(option, option));
    else
      input.type =
        key === "birth" ? "date" : key === "email" ? "email" : "text";
    if (["latin", "email", "birth"].includes(key)) input.dir = "ltr";
    input.name = key;
    input.value = record[key];
    input.required = key === "birth";
    input.setAttribute("aria-label", cell.previousElementSibling.textContent);
    input.setAttribute("form", form.id);
    cell.replaceChildren(wrapField(input));
  }
  panel.querySelector("dd [form]").focus({ preventScroll: true });
  panel.onkeydown = (e) => {
    if (e.key === "Escape") render();
  };
  form.onsubmit = (e) => {
    e.preventDefault();
    const values = Object.fromEntries(new FormData(form));
    const changed = Object.keys(values).filter(
      (k) => record[k] !== values[k].trim(),
    );
    const commit = () => {
      for (const key of changed) record[key] = values[key].trim();
      if (!pupil)
        unknown = guardians[0] = safe(contact.name) || "وليّ أمر بلا اسم · 083";
      render();
    };
    if (!changed.some((k) => !pupil || ["birth", "sex"].includes(k)))
      return commit();
    show(
      "تأكيد التصحيح",
      `<form><label>سبب التصحيح<input name="reason" required maxlength="500"></label><button class="primary full" type="submit">تأكيد الحفظ</button></form>`,
    );
    modal.querySelector("form").onsubmit = (event) => {
      event.preventDefault();
      modal.close();
      commit();
    };
  };
}
function overview() {
  return (
    profile() +
    `<div class="grid"><div class="stackx"><section class="box">${heading("بيانات الطالبة", "id-card", edit("تعديل بيانات الطالبة"))}
  ${facts([
    ["تاريخ الميلاد", birthLabel(), "birth"],
    ["الجنس", learner.sex, "sex"],
    ["التأمين", learner.insurance, "insurance"],
    ["الاسم باللاتينية", safe(learner.latin) || "غير مسجّل", "latin"],
  ])}</section>
  <section class="box">${heading("التواصل مع الأسرة", "users", link("family", "عرض أولياء الأمور"))}
  <div class="spread line"><div>${priority[0] ? "سمية بن سالم" : link("guardian", unknown)}<div class="sub">جهة الاتصال الأولى · ${priority[0] ? "الأم" : "صلة أخرى"}</div></div><div>${priority[0] ? "<bdi>06•• •• 75 12</bdi>" : phone}<div class="sub">${priority[0] ? "رقم مؤكّد" : "رقم غير مؤكّد"}</div></div>${btn("اتصال", "phone")}</div></section></div>
  <div class="stackx"><section class="box">${heading("المتابعة")}${jump("users", groupName, "group", "تحفيظ القرآن")}${jump("calendar", "الجدول")}${jump("book-open", "متابعة الحفظ", "progress")}</section>${account("الطالبة")}</div></div>`
  );
}
function wrapField(input) {
  input.className = "field-input";
  const wrap = document.createElement("span");
  wrap.className = "field-wrap";
  wrap.append(input);
  if (input.tagName === "SELECT") {
    wrap.classList.add("select-wrap");
    wrap.insertAdjacentHTML(
      "beforeend",
      `<span class="select-chevron">${icon("chevron-down")}</span>`,
    );
  }
  return wrap;
}
const permissions = [
  [true, false, false],
  [true, true, true],
];
const grantLabels = ["إشعارات الحضور", "الاطلاع على الرسوم", "دفع الرسوم"];
const grantValues = [
  ["غير مفعّلة", "مفعّلة"],
  ["غير مسموح", "مسموح"],
  ["غير مكلّف", "مكلّف"],
];
let priority = [0, 1],
  draft = null;
function grants(id) {
  return `<div class="grants" data-person="${id}">${grantLabels.map((label, j) => `<div><span class="sub">${label}</span><strong>${grantValues[j][+permissions[id][j]]}</strong></div>`).join("")}<span class="flexrow">${mini("pencil", "تعديل الصلاحيات", "editRights")}</span></div>`;
}
function editRights(row) {
  const id = +row.dataset.person;
  row.querySelectorAll("strong").forEach((cell, j) => {
    const field = document.createElement("select");
    field.setAttribute("aria-label", grantLabels[j]);
    grantValues[j].forEach((v, k) => field.add(new Option(v, k)));
    field.selectedIndex = +permissions[id][j];
    cell.replaceChildren(wrapField(field));
  });
  row.querySelector(".flexrow").innerHTML =
    mini("check", "حفظ الصلاحيات", "saveRights") +
    mini("x", "إلغاء", "cancelRights");
  row.querySelector("select").focus({ preventScroll: true });
}
function saveRights(row) {
  const id = +row.dataset.person;
  const next = Array.from(
    row.querySelectorAll("select"),
    (s) => s.value === "1",
  );
  if (next.every((v, j) => v === permissions[id][j])) {
    row.outerHTML = grants(id);
    return;
  }
  show(
    "تأكيد تعديل الصلاحيات",
    `<form><label>تاريخ السريان<input class="field-input" type="date" min="2026-12-29" value="2026-12-29" required></label><label>سبب التعديل<input class="field-input" name="reason" minlength="3" required></label><button class="primary full" type="submit">تأكيد الحفظ</button></form>`,
  );
  modal.querySelector("form").onsubmit = (e) => {
    e.preventDefault();
    const date = modal.querySelector("[type=date]").value;
    modal.close();
    if (date === "2026-12-29") permissions[id] = next;
    row.outerHTML =
      grants(id) +
      (date === "2026-12-29"
        ? ""
        : `<p class="sub">تسري التعديلات في <bdi>${date}</bdi></p>`);
  };
}
function family() {
  const actions = draft
    ? btn("حفظ الترتيب", "check", "saveOrder", "primary") +
      btn("إلغاء", "", "cancelOrder")
    : btn("تعديل الترتيب", "arrow-up-down", "editOrder", "quiet") +
      btn("إضافة وليّ أمر", "user-plus", "إضافة وليّ أمر", "primary");
  return (
    profile() +
    `<div class="spread"><h2 class="t-heading">ترتيب الاتصال</h2><div class="flexrow">${actions}</div></div>` +
    (draft || priority)
      .map((id, pos) => {
        const buttons = draft
          ? mini("arrow-up", "تقديم", "up").replace(
              "<button",
              pos ? "<button" : "<button disabled",
            ) +
            mini("arrow-down", "تأخير", "down").replace(
              "<button",
              pos === draft.length - 1 ? "<button disabled" : "<button",
            )
          : btn("اتصال", "phone") +
            (id ? "" : btn("دعوة", "mail", "دعوة وليّ الأمر")) +
            more("إجراءات الصلة");
        return `<section class="box" data-position="${pos}"><div class="spread"><div class="flexrow"><span class="face">${pos + 1}</span><div>
  <div class="flexrow"><strong>${id ? "سمية بن سالم" : link("guardian", unknown)}</strong>${tag(id ? "الأم · صلة موثّقة" : "صلة أخرى · غير موثّقة", id ? "ok" : "")}</div>
  <div class="sub">${id ? "<bdi>06•• •• 75 12</bdi> · رقم مؤكّد · لديها حساب" : phone + " · رقم غير مؤكّد" + (contact.email ? "" : " · بلا بريد")}</div></div></div>
  <div class="flexrow">${buttons}</div></div>${draft ? "" : grants(id)}</section>`;
      })
      .join("") +
    link("directory", "دليل أولياء الأمور " + icon("arrow-left"))
  );
}
function guardian() {
  return (
    band(
      unknown,
      "ملف وليّ الأمر",
      btn(
        "تسجيل تحقّق في المكتب",
        "shield-check",
        "تسجيل تحقّق في المكتب",
        "white",
      ),
      "directory",
      "",
    ) +
    `<div class="grid"><div class="stackx"><section class="box">${heading("بيانات التواصل", "id-card", edit("تعديل الاسم واللغة والبريد"))}
  ${facts([
    ["الاسم بالعربية", safe(contact.name) || "لم يُسجّل بعد", "name"],
    ["لغة التواصل", contact.language, "language"],
    ["البريد الإلكتروني", safe(contact.email) || "غير مسجّل", "email"],
    ["الهوية", "غير موثّقة"],
  ])}
</section>
  <section class="box">${heading("الأبناء", "graduation-cap")}<div class="spread line"><div>${link("family", student)}<div class="sub">الرقم المدرسي 124 · مسجّلة</div></div>${tag("صلة أخرى · غير موثّقة")}</div>${grants(0)}</section></div>
  <div class="stackx"><section class="box">${heading("الهاتف", "phone", btn("تغيير الرقم", "pencil", "تغيير الرقم", "quiet"))}<div class="spread line"><div><strong>${phone}</strong><div class="sub">الرقم غير مؤكّد</div></div>${btn("اتصال", "phone")}</div>
  <details><summary>سجلّ أرقام الهاتف ${icon("chevron-down")}</summary><p>${phone} · منذ 14 ديسمبر 2026 · 5 رجب 1448 هـ</p></details></section>${account("وليّ الأمر")}</div></div>`
  );
}
const guardians = [
  unknown,
  "سمية بن سالم",
  "أمين خالدي",
  "نورة بن عيسى",
  "خالد بن موسى",
  "مليكة رحماني",
  "سعيد بن عمر",
  "عائشة علال",
  "عمر حكيم",
  "يمينة بوزيد",
];
const pupils = [
  student,
  "سارة بن سالم",
  "ليان خالدي",
  "إيناس بن عيسى",
  "نور بن موسى",
  "آية رحماني",
  "هبة بن عمر",
  "إسراء علال",
  "ريم حكيم",
  "صفية بوزيد",
];
const states = ["بلا بريد", "لديه حساب", "دعوة مرسلة", "بلا حساب"];
let filter = 0,
  sort = -1,
  order = 0,
  hidden = [];
function listing() {
  const group = page === "group";
  const columns = group
    ? ["الطالبة", "تاريخ الميلاد", "وليّ الأمر", "صلة القرابة", "التسجيل"]
    : ["وليّ الأمر", "الأبناء", "الهوية", "الهاتف", "تأكيد الرقم", "الحساب"];
  const names = group ? pupils : guardians;
  const head = group
    ? band(
        groupName,
        "تحفيظ القرآن للبنات　 ·　 <bdi>2026 / 2027</bdi>",
        btn("إضافة طالب", "plus", "إضافة طالب", "white") +
          more("إدارة المجموعة"),
      ) +
      nav([["الطلاب", "group"], ["الجدول"], ["متابعة الحفظ"]], 0) +
      `<div class="spread"><div class="flexrow">${icon("user")} المعلّمة <strong>نادية زيدان</strong>　 ${icon("calendar")} الجمعة والسبت　 <span class="sub">السعة بلا حدّ</span></div>${btn("تفاصيل المجموعة", "chevron-down", "تفاصيل المجموعة", "quiet")}</div>`
    : band("أولياء الأمور", "", btn("دعوة من بلا حساب", "mail")) +
      nav(
        [
          ["الطلاب"],
          ["أولياء الأمور", "directory"],
          ["ملاحظات السلوك"],
          ["طلبات الحضور"],
        ],
        1,
      );
  const filters = group
    ? ["الحاليون 10", "المغادرون 0"]
    : [
        "الكل 10",
        "رقم غير مؤكّد " + guardians.filter((_, j) => j % 2 === 0).length,
      ];
  const data = names.map((n, j) =>
    group
      ? [
          n,
          [
            birthLabel(),
            "12 مارس 2014",
            "19 جانفي 2015",
            "5 فيفري 2013",
            "17 ماي 2016",
            "8 جوان 2014",
            "23 أفريل 2015",
            "9 سبتمبر 2016",
            "15 مارس 2014",
            "7 أوت 2013",
          ][j],
          guardians[j],
          [
            "صلة أخرى",
            "الأم",
            "الأب",
            "الأم",
            "الأب",
            "الأم",
            "الأب",
            "الأم",
            "الأب",
            "الأم",
          ][j],
          "مسجّلة",
        ]
      : [
          n,
          j === 1 ? 2 : 1,
          j % 3 ? "موثّقة" : "غير موثّقة",
          j === 3 || j === 7
            ? "غير مسجّل"
            : j
              ? "06•• •• " +
                [
                  "",
                  "75 12",
                  "38 16",
                  "",
                  "52 18",
                  "37 20",
                  "62 17",
                  "",
                  "27 36",
                  "13 22",
                ][j]
              : "05•• •• 41 83",
          j === 3 || j === 7 ? "—" : j % 2 ? "مؤكّد" : "غير مؤكّد",
          j === 0 && contact.email ? states[3] : states[j % 4],
        ],
  );
  const content =
    head +
    `<section class="box sheetx"><div class="tools">${filters.map((v, j) => btn(v, "", "filter" + j, "quiet " + (j === filter ? "current" : ""))).join("")}
  <label class="searchx">${icon("search")}<input type="search" aria-label="بحث" placeholder="${group ? "ابحث باسم الطالب" : "ابحث بالاسم أو رقم الهاتف"}"></label>
  <select id="refine" aria-label="${group ? "صلة القرابة" : "الحساب"}"><option value="">${group ? "كل الصلات" : "كل الحسابات"}</option>${(group ? ["الأب", "الأم", "صلة أخرى"] : states).map((v) => `<option>${v}</option>`).join("")}</select>
  <div class="flexrow push">${mini("columns", "اختيار الأعمدة")}${printButton}</div></div><div id="bulk"></div>
  <table><thead><tr><th><input type="checkbox" aria-label="تحديد الكل" id="all"></th>${columns.map((v, j) => `<th>${btn(v, sort === j && order ? (order === 1 ? "arrow-up" : "arrow-down") : "arrow-up-down", "sort" + j, "quiet")}</th>`).join("")}<th style="text-align:end">${group ? "حساب وليّ الأمر" : "الإجراءات"}</th></tr></thead><tbody></tbody></table><footer class="sub"></footer></section>`;
  $("main").innerHTML = content;
  const query = $("input[type=search]");
  query.value = searchText;
  $("#refine").value = refine;
  $("#refine").onchange = (e) => {
    refine = e.target.value;
    draw();
  };
  function draw() {
    const match = data.filter(
      (r) =>
        (!refine || r[group ? 3 : 5] === refine) &&
        (!filter || (!group && r[4] === "غير مؤكّد")) &&
        [r[0], group ? "" : r[3]]
          .join("")
          .replaceAll(" ", "")
          .includes(query.value.replaceAll(" ", "")),
    );
    if (order)
      match.sort(
        (a, b) => order * String(a[sort]).localeCompare(String(b[sort]), "ar"),
      );
    $("tbody").innerHTML = match
      .map((r) => {
        const j = data.indexOf(r);
        const cells = group
          ? [
              r[1],
              j ? r[2] : link("guardian", r[2]),
              r[3],
              tag(r[4], "ok", "check"),
            ]
          : [
              r[1],
              r[2],
              `<bdi dir="ltr">${r[3]}</bdi>`,
              r[4] === "غير مؤكّد" ? tag(r[4], "warn") : r[4],
              r[5] === "لديه حساب" ? tag(r[5], "ok", "check") : r[5],
            ];
        const invite = j % 4 === 0 || j % 4 === 3;
        return `<tr><td><input aria-label="تحديد ${r[0]}" type="checkbox"></td><td>${j ? "<strong>" + r[0] + "</strong>" : link(group ? "overview" : "guardian", r[0])}</td>
      ${cells.map((c) => "<td>" + c + "</td>").join("")}<td><div class="flexrow">${invite ? btn("دعوة", "mail", "دعوة " + (group ? r[2] : r[0]), "quiet") : group ? tag(states[j % 4]) : ""}${more(group ? "إجراءات الطالبة" : "إجراءات وليّ الأمر")}</div></td></tr>`;
      })
      .join("");
    document
      .querySelectorAll("tr")
      .forEach((tr) => hidden.forEach((j) => (tr.cells[j].hidden = true)));
    $("footer").textContent = match.length
      ? match.length + " من " + data.length
      : "لا توجد نتائج";
    $("#all").checked = false;
    $("#bulk").innerHTML = "";
  }
  query.oninput = () => {
    searchText = query.value;
    draw();
  };
  $("table").onchange = (e) => {
    const checks = [...document.querySelectorAll("tbody input")];
    if (e.target.id === "all")
      checks.forEach((c) => (c.checked = e.target.checked));
    const n = checks.filter((c) => c.checked).length;
    $("#all").checked = n === checks.length && n > 0;
    $("#all").indeterminate = n > 0 && n < checks.length;
    $("#bulk").innerHTML = n
      ? `<div class="tools">عدد المحددين ${n}${btn("دعوة المحددين", "mail")}</div>`
      : "";
  };
  draw();
}
const reportNames = ["الحصيلة", "الغياب", "الحفظ", "التكرار"];
function progress() {
  const dates = [
    ["ديسمبر 2026", "نوفمبر 2026", "أكتوبر 2026"],
    ["الفصل الأول 2026", "الفصل الثالث 2025–2026", "الفصل الثاني 2025–2026"],
    ["2026–2027", "2025–2026", "2024–2025"],
  ][period];
  return (
    band(
      student,
      "متابعة الحفظ　 ·　 وحدة التعلّم صفحة",
      btn("طباعة التقرير", "printer", "طباعة", "white"),
      "overview",
      "م",
    ) +
    `<nav class="tabs">${reportNames.map((name, j) => `<span class="tab" ${j ? 'aria-disabled="true"' : 'aria-current="page"'}>${name}</span>`).join("")}</nav>` +
    `<div class="spread"><div class="flexrow">${mini("chevron-right", "الفترة السابقة").replace("<button", previous ? "<button disabled" : "<button")}<h2 class="t-heading">${dates[previous]}</h2>${mini("chevron-left", "الفترة التالية").replace("<button", previous ? "<button" : "<button disabled")}</div>
    <div class="flexrow">${["الشهر", "الفصل", "السنة"].map((s, j) => btn(s, "", "period" + j, j === period ? "primary" : "quiet")).join("")}</div></div>
    <section class="box results">
    <div>${heading("الغياب", "calendar")}<dl>${[
      ["دون عذر", previous ? 0 : 1],
      ["بعذر", 0],
      ["النقاط المخصومة", previous ? 0 : 1],
    ]
      .map(([k, v]) => `<div class="spread"><dt>${k}</dt><dd>${v}</dd></div>`)
      .join("")}</dl></div>
    <div>${heading("الحفظ", "book-open")}<strong>دون تقييم</strong><p class="sub">لم تسجّل المعلّمة تقييمًا للحفظ في هذه الفترة.</p></div>
    <div>${heading("التكرار", "refresh-cw")}<strong>لا تكليف</strong><p class="sub">لم تحدّد المعلّمة وردًا للتكرار في هذه الفترة.</p></div></section>
    <section class="box">${heading("الأهداف", "clipboard-check", btn("تحديد الأهداف", "plus", "تحديد الأهداف", "quiet"))}<p class="sub">لم تُحدّد أهداف لهذه الفترة.</p><hr>
    ${heading("ملاحظة المعلّمة", "message-circle")}<p class="sub">لم تسجّل المعلّمة ملاحظة لهذه الفترة.</p></section>
    <section class="box"><details><summary>التكريم ${icon("chevron-down")}</summary>لا يوجد تكريم في هذه الفترة.</details><details><summary>الواجبات المنزلية ${icon("chevron-down")}</summary>لا توجد واجبات لهذه الفترة.</details></section>`
  );
}
function render() {
  page = Object.hasOwn(views, location.hash.slice(1))
    ? location.hash.slice(1)
    : "overview";
  $("#review").innerHTML =
    "<strong>Desktop</strong>" +
    Object.entries(views)
      .map(
        ([k, [name]]) =>
          `<a href="#${k}" ${k === page ? 'aria-current="page"' : ""}>${name}</a>`,
      )
      .join("") +
    btn("Design note", "info", "note", "quiet");
  $("#rail").innerHTML = rail();
  if (["directory", "group"].includes(page)) listing();
  else $("main").innerHTML = { overview, family, guardian, progress }[page]();
}
const modal = $("dialog");
function show(title, body) {
  modal.innerHTML = `<header class="spread"><h2 id="modal-title" class="t-heading">${title}</h2>${mini("x", "إغلاق")}</header>${body}`;
  if (!modal.open) modal.showModal();
}
document.addEventListener("click", (e) => {
  const task = e.target.closest("[data-task]")?.dataset.task;
  if (!task) return;
  e.preventDefault();
  const trigger = e.target.closest("[data-task]");
  const row = trigger.closest(".grants");
  if (task === "editRights") return editRights(row);
  if (task === "saveRights") return saveRights(row);
  if (task === "cancelRights") {
    row.outerHTML = grants(+row.dataset.person);
    return;
  }
  if (task === "editOrder") {
    draft = [...priority];
    return render();
  }
  if (task === "saveOrder" || task === "cancelOrder") {
    if (task === "saveOrder") priority = draft;
    draft = null;
    return render();
  }
  if (task === "up" || task === "down") {
    const pos = +trigger.closest("section").dataset.position;
    const to = pos + (task === "up" ? -1 : 1);
    [draft[pos], draft[to]] = [draft[to], draft[pos]];
    render();
    $(`[data-position="${to}"] button:enabled`).focus({ preventScroll: true });
    return;
  }
  if (task === "cancel") return render();
  if (task === "تعديل بيانات الطالبة" || task === "تعديل الاسم واللغة والبريد")
    return inlineEdit(trigger);
  if (task === "دعوة وليّ الأمر" && contact.email)
    return show(
      task,
      safe(contact.email) +
        btn("إرسال الدعوة", "mail", "إغلاق", "primary full"),
    );
  if (task === "إغلاق") return modal.close();
  if (task === "note")
    return show(
      "ملاحظة التصميم",
      '<p lang="en" dir="ltr">' + views[page][1] + "</p>",
    );
  if (task === "طباعة") return window.print();
  if (task.startsWith("filter")) {
    filter = +task.at(-1);
    return listing();
  }
  if (task.startsWith("sort")) {
    const q = $("input[type=search]").value;
    const j = +task.at(-1);
    order = sort !== j || !order ? 1 : order === 1 ? -1 : 0;
    sort = j;
    listing();
    const field = $("input[type=search]");
    field.value = q;
    field.oninput();
    return;
  }
  if (task === "اختيار الأعمدة") {
    const labels = [...document.querySelectorAll("th")].slice(2, -1);
    return show(
      task,
      labels
        .map(
          (v, j) =>
            `<label class="flexrow line"><input type="checkbox" value="${j + 2}" ${hidden.includes(j + 2) ? "" : "checked"}>${v.textContent}</label>`,
        )
        .join("") + btn("تطبيق", "", "apply", "full primary"),
    );
  }
  if (task === "apply") {
    hidden = [...modal.querySelectorAll("input:not(:checked)")].map(
      (i) => +i.value,
    );
    modal.close();
    return listing();
  }
  if (page === "progress") {
    if (task.startsWith("period")) {
      period = +task.at(-1);
      previous = 0;
    } else if (task.startsWith("الفترة")) previous = 1 - previous;
    else return show(task, "تُعرض هنا نافذة تحديد الأهداف.");
    return render();
  }
  const menus = {
    "إجراءات الطالبة": [
      "ملاحظة سلوك",
      "دعوة الطالبة",
      "تسجيل التخرّج",
      "تسجيل الانسحاب",
    ],
    "إجراءات الصلة": ["تعديل الصلة", "إنهاء الصلة"],
    "إجراءات وليّ الأمر": ["عرض الملف", "تعديل البيانات"],
    "إدارة المجموعة": [
      "اختيار مجموعة أخرى",
      "متابعة الفوج",
      "دعوة من بلا حساب",
      "تعديل المجموعة",
      "تكليف معلّم",
      "أرشفة المجموعة",
    ],
    "تفاصيل المجموعة": [
      "نادية زيدان · منذ 14 ديسمبر 2026",
      "مراسلة المعلّمة",
      "إنهاء التكليف",
    ],
  };
  if (menus[task]) {
    const menu = document.createElement("div");
    menu.className = "dv-menu";
    menu.popover = "auto";
    menu.innerHTML = menus[task]
      .map((v) => btn(v === "دعوة الطالبة" ? "دعوة" : v, "", v, "dv-mi"))
      .join("");
    document.body.append(menu);
    menu.onclick = () => menu.hidePopover();
    window.addEventListener("scroll", () => menu.hidePopover(), { once: true });
    menu.ontoggle = () => {
      if (!menu.matches(":popover-open")) {
        trigger.setAttribute("aria-expanded", "false");
        menu.remove();
      }
    };
    trigger.setAttribute("aria-expanded", "true");
    menu.showPopover({ source: trigger });
    const r = trigger.getBoundingClientRect();
    menu.style.left =
      Math.max(8, Math.min(r.left, innerWidth - menu.offsetWidth - 8)) + "px";
    menu.style.top =
      (r.bottom + menu.offsetHeight + 12 > innerHeight
        ? r.top - menu.offsetHeight - 4
        : r.bottom + 4) + "px";
    menu.firstElementChild.focus();
    return;
  }
  if (
    task.startsWith("دعوة") &&
    [
      "دعوة وليّ الأمر",
      "دعوة الطالبة",
      ...guardians.filter((_, j) => j % 4 === 0).map((n) => "دعوة " + n),
    ].includes(task)
  )
    return show(
      task,
      '<label>البريد الإلكتروني<input type="email" placeholder="name@example.org" dir="ltr"></label>' +
        btn("إرسال الدعوة", "mail", "إغلاق", "primary full"),
    );
  if (task === "المجموعات") return show(task, link("group", groupName));
  show(
    task,
    '<p class="sub">هذه معاينة للتصميم فقط. لن يتغيّر أيّ سجلّ ولن تُرسل أيّ رسالة.</p>',
  );
});
window.onhashchange = () => {
  draft = null;
  modal.close();
  searchText = refine = "";
  filter = order = period = previous = 0;
  hidden = [];
  render();
  scrollTo(0, 0);
};
render();
