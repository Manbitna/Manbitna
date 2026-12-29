#!/usr/bin/env python3
"""Builds index.html: the photo screens, on the phone frame and sheets of 059.

Usage: python3 build.py <the captures of 059's build.py>. Fictional demo data only.
"""
import json
import pathlib
import sys

here = pathlib.Path(__file__).parent
sys.path.insert(0, str(here.parent / "059-paper-teachers"))
import build as P  # noqa: E402  the pieces of 059, which reads the captures
from build import I, KEY, S, btn, chip, phone  # noqa: E402


def foot(*buttons):
    return f'<div class="p-foot{" two" if len(buttons) == 2 else ""}">{"".join(buttons)}</div>'


def wide(label, icon="", variant="primary"):
    return btn(label, variant, icon, "data-size=wide")


def src(text, icon="file-text"):
    return f'<p class="p-src">{I(icon, "icon icon-sm")}{text}</p>'


def card(icon, title, body, tone=""):
    return f'<div class="card p-ask {tone}"><h4>{I(icon)}{title}</h4>{body}</div>'


PRIVATE = src("تُقرأ الصورة على هذا الهاتف ولا تُحفظ.", "lock")


def camera(ios, message, good=True, off=(), look="", below="", end="", tall=True, tag="", over="", title="المسح"):
    """The one camera of «المسح». `tag` names what it has recognised, from the code. The paper lies as it lies: the green
    marks sit on its corners wherever they are, and are not a frame to aim at."""
    corners = "".join(f'<b class="k{k}"></b>' for k in (1, 2, 3, 4) if k not in off)
    cut = 3 in off
    return phone(ios, title, f'<div class="cam tall{"" if tall else " short"}">{f"<div class=tag>{I(chr(102) + "ile-text", "icon icon-sm")}{tag}</div>" if tag else ""}<div class="shot{" bad" if cut else ""} {look}"><iframe class="mini{" low" if cut else ""}" data-sheet="attendance_filled" title="" tabindex="-1"></iframe>{over}{corners}</div>'
                 f'<p class="{"good" if good else "warn"}">{I("circle-check" if good else "triangle-alert")}{message}</p></div>{below}', "المسح", end or foot(wide("إدخال يدوي", "pencil", "secondary")))


SHEET = "الحضور · الثالثة أ"


def p_idle(ios):
    return phone(ios, "المسح", '<div class="cam tall idle full"><p>وجّه الكاميرا إلى بطاقة طالب أو ورقة</p></div>', "المسح")


def p_card(ios):
    return phone(ios, "المسح", '<div class="cam tall idle"><div class="idc"><span>آ</span><div><b>آدم بلقاسم</b><small>الثالثة أ</small></div><img src="' + S.qr("0411") + '" alt=""></div></div>'
                 + f'<div class="card found"><small>بطاقة طالب</small><b>آدم بلقاسم</b><span>الثالثة أ · سُجّل وصوله 07:52</span></div>', "المسح")


def p_known(ios):
    return camera(ios, "أبعد الهاتف لتظهر الورقة كلها", False, (3, 4), tag=SHEET)


def p_live(ios):
    return camera(ios, "قُرئ 9 من 14، لا تتحرّك", tag=SHEET, look="t1", over='<i class="sweep"></i>', below=PRIVATE)


def p_done(ios):
    sheet = ('<div class="scrim clear"><div class="p-sheet"><h4>الحضور · الثالثة أ</h4><p class="p-src pad">سعيد قدّور · الثلاثاء 29 ديسمبر · ورقة 0412</p><div class="sum">'
             + chip("absent", "x", "غائب 1") + chip("present", "check", "حاضرون 11") + chip("late", "circle-help", "للتأكيد 2") + "</div>"
             + foot(btn("ورقة أخرى"), btn("مراجعة", "primary", "clipboard-check")) + "</div></div>")
    return camera(ios, "قُرئت الورقة كلها", tag=SHEET, look="t1", below=PRIVATE).replace('<div class="bb">', sheet + '<div class="bb">', 1)


def p_dark(ios):
    return camera(ios, "الإضاءة ضعيفة: اقترب من الضوء", False, look="dim t2", tag=SHEET)


def p_pages(ios):
    strip = ('<div class="pages"><div class="ok">' + I("circle-check") + '<b>الصفحة 1</b><small>التلاميذ 1 إلى 20</small></div><div class="next">' + I("camera") + "<b>الصفحة 2</b><small>التلاميذ 21 إلى 35</small></div></div>")
    return camera(ios, "هذه الصفحة 1 من جديد. أرِ الصفحة 2", False, tag="الحضور · الأولى ب", look="t2", below=strip, end=foot(wide("إدخال الصفحة 2 يدويًا", "pencil", "secondary")), tall=False)


def crop(*crossed, faint=False):
    return f'<span class="crop{" faint" if faint else ""}" title="كما في الورقة">' + "".join(f'<span class="{"x" if k in crossed else ""}"><em>{t}</em></span>' for k, t in zip("غتع", S.STATES)) + "</span>"


def pupil(ios, name, pick, crossed="", why="", faint=False, unread=False):
    """One pupil. Closed: the name and the answer. Open: four choices, each carrying its own circle as the paper shows it."""
    kind, icon, word = KEY[pick] if pick is not None else ("late", "circle-help", why)
    seg = ""
    for k in ("", "غ", "ت", "ع"):
        s, ic, t = KEY[k]
        mark = I("check", "icon icon-sm") if not k else I(ic, "icon icon-sm") if unread else f'<i class="mk{" x" if k in crossed else ""}{" faint" if faint else ""}"></i>'
        seg += f'<label class="att-reg-radio" data-status="{s}"><input type="radio" name="{name}{ios}{why}"{" checked" if k == pick else ""}>{mark}<span>{t}</span></label>'
    return (f'<details class="pu"{" open" if why else ""}><summary><b>{name}</b>{(f"<small>{why}</small>" if unread else f'<a class="why" href="#">{why}{I("image", "icon icon-sm")}</a>') if why else chip(kind, icon, word)}{I("chevron-down", "icon icon-sm")}</summary>'
            f'<div class="att-reg-controls">{seg}</div></details>')


def clear(ios, absent, present):
    return card("circle-check", f"قُرئ بوضوح: {len(absent) + len(present)}", "".join(pupil(ios, n, "غ", "غ") for n in absent) + "".join(pupil(ios, n, "") for n in present))


def p_read(ios):
    rest = [n for i, n in enumerate(S.G3) if i not in (2, 7, 11)]
    return phone(ios, SHEET, src("ورقة 0412 · الثلاثاء 29 ديسمبر") + card("circle-help", "للتأكيد: 2", pupil(ios, "زكرياء مداني", "ت", "غت", "علامتان") + pupil(ios, "محمد العربي", None, "غ", "علامة خفيفة", True))
                 + clear(ios, [S.G3[2]], rest), "اليوم", foot(btn("بقي تلميذ واحد", "primary", "", "data-size=wide disabled aria-disabled=true")))


def p_read_rec(ios):
    r = lambda n, new, rev, x="": f'<div class="rr"><b>{n}</b><span>{new}</span><span>{rev}</span>{x}</div>'
    other = f'<div class="hand"><small>مقطع آخر بخط اليد</small><i class="handw">الطارق 1–17</i>{btn("كتابته", "secondary", "pencil", "data-size=small")}</div>'
    return phone(ios, "الحفظ والتكرار", f'<p class="p-src">{I("file-text", "icon icon-sm")}ورقة 0415 · {S.RACHID} · الاثنين 28</p>'
                 f'<div class="card p-ask"><h4>{I("pencil")}كتابة بخط اليد: 1</h4>{r("سليم العربي", "مراجعة: الأعلى 1–19 · متقن", "", other)}</div>'
                 f'<div class="card p-ask"><h4>{I("circle-check")}قُرئ بوضوح: 6 تلاميذ</h4>'
                 + r("أسماء بوزيد", "جديد: النبأ 21–30 · محفوظ", "كرّر 10 · يكرّر 10") + r("إكرام راشدي", "مراجعة: عبس 1–16 · محفوظ", "كرّر 5 · يكرّر 5") + r("زكرياء قادري", "جديد: البقرة 6–16 · متقن", "مراجعة: البقرة 1–5 · متقن") + "</div>",
                 "اليوم", f'<div class="p-foot">{btn("مراجعة وحفظ", "primary", "clipboard-check", "data-size=wide")}</div>')


def choice(name, pick, ios):
    return '<div class="att-reg-controls">' + "".join(
        f'<label class="att-reg-radio" data-status="{k}"><input type="radio" name="{name}{ios}"{" checked" if k == pick else ""}>{I(ic, "icon icon-sm")}<span>{t}</span></label>' for k, ic, t in (KEY[""], KEY["غ"], KEY["ت"], KEY["ع"])) + "</div>"


def p_zoom(ios):
    strip = lambda n, c, on="": f'<div class="zrow {on}"><b>{n}</b>{c}</div>'
    sheet = ('<div class="scrim"><div class="p-sheet"><h4>زكرياء مداني · الثلاثاء 29</h4><div class="zoom">'
             + strip("زكرياء قادري", crop()) + strip("زكرياء مداني", crop("غ", "ت"), "on") + strip("عائشة مداني", crop()) + '</div><p class="p-src pad">إن وضع المعلّم خطًا تحت دائرة، فهي الصحيحة.</p>'
             + f'<div class="pad">{choice("z", "late", ios)}</div>' + foot(btn("إغلاق"), btn("تأكيد: متأخر", "primary", "check")) + "</div></div>")
    return p_read(ios).replace('<div class="bb">', sheet + '<div class="bb">', 1)


def p_fold(ios):
    return phone(ios, SHEET, src("ورقة 0412 · الثلاثاء 29 ديسمبر") + card("triangle-alert", "لم يُقرؤوا: 3", '<p class="p-note">الورقة مطويّة هنا. افتحها وأرِها للكاميرا، أو أجب بنفسك.</p>'
                 + "".join(pupil(ios, n, None, why="لم يُقرأ", unread=True) for n in S.G3[4:7]), "warnc") + clear(ios, [S.G3[11]], [n for i, n in enumerate(S.G3) if i not in (4, 5, 6, 11)]), "اليوم",
                 foot(btn("قراءة جديدة"), btn("بقي 3 تلاميذ", "primary", "", "disabled aria-disabled=true")))


def stop(ios, title, icon, head, text, *buttons, cur="المسح", extra=""):
    """One message, one way on: what the phone cannot read."""
    return phone(ios, title, f'<div class="card stop">{I(icon, "icon")}<h4>{head}</h4><p>{text}</p>{extra}</div>', cur, foot(*buttons))


def p_doubt(ios):
    bar = '<div class="meter"><i style="inline-size:36%"></i></div><small>5 أجوبة واضحة من 14</small>'
    return stop(ios, "الحضور · الثالثة أ", "circle-help", "أكثر العلامات غير واضحة", "قد يكون القلم خفيفًا أو الورقة بعيدة. صورة أقرب تكفي غالبًا، والإدخال من الورقة أسرع من تأكيد كل خانة.",
                btn("إدخال يدوي"), btn("قراءة جديدة", "primary", "camera"), extra=bar)


def p_replaced(ios):
    return stop(ios, "ورقة 0409", "refresh-cw", "حلّت محلّها ورقة أخرى", "طُبعت الورقة 0412 بدلًا منها يوم 27 ديسمبر، بعد انضمام تلميذ. لم يُقرأ شيء من هذه الورقة.",
                btn("إغلاق"), btn("فتح الورقة 0412", "primary"))


def p_layout(ios):
    return stop(ios, "ورقة 0412", "download", "هذه الورقة أحدث من التطبيق", "تغيّر شكل الأوراق منذ آخر تحديث لهذا الهاتف. حدّث التطبيق لقراءة صورتها. الإدخال اليدوي يعمل الآن.",
                btn("تحديث التطبيق"), btn("إدخال يدوي", "primary", "pencil"))


def p_slip(ios):
    return stop(ios, "ملاحظة سلوك", "pencil", "هذه القسيمة تُكتب ولا تُقرأ", f"كتبها {S.SAID} بخط اليد. افتح نموذجها وأدخل ما فيها؛ المعلّم محدّد مسبقًا.", btn("إغلاق"), btn("فتح النموذج", "primary", "pencil"))


def p_nocam(ios):
    where = "الإعدادات، ثم منبتنا، ثم الكاميرا" if ios else "الإعدادات، ثم التطبيقات، ثم منبتنا، ثم الأذونات"
    return stop(ios, "المسح", "camera", "الكاميرا غير مسموح بها", f"اسمح بها من {where}. دونها، سجّل الوصول من «الحصص» وأدخل الأوراق من «المتابعة الورقية».", btn("المتابعة الورقية"), btn("فتح الإعدادات", "primary", "settings"))


def hand(text):
    return f'<i class="handw">{text}</i>'


def field(label, value=""):
    return f'<div class="field"><label class="field-label">{label}</label><span class="field-wrap"><input class="field-input" value="{value}"></span></div>'


def p_read_start(ios):
    body = (src(f"ورقة 0411 · {S.RACHID}") + '<div class="card stack p-form"><div class="p-who"><span>4 من 12</span><b>زكرياء قادري</b></div>'
            + f'<div class="was"><span>كم يحفظ في كل مرة؟</span>{chip("present", "check", "صفحة")}</div>'
            + f'<div><b class="lb">من أين يبدأ؟ بخط اليد</b>{hand("البقرة · 6")}</div><div class="p-21">{field("السورة", "البقرة")}{field("الآية", "6")}</div><a class="link" href="#">تغيير وحدة التعلّم</a></div>'
            + src("قُرئت وحدات 11 تلميذًا. تكتب أنت السورة والآية.", "circle-check"))
    return phone(ios, "ورقة البداية", body, "اليوم", foot(btn("السابق"), btn("التلميذ التالي", "primary")))


def p_read_ex(ios):
    yes = '<div class="p-seg even"><span aria-current="true">سُلِّم</span><span>لم يُسلَّم</span></div>'
    count = lambda t, n: f'<div class="was"><b>{t}</b><span class="n">{n}</span></div>'
    return phone(ios, "التمارين · الثالثة أ", src(f"ورقة 0418 · {S.SAID}")
                 + card("circle-help", "خانة تحتاج إلى تأكيدك", f'<div class="ask"><div><b>ملاك بوراس · أجزاء النبتة</b><span class="crop one"><span class="x half"></span></span></div><small>علامة غير مكتملة</small>{yes}</div>')
                 + card("pencil", "تمرين جديد بخط اليد", f'{hand("تجربة إنبات العدس · العلوم · 5 جانفي")}<div class="gap">{field("التمرين", "تجربة إنبات العدس")}</div><div class="p-21">{field("المادة", "العلوم")}{field("التسليم", "5 جانفي")}</div>')
                 + card("circle-check", "قُرئت بوضوح", count("دورة الماء", "11 من 14") + count("أجزاء النبتة", "6 من 13")), "اليوم", foot(wide("مراجعة وحفظ", "clipboard-check")))


def p_read_term(ios):
    r = lambda n, t: f'<div class="rr"><b>{n}</b><span>{t}</span></div>'
    goal = '<div class="p-seg even"><span>5</span><span aria-current="true">10</span><span>15</span></div>'
    return phone(ios, "آخر الفصل · الثالثة أ", src(f"ورقة 0421 · {S.SAID}")
                 + card("circle-help", "جواب يحتاج إلى تأكيدك", f'<div class="ask"><div><b>آدم بلقاسم · مقاطع جديدة</b><span class="crop nums"><span class="x"><em>5</em></span><span class="x"><em>10</em></span><span><em>15</em></span></span></div><small>علامتان، والثانية تحتها خط</small>{goal}</div>')
                 + card("circle-check", "ما ستقرؤه الأسر: 14", r("آدم بلقاسم", "أحسن في: الاجتهاد، المشاركة. يحتاج إلى تحسين: ترتيب الكراس.") + r("إكرام مرزوقي", "أحسن في: المشاركة، التحسّن. في البيت: قراءة.") + r("أنس رحماني", "يحتاج إلى تحسين: المراجعة. في البيت: مراجعة يومية."))
                 + '<a class="link pad" href="#">كتب المعلّم شيئًا خلف الورقة؟ أضفه</a>', "اليوم", foot(wide("مراجعة وحفظ", "clipboard-check")))


def p_read_av(ios):
    free = {(h, d) for d in range(5) for h in range(0, 4)} | {(h, d) for d in (0, 2) for h in (5, 6, 7)}
    head = "<tr><th></th>" + "".join(f"<th>{x}</th>" for x in ("أحد", "إثن", "ثلا", "أرب", "خمي", "جمع", "سبت")) + "</tr>"
    rows = "".join(f'<tr><th><bdi dir="ltr">{8 + h:02d}</bdi></th>' + "".join(f'<td class="{"q" if (h, d) == (5, 1) else "f" if (h, d) in free else ""}">{I("circle-help", "icon icon-sm") if (h, d) == (5, 1) else I("check", "icon icon-sm") if (h, d) in free else ""}</td>' for d in range(7)) + "</tr>" for h in range(10))
    return phone(ios, "أوقات التفرّغ", src(f"ورقة 0423 · {S.SAID}") + card("circle-help", "ساعة تحتاج إلى تأكيدك", '<div class="ask"><div><b>الاثنين 13:00</b><span class="crop one faint"><span class="x"></span></span></div><small>علامة خفيفة</small><div class="p-seg even"><span>متفرّغ</span><span>غير متفرّغ</span></div></div>')
                 + f'<div class="card p0"><table class="av">{head}{rows}</table></div>', "اليوم", foot(btn("بقيت ساعة واحدة", "primary", "", "data-size=wide disabled aria-disabled=true")))


PILE = [("الحضور · حلقة القرآن", S.RACHID, "off"), ("الحضور · الثالثة أ", S.SAID, "ask"), ("الحفظ · حلقة القرآن", S.RACHID, "hand"), ("التمارين · الثالثة أ", S.SAID, "ready")]
STATE = {"off": ("absent", "triangle-alert", "لم تعد"), "ask": ("late", "circle-help", "خانتان للتأكيد"), "hand": ("late", "pencil", "كتابة واحدة"), "ready": ("present", "check", "جاهزة")}


def pile_rows(items):
    return "".join(f'<div class="p-row"><div><b>{t}</b><small>{w}</small></div>{chip(*STATE[k])}</div>' for t, w, k in items)


def p_pile(ios):
    below = f'<div class="card p0"><div class="p-in"><b>عادت 3 من 4</b><a class="link" href="#">تراجع عن الأخيرة</a></div>{pile_rows(PILE[:2])}</div>'
    return camera(ios, "قُرئت. ضع الورقة التالية", tag="التمارين · الثالثة أ", title="استلام الأوراق", look="t1", below=below, end=foot(btn("إنهاء"), btn("تأكيد 3 أوراق", "primary", "clipboard-check")), tall=False)


def p_queue(ios):
    return phone(ios, "تأكيد الأوراق", '<div class="card p0">' + pile_rows(PILE[1:]) + "</div>" + src("لا يُحفظ شيء قبل تأكيدك. إن أغلقت التطبيق، تُصوَّر الأوراق من جديد.", "info"), "اليوم", foot(wide("بدء التأكيد")))


def p_sent(ios):
    return phone(ios, "حضور الثالثة أ", '<p class="banner" data-kind="success" role="status">' + I("circle-check", "icon icon-md banner-icon") + '<span class="banner-text">أُرسل حضور الثلاثاء. وصل الإشعار إلى أولياء تلميذين.</span></p>'
                 + '<div class="card p0"><dl class="facts"><div><dt>المعلّم</dt><dd>سعيد قدّور</dd></div><div><dt>المصدر</dt><dd>ورقة 0412</dd></div><div><dt>أدخلته</dt><dd>نبيلة حداد</dd></div><div><dt>الطريقة</dt><dd>قراءة صورة، ثم تأكيد</dd></div></dl></div>'
                 + f'<div class="card p0"><div class="p-in"><b>التالية</b></div>{pile_rows(PILE[2:3])}</div>', "اليوم", foot(btn("إنهاء"), btn("الورقة التالية", "primary")))


SCREENS = (p_idle, p_card, p_known, p_live, p_done, p_dark, p_pages, p_read, p_zoom, p_fold, p_read_rec, p_read_start, p_read_ex, p_read_term, p_read_av, p_doubt, p_replaced, p_layout, p_slip, p_nocam, p_pile, p_queue, p_sent)
PHONES = {f"{f.__name__}{'_ios' if ios else ''}": f(ios) for f in SCREENS for ios in (0, 1)}
register = P.WEB["register"]
assert "أدخلتها نبيلة حداد" in register
register = register.replace("أدخلتها نبيلة حداد", "قُرئت من صورة وأكّدتها نبيلة حداد", 1)
shell = P.SHELL[0].replace("</style></head>", (here / "photo.css").read_text() + "</style></head>")
data = json.dumps({"shell": shell, "foot": P.SHELL[1], "web": {"register": register}, "phones": PHONES, "sheets": {"attendance_filled": S.SHEETS["attendance_filled"]}, "doc": S.document("@@")}, ensure_ascii=False).replace("</", "<\\/")
(here / "index.html").write_text((here / "page.html").read_text().replace("/*DATA*/", data))
print((here / "index.html").stat().st_size)
