#!/usr/bin/env python3
"""Builds index.html (and <dir>/sheets.html, printed to sheets.pdf with Chrome) from pages captured from the demo app.

Usage: python3 build.py <dir with today, said, regg3, note and director .html captures>. Fictional demo data only.
"""
import json
import pathlib
import re
import sys

import sheets as S

src, here = pathlib.Path(sys.argv[1]), pathlib.Path(__file__).parent


def I(n, c="icon icon-md"):
    return f'<svg class="{c}" aria-hidden="true"><use href="#i-{n}"/></svg>'


def load(name):
    s = (src / f"{name}.html").read_text()
    s = re.sub(r"<script\b.*?</script>", "", s, flags=re.S)
    s = re.sub(r'<link rel="(?:preload|manifest|icon|apple-touch-icon)"[^>]*>', "", s)
    s = re.sub(r'<div class="demo-strip".*?(?=<div class="app-shell">)', "", s, flags=re.S)
    s = re.sub(r'<template\b.*?</template>', "", s, flags=re.S)
    s = re.sub(r'<dialog class="sheet context-switcher".*?</dialog>', "", s, flags=re.S)
    s = re.sub(r'\shx-[a-z-]+="[^"]*"', "", s)
    s = re.sub(r'href="/s/[^"]*"', 'href="#"', s)
    s = re.sub(r'action="/s/[^"]*"', 'action="#"', s)
    s = re.sub(r'(href|src)="/(css|js|img|fonts)/', r'\1="../../../static/\2/', s)
    s = re.sub(r"<html\b", '<html data-theme="light"', s, count=1)
    return re.sub(r"\n\s*", "\n", s).replace("demo-27b60f9e", "school")


def main_of(page):
    a = page.index("<main")
    return page[page.index(">", a) + 1:page.index("</main>")]


base = load("today")
a, b = base.index("<main"), base.index("</main>")
SHELL = [base[:base.index(">", a) + 1], base[b:]]
CSS = (here / "mock.css").read_text()
SHELL[0] = SHELL[0].replace("</head>", '<link rel="stylesheet" href="../../../static/css/behaviour.css"><link rel="stylesheet" href="../../../static/css/progress.css"><style>' + CSS + "</style></head>")

# ---- pieces of the product -------------------------------------------------------------------------------


def chip(kind, icon, label):
    return f'<span class="chip" data-kind="{kind}">{I(icon, "icon chip-icon")}<span>{label}</span></span>'


def btn(label, variant="secondary", icon="", extra=""):
    return f'<button class="btn" type="button" data-variant="{variant}" {extra}>{I(icon) if icon else ""}<span class="btn-label">{label}</span></button>'


def band(title, sub="", acts=(), back=True):
    bk = f'<a class="hdr-btn" href="#" aria-label="رجوع"><svg class="icon icon-lg" aria-hidden="true" data-mirror="true"><use href="#i-arrow-left"/></svg></a>' if back else ""
    ac = "".join(f'<a class="hdr-btn header-action" href="#">{I(i, "icon icon-lg")}<span>{t}</span></a>' for i, t in acts)
    return (f'<header class="page-header band lattice">{bk}<div class="page-titles band-titles"><h1 class="page-title t-title">{title}</h1>'
            f'{f"<p class=page-sub>{sub}</p>" if sub else ""}</div>{f"<div class=\'page-actions band-actions\'>{ac}</div>" if ac else ""}</header>')


def tabs(cur):
    t = ["الحصص", "السجلات المتأخرة", "الغائبون", "الغيابات والتعويض", "المتابعة الورقية", "الإتاحة للأسر"]
    return '<div class="place-tabs"><nav class="tabs">' + "".join(f'<a class="tab" href="#"{" aria-current=page data-selected=true" if x == cur else ""}><span>{x}</span></a>' for x in t) + "</nav></div>"


def dialog(title, body, actions, wide=False):
    return (f'<dialog class="dialog pe-dlg{" is-wide" if wide else ""}" id="mk" aria-labelledby="mk-t"><div class="dialog-form"><h2 class="dialog-title t-title" id="mk-t">{title}</h2>{body}'
            f'<div class="dialog-actions">{actions}</div></div></dialog>')


def check(label, on=True, hint=""):
    h = f'<small>{hint}</small>' if hint else ""
    return (f'<label class="check"><input class="check-input" type="checkbox"{" checked" if on else ""}><span class="check-mark" aria-hidden="true">{I("check", "icon icon-sm")}</span>'
            f'<span class="check-label">{label}{h}</span></label>')


def select(label, *opts):
    return (f'<div class="field" data-kind="select"><label class="field-label">{label}</label><span class="field-wrap select-wrap"><select class="field-input">'
            + "".join(f"<option>{o}</option>" for o in opts) + f'</select><span class="select-chevron" aria-hidden="true">{I("chevron-down")}</span></span></div>')


# ---- 1. the list -----------------------------------------------------------------------------------------
WAIT = lambda t="بانتظار الإدخال": chip("late", "clock", t)
DONE = chip("present", "check", "أُدخلت")
NEVER = chip("unmarked", "circle-dashed", "لم تُطبع")
ROWS = [("البداية", "حلقة القرآن", S.RACHID, "مرّة واحدة", "0411", chip("late", "triangle-alert", "بقيت تلميذة"), "إدخال"),
        ("الحضور", "الثالثة أ", S.SAID, "هذا الأسبوع", "0412", WAIT("بقي يوم الثلاثاء"), "إدخال"),
        ("الحفظ", "حلقة القرآن", S.RACHID, "الاثنين 28 ديسمبر", "0415", WAIT(), "إدخال"),
        ("الحضور", "حلقة القرآن", S.RACHID, "هذا الأسبوع", "0414", chip("absent", "triangle-alert", "لم تعد"), "إدخال"),
        ("التمارين", "الثالثة أ", S.SAID, "هذا الأسبوع", "0418", chip("neutral", "printer", "عند المعلّم"), "إدخال"),
        ("الحفظ", "حلقة القرآن", S.RACHID, "الأربعاء 30 ديسمبر", "0416", chip("neutral", "printer", "عند المعلّم"), "إدخال")]


def table(rows):
    head = "".join(f'<th role="columnheader" scope="col">{h}</th>' for h in ("الورقة", "المعلّم", "الفترة", "الرقم", "الحالة"))
    body = "".join(
        f'<tr role="row" class="dv-r"><td role="cell" class="dv-ckc"><label class="dv-ck"><input type="checkbox" aria-label="تحديد"></label></td>'
        f'<td role="cell" class="dv-title"><a class="dv-id" href="#">{k} · {g}</a><span class="dv-second">{t} · {p} · {n}</span></td><td role="cell">{t}</td><td role="cell">{p}</td><td role="cell"><bdi>{n}</bdi></td>'
        f'<td role="cell" class="dv-trail">{c}</td><td role="cell" class="dv-end"><div class="dv-acts"><a class="dv-act" href="#">{I("pencil")}<span>{a}</span></a><button type="button" class="dv-more" aria-label="إجراءات أخرى">{I("ellipsis")}</button></div></td></tr>'
        for k, g, t, p, n, c, a in rows)
    return ('<table role="table"><colgroup><col class="dv-cck"><col><col data-w="12"><col data-w="16"><col data-w="8"><col data-w="18"><col style="inline-size:156px"></colgroup>'
            f'<thead role="rowgroup"><tr role="row"><th role="columnheader" class="dv-ckc"><label class="dv-ck"><input type="checkbox" aria-label="تحديد الكل"></label></th>{head}<th role="columnheader"></th></tr></thead><tbody role="rowgroup">{body}</tbody></table>')


def flt(label):
    return f'<label class="dv-filter"><span>{label}</span><span class="dv-sel"><select><option>الكل</option></select>{I("chevron-down")}</span></label>'


LIST = (band("المتابعة الورقية", "للمعلّمين الذين لا يستعملون التطبيق: اطبع أوراقهم، ثم أدخل ما سجّلوه.", [("printer", "طباعة أوراق الأسبوع"), ("circle-check", "استلام الأوراق"), ("pencil", "إدخال ورقة")], False) + tabs("المتابعة الورقية")
        + '<section class="dv" data-dv><div class="dv-vw"><nav class="dv-views"><a class="dv-view" href="#" aria-current="page">لم تُدخل <bdi>6</bdi></a><a class="dv-view" href="#">لم تعد <bdi>1</bdi></a><a class="dv-view" href="#">لم تُطبع <bdi>3</bdi></a><a class="dv-view" href="#">أُدخلت <bdi>21</bdi></a></nav></div>'
        + f'<form class="dv-bar"><div class="dv-search">{I("search")}<input type="search" placeholder="رقم الورقة أو المعلّم أو المجموعة"></div>{flt("المعلّم")}{flt("الورقة")}<button type="button" class="dv-tool is-icon is-end" aria-label="طباعة">{I("printer")}</button></form>'
        + table(ROWS) + '<div class="dv-foot"><span>6 من 6</span></div></section>')

PRINT = dialog("طباعة أوراق الأسبوع",
               '<div class="pe-2">' + select("الأسبوع", "3 إلى 7 جانفي 2027", "27 إلى 31 ديسمبر 2026") + select("المعلّمون", "كل من في المتابعة الورقية (2)", S.SAID, S.RACHID) + "</div>"
               + '<fieldset class="pe-pick"><legend>في كل ملف</legend>' + check("برنامج الأسبوع والإعلانات", True, "يبقى عند المعلّم") + check("الحضور", True, "ورقة لكل مجموعة")
               + check("الحفظ والتكرار", True, "لمجموعات القرآن، ورقة لكل حصة") + check("التمارين", True, "لغير مجموعات القرآن") + check("قسائم ملاحظة سلوك", True, "قسيمتان") + check("طلب إلى الإدارة", True)
               + check("ورقة البداية", False, "لمن لم تُحدَّد وحدة تعلّمه") + check("ورقة آخر الفصل", False, "مرّة في الفصل") + "</fieldset>"
               + '<p class="t-small">11 صفحة في ملف PDF واحد، مرتّبة حسب المعلّم.</p>',
               btn("إلغاء") + btn("طباعة 11 صفحة", "primary", "printer"), True)

ENTER = dialog("إدخال ورقة",
               f'<div class="field"><label class="field-label" for="no">رقم الورقة</label><span class="field-wrap"><input class="field-input" id="no" inputmode="numeric" placeholder="0412"></span><p class="t-small">أسفل رمز المربّع في أعلى الورقة. من الهاتف: امسح الرمز.</p></div>'
               + '<p class="pe-or">أو ورقة بلا رقم</p>' + select("المعلّم", S.SAID, S.RACHID) + '<ul class="pe-kinds">'
               + "".join(f'<li><a href="#">{I(i)}<span>{t}</span>{I("chevron-left", "icon icon-sm")}</a></li>' for i, t in (
                   ("thumbs-up", "ملاحظة سلوك"), ("user", "غياب المعلّم"), ("calendar", "حصة إضافية"), ("circle-x", "إلغاء حصة"), ("inbox", "رسالة إلى أولياء القسم"))) + "</ul>",
               btn("إغلاق") + btn("فتح الورقة", "primary"), True)

IN = [("الحضور · حلقة القرآن", S.RACHID, 0), ("البداية · حلقة القرآن", S.RACHID, 1), ("الحفظ · حلقة القرآن", S.RACHID, 1), ("الحضور · الثالثة أ", S.SAID, 1)]
BACK = lambda ok: chip("present", "check", "عادت") if ok else chip("absent", "triangle-alert", "لم تعد")
CHECKIN = dialog("استلام الأوراق", '<div class="field"><label class="field-label" for="no">رقم الورقة أو رمزها</label><span class="field-wrap"><input class="field-input" id="no" placeholder="0414"></span></div>'
                 + '<ul class="pe-rev">' + "".join(f'<li><span>{t}<small class="t-small" style="display:block;font-weight:400">{w}</small></span>{BACK(ok)}</li>' for t, w, ok in IN) + "</ul>",
                 '<span class="t-small" style="margin-inline-end:auto">عادت 3 من 4</span>' + btn("تمّ", "primary"))

# ---- 2. attendance ---------------------------------------------------------------------------------------
KEY = {"غ": ("absent", "x", "غائب"), "ت": ("late", "clock", "متأخر"), "ع": ("excused", "circle-minus", "بعذر"), "": ("present", "check", "حاضر")}


def att_entry():
    head = "".join(f'<th scope="col"{" class=now" if d == 2 else ""}><b>{a}</b><small>{b}</small></th>' for d, (a, b) in enumerate(S.DAYS))
    rows = ""
    for i, n in enumerate(S.G3):
        tds = ""
        for d in range(5):
            m = S.MARKS.get(d, {}).get(i, "")
            if d < 2:
                tds += f'<td class="old">{chip(*KEY[m]) if m else "<span class=pe-p>" + I("check", "icon icon-sm") + "حاضر</span>"}</td>'
            elif d == 2:
                tds += f'<td class="now"><button type="button" class="pe-cell" data-m="{m}" aria-label="{n}"></button></td>'
            else:
                tds += '<td class="off"></td>'
        rows += f'<tr><td class="n">{i + 1}</td><th scope="row">{n}</th>{tds}</tr>'
    sign = ('<tr class="sig"><td class="n"></td><th scope="row">هل وضع علامة «تمّ»؟</th>' + f'<td class="old">{chip("present", "check", "أُرسل")}</td>' * 2
            + f'<td class="now">{check("تمّ")}</td><td class="off">لم تحن</td><td class="off">لم تحن</td></tr>')
    return (band("إدخال الحضور · الثالثة أ", f"{S.SAID} · ورقة 0412 · الأسبوع من 27 إلى 31 ديسمبر")
            + '<div class="pe-keys"><span><kbd>غ</kbd> غائب</span><span><kbd>ت</kbd> متأخر</span><span><kbd>ع</kbd> بعذر</span><span><kbd>مسافة</kbd> حاضر</span><span><kbd>↓</kbd> التلميذ التالي</span><a class="link" href="#">فتح الورقة المطبوعة</a></div>'
            + f'<section class="of-panel pe-wrap"><table class="pe" id="att"><thead><tr><th class="n">#</th><th scope="col">التلميذ</th>{head}</tr></thead><tbody>{rows}{sign}</tbody></table></section>'
            + f'<div class="task-foot pe-foot"><span class="reg-foot-info"><b>الثلاثاء 29 ديسمبر</b><small id="sum"></small></span>{btn("مراجعة وإرسال", "primary", "clipboard-check")}</div>')


REVIEW = dialog("إرسال حضور الثلاثاء؟",
                '<ul class="pe-rev">' + "".join(f"<li><bdi>{S.G3[i]}</bdi>{chip(*KEY[m])}</li>" for i, m in S.MARKS[2].items()) + "</ul>"
                + '<p>11 تلميذًا آخر: <b>حاضر</b>.</p><p class="t-small">يصل إشعار الغياب إلى أولياء التلميذين الغائبين. يُحفظ السجل باسم سعيد قدّور، أدخلته نبيلة حداد.</p>',
                btn("رجوع") + btn("إرسال", "primary", "send"))

# ---- 3. recitation ---------------------------------------------------------------------------------------


def rec_entry():
    pick = lambda n, v: (f'<td><select class="pe-in k" aria-label="{n}">' + "".join(f"<option{' selected' if x == v else ''}>{x}</option>" for x in ("",) + S.LEVELS + ("علامة من 20…",)) + "</select></td>")
    word = lambda xs, k: "" if k is None else xs[k]
    rows = ""
    for i, n in enumerate(S.GQ):
        if i == 6:
            rows += f'<tr class="gone"><td class="n">{i + 1}</td><th scope="row">{n}</th><td colspan="7">{chip("absent", "x", "غائب")} <span class="t-small">في سجل يوم الاثنين، فلا تسميع في هذا اليوم</span></td></tr>'
            continue
        if i in S.UNSET:
            rows += f'<tr class="gone"><td class="n">{i + 1}</td><th scope="row">{n}</th><td colspan="7">{chip("late", "triangle-alert", "بلا وحدة تعلّم")} <a class="link" href="#">تحديد البداية</a></td></tr>'
            continue
        w = S.WROTE.get(i, (None, None, None, None, ""))
        f = lambda v, bad=False: f'<input class="pe-in" value="{v}" inputmode="numeric" aria-label="{n}"{" aria-invalid=true" if bad else ""}>'
        done = 14 if i == 4 else "" if w[0] is None else S.REP[i] // (w[0] + 1)
        done = f'<td><span class="pe-of">{f(done, i == 4)}<small>من {S.REP[i]}</small></span></td>' if S.REP[i] else '<td class="off">–</td>'
        other = f'<a class="link" href="#">{w[4]}</a>' if w[4] else f'<button type="button" class="pe-add" aria-label="مقطع آخر">{I("plus", "icon icon-sm")}</button>'
        rows += (f'<tr><td class="n">{i + 1}</td><th scope="row">{n}</th>{done}<td class="ps">{S.NEW[i]}</td>{pick(n, word(S.LEVELS, w[1]))}<td class="ps">{S.REV[i]}</td>{pick(n, word(S.LEVELS, w[2]))}<td>{f(word(S.NEXT, w[3]))}</td><td>{other}</td></tr>')
    head = "".join(f'<th scope="col">{h}</th>' for h in ("كم كرّر", "الجديد", "التقدير", "المراجعة", "التقدير", "يكرّر للمرة القادمة", "مقطع آخر"))
    return (band("إدخال الحفظ والتكرار · حلقة القرآن", f"{S.RACHID} · ورقة 0415 · الاثنين 28 ديسمبر")
            + '<div class="pe-keys"><span><kbd>Tab</kbd> الخانة التالية</span><span><kbd>1</kbd> متقن</span><span><kbd>2</kbd> محفوظ</span><span><kbd>3</kbd> يحتاج مراجعة</span><span>السطر الفارغ لا يُحفظ</span><a class="link" href="#">فتح الورقة المطبوعة</a></div>'
            + f'<p class="banner" data-kind="error" role="alert">{I("circle-alert", "icon icon-md banner-icon")}<span class="banner-text">سارة فاسي: التكرار أكثر من المطلوب (10).</span></p>'
            + f'<section class="of-panel pe-wrap"><table class="pe rec"><thead><tr><th class="n">#</th><th scope="col">التلميذ</th>{head}</tr></thead><tbody>{rows}</tbody></table></section>'
            + f'<div class="task-foot pe-foot"><span class="reg-foot-info"><b>7 تلاميذ سمّعوا</b><small>3 أسطر فارغة · غائبة واحدة · واحدة بلا وحدة تعلّم</small></span>{btn("حفظ", "primary", "check")}</div>')


def start_entry():
    rows = ""
    for i, n in enumerate(S.GQ):
        k, count, surah, verse = S.START.get(i, (None, "", "", ""))
        opts = "".join(f"<option{' selected' if k == j else ''}>{u}</option>" for j, u in enumerate(S.UNITS))
        rows += (f'<tr{" class=miss" if k is None else ""}><td class="n">{i + 1}</td><th scope="row">{n}</th><td><select class="pe-in k" aria-label="{n}">{"<option selected>لم تُحدَّد</option>" if k is None else ""}{opts}</select></td>'
                 + (f'<td><input class="pe-in" value="{count}" aria-label="{n}"></td>' if k == 1 else '<td class="off">–</td>') + f'<td><input class="pe-in s" value="{surah}" aria-label="{n}"></td><td><input class="pe-in" value="{verse}" aria-label="{n}"></td></tr>')
    return (band("إدخال ورقة البداية · حلقة القرآن", f"{S.RACHID} · ورقة 0411")
            + '<section class="of-panel"><div class="of-pad pe-all"><b>للمجموعة كلها</b>' + select("وحدة التعلّم", "عدد من الآيات", *S.UNITS) + '<div class="field"><label class="field-label">كم آية؟</label><span class="field-wrap"><input class="field-input" value="10"></span></div>'
            + btn("تطبيق على من لم تُحدَّد وحدته") + '</div></section>'
            + '<section class="of-panel pe-wrap"><table class="pe start"><thead><tr><th class="n">#</th><th scope="col">التلميذ</th><th scope="col">وحدة التعلّم</th><th scope="col">كم آية؟</th><th scope="col">يبدأ من سورة</th><th scope="col">الآية</th></tr></thead>' + f"<tbody>{rows}</tbody></table></section>"
            + f'<div class="task-foot pe-foot"><span class="reg-foot-info"><b>11 من 12</b><small>نادية بوعلام: لن يُقترح لها مقطع حتى تُحدَّد</small></span>{btn("حفظ", "primary", "check")}</div>')


# ---- 4. exercises and end of term ------------------------------------------------------------------------


def ex_entry():
    rows = "".join(f'<tr><td class="n">{i + 1}</td><th scope="row">{n}</th>' + "".join(
        f'<td class="old"><span class="pe-p">{I("check", "icon icon-sm")}سُلِّم</span></td>' if k == 0 and i in S.HANDED[0] else f"<td>{check('سُلِّم', i in S.HANDED[k])}</td>" for k in range(3)) + "</tr>" for i, n in enumerate(S.G3))
    head = "".join(f'<th scope="col"><b>{t}</b><small>موعده {d}</small></th>' for t, d in S.EX)
    f = lambda l, v="", w="": f'<div class="field"{w}><label class="field-label">{l}</label><span class="field-wrap"><input class="field-input" value="{v}"></span></div>'
    return (band("إدخال التمارين · الثالثة أ", f"{S.SAID} · ورقة 0418 · الأسبوع من 27 إلى 31 ديسمبر")
            + f'<section class="of-panel pe-wrap"><table class="pe ex"><thead><tr><th class="n">#</th><th scope="col">التلميذ</th>{head}</tr></thead><tbody>{rows}</tbody></table></section>'
            + '<section class="of-panel"><div class="of-panel-head"><h2 class="of-title">تمارين جديدة</h2>' + btn("إضافة سطر", "secondary", "plus") + '</div><div class="of-pad pe-3">' + f("التمرين", "تجربة إنبات العدس") + f("المادة", "العلوم") + f("موعد التسليم", "5 جانفي 2027") + "</div></section>"
            + f'<div class="task-foot pe-foot"><span class="reg-foot-info"><b>تمرين جديد واحد</b><small>18 تسليمًا جديدًا</small></span>{btn("حفظ", "primary", "check")}</div>')


def term_entry():
    cols = S.GOOD + S.BETTER + S.HOME
    rows = ""
    for i, n in enumerate(S.G3):
        g, bt, h, a, r = S.TERM.get(i, (set(), set(), set(), "", ""))
        on = [k in g for k in range(3)] + [k in bt for k in range(3)] + [k in h for k in range(3)]
        rows += (f'<tr><td class="n">{i + 1}</td><th scope="row">{n}</th>' + "".join(f'<td class="{"edge" if k % 3 == 0 else ""}"><label class="pe-tick"><input type="checkbox" aria-label="{n}: {cols[k]}"{" checked" if v else ""}>{I("check", "icon icon-sm")}</label></td>' for k, v in enumerate(on))
                 + f'<td class="edge"><input class="pe-in" value="{a}" aria-label="{n}"></td><td><input class="pe-in" value="{r}" aria-label="{n}"></td><td><button type="button" class="pe-add" aria-label="كتابة ملاحظة {n}">{I("pencil", "icon icon-sm")}</button></td></tr>')
    top = "".join(f'<th scope="colgroup" colspan="{k}" class="edge">{t}</th>' for k, t in ((3, "أحسن في"), (3, "يحتاج إلى تحسين"), (3, "في البيت"), (2, "الهدف: مقاطع")))
    head = "".join(f'<th scope="col" class="{"edge" if k % 3 == 0 else ""}">{h}</th>' for k, h in enumerate(cols + ("جديدة", "مراجعة")))
    return (band("إدخال ورقة آخر الفصل · الثالثة أ", f"{S.SAID} · ورقة 0421 · الفصل الأول")
            + f'<section class="of-panel pe-wrap"><table class="pe term"><thead><tr class="top"><th class="n"></th><th></th>{top}<th></th></tr><tr><th class="n">#</th><th scope="col">التلميذ</th>{head}<th scope="col">نص</th></tr></thead><tbody>{rows}</tbody></table></section>'
            + '<p class="pe-prev"><b>ما يقرؤه وليّ آدم بلقاسم:</b> أحسن في: الاجتهاد، المشاركة. يحتاج إلى تحسين: ترتيب الكراس. في البيت: مراجعة يومية.</p>'
            + f'<div class="task-foot pe-foot"><span class="reg-foot-info"><b>3 من 14</b><small>الباقي فارغ ولا يُحفظ</small></span>{btn("حفظ", "primary", "check")}</div>')


# ---- 5. what changes on shipped pages --------------------------------------------------------------------
register = main_of(load("regg3"))
for a, c in (("حاضر <bdi>13", "حاضر <bdi>11"), ("غائب <bdi>1<", "غائب <bdi>2<"), ("متأخر <bdi>0", "متأخر <bdi>1"), ("الغائبون <bdi>1", "الغائبون <bdi>2"), ("المتأخرون <bdi>0", "المتأخرون <bdi>1")):
    assert a in register, a
    register = register.replace(a, c, 1)


def told(m):
    """The captured rows, with the marks of the story."""
    row, name = m[0], re.search(r'class="dv-id"[^>]*>([^<]+)', m[0])
    if not name or name[1].strip() not in S.G3:
        return row
    return re.sub(r'<span class="chip" data-kind="(?:present|absent|late|excused)">.*?</span>\s*</span>', chip(*KEY[S.MARKS[2].get(S.G3.index(name[1].strip()), "")]), row, count=1, flags=re.S)


register = re.sub(r'<tr role="row"[^>]*class="dv-r.*?</tr>', told, register, flags=re.S)
register = re.sub(r"<div data-testid=\"register-submitter\">.*?</div>",
                  '<div class="pe-src"><dt>المصدر</dt><dd>ورقة 0412 · أدخلتها نبيلة حداد · <bdi>29 ديسمبر 2026 15:10</bdi></dd></div>', register, flags=re.S)
staff = main_of(load("said"))
staff = staff.replace("</dl>", '<div class="pe-src"><dt class="t-small">طريقة العمل</dt><dd>المتابعة الورقية</dd></div></dl>', 1)
staff = staff.replace('<div class="page-actions band-actions">', f'<div class="page-actions band-actions"><a class="hdr-btn" href="#" aria-label="طباعة أوراقه" title="طباعة أوراقه">{I("printer", "icon icon-lg")}</a>', 1)
seg = ('<fieldset class="pe-way"><legend class="field-label">طريقة العمل</legend>'
       f'<label><input type="radio" name="way">{I("layout-grid")}<span><b>التطبيق</b><small>يسجّل بنفسه وتصله التنبيهات</small></span></label>'
       f'<label><input type="radio" name="way" checked>{I("printer")}<span><b>المتابعة الورقية</b><small>تطبع الإدارة أوراقه وتُدخل ما كتبه</small></span></label></fieldset>')
staff = staff.replace('<button class="btn" type="submit" data-variant="primary" data-size="default"><span class="btn-label">حفظ</span></button>', seg + '<button class="btn" type="submit" data-variant="primary"><span class="btn-label">حفظ</span></button>', 1)
note = main_of(load("note")).replace('<p class="bn-meta">عن: إبراهيم بلقاسم</p>', '<p class="bn-meta">عن: إبراهيم بلقاسم</p><div class="pe-new">' + select("كتبها", S.SAID, "أنا (نبيلة حداد)", "خالد بن صالح") + "</div>", 1)
home = main_of(load("director")).replace('id="home-attention-list">', 'id="home-attention-list"><li class="attn-card"><div class="attn-text"><p class="attn-kind">' + I("printer", "icon icon-sm")
                                         + '<span>المتابعة الورقية</span></p><h3 class="attn-title">4 أوراق بانتظار الإدخال</h3><p class="attn-status">منها حضور الثالثة أ اليوم</p></div><a class="btn" data-variant="primary" data-size="small" href="#"><span class="btn-label">إدخال</span></a></li>', 1)

# ---- 6. phones -------------------------------------------------------------------------------------------
BAR = [("house", "الرئيسية"), ("sun", "اليوم"), ("camera", "المسح"), ("message-circle", "الرسائل"), ("layout-grid", "المدرسة")]


def phone(ios, title, body, cur, foot="", act="", dark=False):
    bar = "".join(f'<span{" aria-current=page" if t == cur else ""}>{I(i, "icon icon-lg")}{t}</span>' for i, t in BAR)
    return (f'<div class="ph{" ios" if ios else ""}{" dark" if dark else ""}"><div class="st"><span>9:41</span><span>▮▮▮</span></div><div class="tp"><i>{I("chevron-right" if ios else "arrow-right", "icon icon-lg")}</i><b>{title}</b>'
            f'{f"<i>{I(act, chr(105) + chr(99) + chr(111) + chr(110) + " icon-lg")}</i>" if act else "<i></i>" if ios else ""}</div><div class="sc">{body}</div>{foot}<div class="bb">{bar}</div></div>')


def p_list(ios):
    rows = "".join(f'<div class="p-row"><div><b>{k} · {g}</b><small>{t} · {p}</small></div>{c}</div>' for k, g, t, p, n, c, a in ROWS)
    views = '<div class="dv-views"><a class="dv-view" aria-current="page">لم تُدخل <bdi>6</bdi></a><a class="dv-view">لم تعد <bdi>1</bdi></a><a class="dv-view">لم تُطبع <bdi>3</bdi></a><a class="dv-view">أُدخلت <bdi>21</bdi></a></div>'
    return phone(ios, "المتابعة الورقية", f'<div class="card p0">{views}<div class="dv-bar"><div class="dv-search">{I("search")}<input type="search" placeholder="رقم الورقة أو المعلّم"></div></div>{rows}</div>', "اليوم", act="printer")


def p_scan(ios):
    return phone(ios, "مسح ورقة", '<div class="cam"><div class="cam-p"><div class="cam-l"></div><div class="cam-l s"></div><img src="' + S.qr("0412") + '" alt=""><u></u></div><p>وجّه الكاميرا إلى الرمز في أعلى الورقة</p></div>'
                 f'<div class="card found"><small>ورقة 0412</small><b>الحضور · الثالثة أ</b><span>{S.SAID} · بقي يوم الثلاثاء 29 ديسمبر</span>{btn("إدخال حضور الثلاثاء", "primary", "pencil", "data-size=wide")}</div>', "المسح", dark=True)


def p_in(ios):
    rows = "".join(f'<div class="p-row"><div><b>{t}</b><small>{w}</small></div>{BACK(ok)}</div>' for t, w, ok in IN)
    return phone(ios, "استلام الأوراق", '<div class="cam" style="block-size:250px"><div class="cam-p" style="transform:scale(.72) rotate(-3deg);margin:-34px 0"><div class="cam-l"></div><div class="cam-l s"></div><img src="' + S.qr("0411") + '" alt=""><u></u></div><p class="good">' + I("circle-check") + 'البداية · حلقة القرآن: عادت</p></div>'
                 f'<div class="card p0"><div class="p-in"><b>عادت 3 من 4</b><a class="link" href="#">تراجع عن الأخيرة</a></div>{rows}</div>', "المسح", f'<div class="p-foot">{btn("تمّ", "primary", "", "data-size=wide")}</div>')


def p_shot(ios, ok=True):
    """The camera on a whole sheet: the four corner marks must be in view before it reads."""
    corners = "".join(f'<b class="k{k}{" off" if not ok and k > 2 else ""}"></b>' for k in (1, 2, 3, 4))
    msg = "الزوايا الأربع ظاهرة، لا تتحرّك" if ok else "الزاويتان السفليتان لا تظهران: أبعد الهاتف"
    return phone(ios, "تصوير الورقة", f'<div class="cam tall"><div class="shot{"" if ok else " bad"}"><iframe class="mini{"" if ok else " low"}" data-sheet="attendance_filled" title="" tabindex="-1"></iframe>{corners}</div><p class="{"good" if ok else "warn"}">{I("circle-check" if ok else "triangle-alert")}{msg}</p></div>'
                 f'<p class="p-src">{I("lock", "icon icon-sm")}تُقرأ الصورة على هذا الهاتف ولا تُحفظ.</p>', "المسح", f'<div class="p-foot">{btn("إدخال يدوي", "secondary", "pencil", "data-size=wide")}</div>')


def crop(*crossed, faint=False):
    return f'<span class="crop{" faint" if faint else ""}">' + "".join(f'<span class="{"x" if k in crossed else ""}"><em>{t}</em></span>' for k, t in zip("غتع", S.STATES)) + "</span>"


def p_read(ios):
    ask = lambda n, c, why, pick: (f'<div class="ask"><div><b>{n}</b>{c}</div><small>{why}</small><div class="att-reg-controls">' + "".join(
        f'<label class="att-reg-radio" data-status="{k}"><input type="radio" name="{n}{ios}"{" checked" if k == pick else ""}>{I(ic, "icon icon-sm")}<span>{t}</span></label>' for k, ic, t in (KEY[""], KEY["غ"], KEY["ت"], KEY["ع"])) + "</div></div>")
    return phone(ios, "الحضور · الثالثة أ", f'<p class="p-src">{I("file-text", "icon icon-sm")}ورقة 0412 · الثلاثاء 29 ديسمبر</p>'
                 f'<div class="card p-ask"><h4>{I("circle-help")}خانتان تحتاجان إلى تأكيدك</h4>' + ask("زكرياء مداني", crop("غ", "ت"), "علامتان لليوم نفسه", "late") + ask("محمد العربي", crop("غ", faint=True), "علامة خفيفة", "")
                 + f'</div><div class="card p-ask"><h4>{I("circle-check")}قُرئت بوضوح: 12</h4><div class="was"><b>أنس رحماني</b>{crop("غ")}{chip(*KEY["غ"])}</div><div class="was"><span>11 تلميذًا آخر</span>{chip(*KEY[""])}</div></div>', "اليوم",
                 f'<div class="p-foot">{btn("بقيت خانة واحدة", "primary", "", "data-size=wide disabled aria-disabled=true")}</div>')


def p_read_rec(ios):
    r = lambda n, new, rev, x="": f'<div class="rr"><b>{n}</b><span>{new}</span><span>{rev}</span>{x}</div>'
    other = f'<div class="hand"><small>مقطع آخر بخط اليد</small><i class="handw">الطارق 1–17</i>{btn("كتابته", "secondary", "pencil", "data-size=small")}</div>'
    return phone(ios, "الحفظ والتكرار", f'<p class="p-src">{I("file-text", "icon icon-sm")}ورقة 0415 · {S.RACHID} · الاثنين 28</p>'
                 f'<div class="card p-ask"><h4>{I("pencil")}كتابة بخط اليد: 1</h4>{r("سليم العربي", "مراجعة: الأعلى 1–19 · متقن", "", other)}</div>'
                 f'<div class="card p-ask"><h4>{I("circle-check")}قُرئ بوضوح: 6 تلاميذ</h4>'
                 + r("أسماء بوزيد", "جديد: النبأ 21–30 · محفوظ", "كرّر 10 · يكرّر 10") + r("إكرام راشدي", "مراجعة: عبس 1–16 · محفوظ", "كرّر 5 · يكرّر 5") + r("زكرياء قادري", "جديد: البقرة 6–16 · متقن", "مراجعة: البقرة 1–5 · متقن") + "</div>",
                 "اليوم", f'<div class="p-foot">{btn("مراجعة وحفظ", "primary", "clipboard-check", "data-size=wide")}</div>')


def p_att(ios):
    def row(i, n):
        m = KEY[S.MARKS[2].get(i, "")][0]
        seg = "".join(f'<label class="att-reg-radio" data-status="{k}"><input type="radio" name="{i}{ios}"{" checked" if k == m else ""}>{I(ic, "icon icon-sm")}<span>{t}</span></label>' for k, ic, t in (KEY[""], KEY["غ"], KEY["ت"], KEY["ع"]))
        return f'<div class="att-reg-row"><span class="att-reg-name"><strong>{n}</strong></span><div class="att-reg-controls">{seg}</div></div>'
    days = '<div class="p-days">' + "".join(f'<span{" aria-current=true" if d == 2 else ""}{" class=off" if d > 2 else ""}>{a}{I("check", "icon icon-sm") if d < 2 else ""}</span>' for d, (a, _) in enumerate(S.DAYS)) + "</div>"
    return phone(ios, "الحضور · الثالثة أ", f'<p class="p-src">{I("file-text", "icon icon-sm")}ورقة 0412 · {S.SAID}</p>{days}<div class="card reg-list p-reg">' + "".join(row(i, n) for i, n in enumerate(S.G3) if i in (1, 2, 3, 7, 11)) + "</div>", "اليوم",
                 f'<div class="p-foot">{btn("مراجعة وإرسال", "primary", "clipboard-check", "data-size=wide")}</div>')


def p_rec(ios):
    seg = lambda xs, on: '<div class="p-seg even">' + "".join(f'<span{" aria-current=true" if x == on else ""}>{x}</span>' for x in xs) + "</div>"
    g = S.LEVELS
    body = (f'<p class="p-src">{I("file-text", "icon icon-sm")}ورقة 0415 · {S.RACHID} · الاثنين 28</p><div class="card stack p-form"><div class="p-who"><span>4 من 12</span><b>زكرياء قادري</b></div>'
            + '<div><b class="lb">كم كرّر</b>' + seg(("كلّه: 20", "نصفه: 10"), "نصفه: 10") + '</div><div><b class="lb">الجديد: البقرة 6–16</b>' + seg(g, "متقن") + '</div><div><b class="lb">المراجعة: البقرة 1–5</b>' + seg(g, "متقن")
            + '</div><div><b class="lb">يكرّر للمرة القادمة</b>' + seg(("5", "10", "20"), "20") + f'</div><a class="link" href="#">علامة أو مقطع آخر</a></div>')
    return phone(ios, "الحفظ والتكرار", body, "اليوم", f'<div class="p-foot two">{btn("لم يسمّع")}{btn("التلميذ التالي", "primary")}</div>')


def p_print(ios):
    r = lambda t, h, on=True: f'<div class="p-row">{check(t, on, h)}</div>'
    sheet = ('<div class="scrim"><div class="p-sheet"><h4>طباعة أوراق الأسبوع</h4>' + '<div class="p-2">' + select("الأسبوع", "3 إلى 7 جانفي") + select("المعلّمون", "الكل (2)") + "</div>"
             + r("برنامج الأسبوع والإعلانات", "يبقى عند المعلّم") + r("الحضور", "ورقة لكل مجموعة") + r("الحفظ والتكرار", "ورقة لكل حصة") + r("التمارين", "") + r("قسائم وطلب إلى الإدارة", "")
             + f'<div class="p-foot two">{btn("إلغاء")}{btn("طباعة 11 صفحة", "primary", "printer")}</div></div></div>')
    return p_list(ios).replace('<div class="bb">', sheet + '<div class="bb">', 1)


PHONES = {f"{n}{'_ios' if ios else ''}": f(ios) for n, f in (("p_list", p_list), ("p_scan", p_scan), ("p_in", p_in), ("p_att", p_att), ("p_rec", p_rec), ("p_print", p_print), ("p_shot", p_shot), ("p_bad", lambda i: p_shot(i, False)), ("p_read", p_read), ("p_readrec", p_read_rec)) for ios in (0, 1)}
WEB = {"list": LIST, "print": LIST + PRINT, "enter": LIST + ENTER, "checkin": LIST + CHECKIN, "att": att_entry(), "review": att_entry() + REVIEW, "rec": rec_entry(), "start": start_entry(), "ex": ex_entry(), "term": term_entry(),
       "register": register, "staff": staff, "note": note, "home": home}

data = json.dumps({"shell": SHELL, "web": WEB, "phones": PHONES, "sheets": S.SHEETS, "doc": S.document("@@")}, ensure_ascii=False).replace("</", "<\\/")
(here / "index.html").write_text((here / "page.html").read_text().replace("/*DATA*/", data))
(src / "sheets.html").write_text(S.document("".join(v for k, v in S.SHEETS.items() if "filled" not in k), f"file://{S.ROOT}/static/fonts/"))
print((here / "index.html").stat().st_size)
