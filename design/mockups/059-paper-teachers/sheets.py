"""The printable sheets of 059, in the shipped document style (templates/print). Fictional data only."""
import base64
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[3]
DOC = (ROOT / "crates/app/templates/print/doc.css").read_text()
G3 = ["آدم بلقاسم", "إكرام مرزوقي", "أنس رحماني", "إيمان عباس", "ريم بوزيد", "زكرياء بن سالم", "زكرياء قادري",
      "زكرياء مداني", "عائشة مداني", "عائشة مناصرية", "ليلى بوزيد", "محمد العربي", "ملاك بوراس", "نور بلعيد"]
GQ = ["أسماء بوزيد", "إكرام راشدي", "أيمن مناصرية", "زكرياء قادري", "سارة فاسي", "سليم العربي", "عائشة مناصرية",
      "فاطمة خليفي", "مراد مناصرية", "مريم حداد", "نادية بوعلام", "نبيل رحماني"]
DAYS = [("الأحد", "27 ديسمبر"), ("الاثنين", "28 ديسمبر"), ("الثلاثاء", "29 ديسمبر"), ("الأربعاء", "30 ديسمبر"), ("الخميس", "31 ديسمبر")]
# what the teacher wrote: day index -> pupil index -> letter
MARKS = {0: {4: "غ"}, 1: {4: "ع", 11: "ت"}, 2: {2: "غ", 7: "ت", 11: "غ"}}
SAID, RACHID = "سعيد قدّور", "رشيد زيتوني"

CSS = """
body{font-size:12pt;background:#fff}
.pg{width:210mm;height:297mm;padding:11mm 13mm 10mm;position:relative;overflow:hidden;break-after:page;display:flex;flex-direction:column}
.pg.land{width:297mm;height:210mm;padding:9mm 12mm 8mm;page:land}
@page{size:A4;margin:0}@page land{size:A4 landscape;margin:0}
.head{padding-bottom:3mm}.head .mark{width:13mm;height:13mm}
.head .meta{display:flex;align-items:center;gap:3mm;text-align:end;font-size:9.5pt;line-height:1.4}.head .meta b{display:block;font-size:14pt;color:#1d1b17}
.head .meta img{width:22mm;height:22mm;margin:-2mm 0}.slip .head .meta img{width:20mm;height:20mm}
.title{margin:3.5mm 0 2.5mm;gap:1mm 2.5mm}.title h1{font-size:19pt;line-height:1.35}.chip{font-size:10.5pt;color:#1d1b17}
.how{border:.35mm solid var(--main);border-radius:2.5mm;padding:1.8mm 4mm;margin-bottom:3mm;font-size:11.5pt;line-height:1.65}
.how b.k{display:inline-block;min-width:8mm;text-align:center;border:.35mm solid #1d1b17;border-radius:1mm;font-size:12pt;line-height:1.45;margin-inline:0 1mm}
.g{border:.4mm solid #6e6556}.g th,.g td{border:.25mm solid #a59b88;text-align:center;padding:.6mm 1.2mm}
.g th{color:#1d1b17;font-size:10.5pt;line-height:1.35;background:#f5f1e8}.g th small{display:block;font:400 9pt 'IBM Plex Sans Arabic';color:#575044}
.g th+th{min-width:0}.g td{font-size:12pt;height:10mm}.g .nm{text-align:start;font-weight:600;white-space:nowrap;padding-inline:2.5mm}.g .n{width:8mm;padding:0}
.g .pre{font-size:10pt;color:#575044}.g .sig td{height:11mm;background:#fff}.g .sig .nm{font-weight:400;font-size:11pt;white-space:normal}
.bx{display:inline-block;width:4.6mm;height:4.6mm;border:.35mm solid #1d1b17;border-radius:.8mm;vertical-align:-1mm;margin-inline-end:1.5mm;text-align:center;font-size:12pt;line-height:3.8mm}
.bx.r{border-radius:50%}
.ln{display:block;border-bottom:.3mm dotted #575044;height:9mm}.fl{display:flex;gap:4mm;align-items:flex-end;margin-top:1.5mm}.fl>span{white-space:nowrap}.fl>i{flex:1;border-bottom:.3mm dotted #575044;height:8mm;font-style:normal;padding-inline:2mm}
.foot{margin-top:auto;display:flex;gap:8mm;align-items:stretch;font-size:10.5pt;padding-top:3mm}
.foot>div{flex:1}.foot .off{border:.3mm dashed #6e6556;border-radius:2mm;padding:1.5mm 4mm;color:#575044;flex:1.3}
.o{position:relative;display:inline-grid;place-items:center;width:6.2mm;height:6.2mm;border:.35mm solid #1d1b17;border-radius:50%;font:400 9.5pt/1 'IBM Plex Sans Arabic';color:#575044;margin:0 .6mm;vertical-align:middle;font-variant-numeric:tabular-nums}
.o.x::after{content:"";position:absolute;inset:-.9mm;background:linear-gradient(45deg,transparent 46%,#1f3f9c 46% 54%,transparent 54%),linear-gradient(-45deg,transparent 45%,#1f3f9c 45% 53%,transparent 53%)}
.rule{flex:none}.g .t{padding:0}.g .e{border-inline-end:.55mm solid #1d1b17}.g th.w,.g th.w3{font:600 9pt/1.25 'IBM Plex Sans Arabic';padding:.6mm 0;color:#1d1b17}.g th.w{width:9.1mm}.g th.w3{width:13mm;font-size:9.5pt}.rec th.w{width:9.6mm;font-size:10pt}.term th.w{width:12mm;font-size:10pt}.att .again th{height:7mm}.att td{height:9.2mm}.dots{display:block;border-bottom:.3mm dotted #575044;height:5mm;margin:0 1.5mm}
.how .o{margin:0 1mm}.c{position:absolute;width:5mm;height:5mm;background:#000}.c1{top:5mm;left:5mm}.c2{top:5mm;right:5mm}.c3{bottom:5mm;left:5mm}.c4{bottom:5mm;right:5mm}
.cir td{white-space:nowrap}.cir .ps{font-size:10.5pt;color:#1d1b17;font-weight:600;padding:0 .5mm}
.box{border:.35mm solid #6e6556;border-radius:3mm;padding:2.2mm 5mm 3.5mm;margin-bottom:3mm}.box h2{margin:0;font-size:13pt;display:flex;align-items:center;gap:2mm}
.ops{display:flex;flex-wrap:wrap;gap:1.5mm 7mm;margin-top:1.5mm}
.ink{color:#1f3f9c;font-family:'DecoType Naskh','Diwan Thuluth','Geeza Pro',cursive;font-size:17pt;line-height:1;font-weight:400}
.land .g td{height:8.7mm}.land .g.term td{height:7.4mm;padding-block:0}.land .title h1{flex:0 0 auto}.land .title{align-items:center}.land .how{margin-bottom:2mm;padding-block:1mm}.land .foot{padding-top:2mm}
.tight .ln,.tight .fl>i{height:7mm}.tight .box{padding-block:1.6mm 2.6mm;margin-bottom:2.4mm}
.slip{height:138mm;padding:9mm 13mm 5mm;display:flex;flex-direction:column}.slip .head .mark{width:10mm;height:10mm}.slip+.slip{border-top:.3mm dashed #777}
.slip .title h1{font-size:16pt}.slip .title{margin:2.5mm 0 1mm}.slip .ln{height:8mm}
"""

LOGO = ('<svg width="0" height="0" style="position:absolute"><symbol id="school" viewBox="0 0 48 48"><circle cx="24" cy="24" r="22.5" fill="#fff" stroke="#C4913A" stroke-width="2"/>'
        '<path d="M24 36V22" stroke="#0F5A50" stroke-width="2.5" fill="none"/><path d="M24 24C14 24 12 16 12 14c8-1 12 3 12 10zM24 22c0-8 5-12 12-11 0 7-5 11-12 11z" fill="#0F5A50"/></symbol></svg>')


def qr(no):
    return "data:image/png;base64," + base64.b64encode((pathlib.Path(__file__).parent / "qr" / f"qr-{no}.png").read_bytes()).decode()


def head(no="", form=""):
    code = f'<div>{SAID}</div><img src="{qr(form)}" alt="">' if form else f'<div>رقم الورقة<b><bdi>{no}</bdi></b></div><img src="{qr(no)}" alt="">' if no else ""
    return ('<div class="head"><svg class="mark"><use href="#school"/></svg><div><div class="school">مدرسة النور النموذجية</div>'
            f'<div class="sub">السنة الدراسية <bdi>2026/2027</bdi></div></div><div class="meta">{code}</div></div><div class="rule"></div>')


def title(t, *chips):
    return f'<div class="title"><h1>{t}</h1>' + "".join(f'<span class="chip">{c}</span>' for c in chips) + "</div>"


def foot(back, sign=True):
    s = '<div>توقيع المعلّم<span class="ln"></span></div>' if sign else ""
    return f'<div class="foot"><div><b>تُعاد إلى الإدارة</b><br>{back}</div>{s}<div class="off">خاص بالإدارة<br>أُدخلت يوم ‎……………… بواسطة ………………………</div></div>'


def page(body, land=False):
    # the sheets a phone can read are the numbered ones: they carry the four corner marks
    marks = "".join(f'<i class="c c{k}"></i>' for k in (1, 2, 3, 4)) if "رقم الورقة" in body else ""
    return f'<section class="pg{" land" if land else ""}">{marks}{body}</section>'


def o(crossed=False):
    return f'<span class="o{" x" if crossed else ""}"></span>'


def row(i, name, cells):
    return f'<tr><td class="n">{i + 1}</td><td class="nm">{name}</td>{cells}</tr>'


def ticks(n, on=None):
    """n empty circles, one per column; the column heading says what each means. A thick line closes the group."""
    return "".join(f'<td class="t{" e" if k == n - 1 else ""}">{o(k == on)}</td>' for k in range(n))


def names(xs, cls="w"):
    return "".join(f'<th class="{cls}{" e" if k == len(xs) - 1 else ""}">{x}</th>' for k, x in enumerate(xs))


CROSS = f'ضع علامة {o(True)} على الدائرة. <b>أخطأت؟</b> ضع خطًا تحت الدائرة الصحيحة.'


def ink(s):
    return f'<span class="ink">{s}</span>' if s else ""


STATES = ("غائب", "متأخر", "بعذر")


def attendance(filled=False):
    m = MARKS if filled else {}
    at = lambda d, i: {"غ": 0, "ت": 1, "ع": 2}.get(m.get(d, {}).get(i))
    words = names(STATES) * 5
    rows = "".join(row(i, n, "".join(ticks(3, at(d, i)) for d in range(5))) for i, n in enumerate(G3 + ["", ""]))
    done = '<tr class="sig"><td colspan="2" class="nm"><b>سجّلتُ حضور هذه الحصة</b></td>' + "".join(f'<td colspan="3" class="e">{o(filled and d < 3)}</td>' for d in range(5)) + "</tr>"
    return page(head("0412") + title("ورقة الحضور", SAID, "الثالثة أ", "الأسبوع من 27 إلى 31 ديسمبر 2026")
                + f'<div class="how">{CROSS}<br><b>لا تضع شيئًا للتلميذ الحاضر.</b> بعد كل حصة، ضع العلامة في آخر سطر.</div>'
                + '<table class="g cir att"><thead><tr><th class="n" rowspan="2">#</th><th class="e" rowspan="2" style="width:42mm">التلميذ</th>'
                + "".join(f'<th colspan="3" class="e">{a} <bdi>{b.split()[0]}</bdi><small><bdi dir="ltr">10:30–11:30</bdi></small></th>' for a, b in DAYS)
                + f'</tr><tr>{words}</tr></thead><tbody>{rows}<tr class="again"><td colspan="2" class="e"></td>{words}</tr>{done}</tbody></table>' + foot("في نهاية كل يوم، ثم تأخذها من جديد في الغد."))


NEW = ["النبأ 21–30", "عبس 17–32", "النبأ 12–20", "البقرة 6–16", "النازعات 15–26", "الغاشية 1–16", "الغاشية 17–26", "النبأ 31–40", "البروج 1–11", "عبس 33–42", "الليل 12–21", "التكوير 15–29"]
REV = ["النبأ 1–20", "عبس 1–16", "النبأ 1–11", "البقرة 1–5", "النازعات 1–14", "الأعلى 1–19", "الغاشية 1–16", "النبأ 21–30", "الطارق 1–10", "عبس 17–32", "الليل 1–11", "التكوير 1–14"]
REP = [10, 10, 0, 20, 10, 0, 10, 10, 0, 20, 0, 10]  # repetitions asked last time
LEVELS = ("متقن", "محفوظ", "يحتاج مراجعة")  # the product's own words for a passage (progress-state-*)
NEXT = ("5", "10", "20")
UNSET = {10}  # no learning unit yet: nothing is suggested
# pupil -> repetitions done (0 all, 1 half), level of the new passage, level of the revision, repetitions asked, another passage
WROTE = {0: (0, 1, None, 1, ""), 1: (1, None, 1, 0, ""), 3: (1, 0, 0, 2, ""), 4: (0, 1, None, 1, ""), 5: (None, None, 0, None, "الطارق 1–17"), 7: (1, 1, None, 1, ""), 9: (1, 2, None, 1, "")}


def recitation(filled=False):
    rows = ""
    for i, n in enumerate(GQ):
        w = WROTE.get(i, (None, None, None, None, "")) if filled else (None, None, None, None, "")
        new, rev = ('<i class="dots"></i>',) * 2 if i in UNSET else (NEW[i], REV[i])
        done = f'<td class="ps">{REP[i]} مرّات</td>' .replace("10 مرّات", "10 مرّات").replace("20 مرّات", "20 مرّة") + ticks(2, w[0]) if REP[i] else '<td class="pre">–</td><td></td><td class="e"></td>'
        rows += row(i, n, f'{done}<td class="ps">{new}</td>{ticks(3, w[1])}<td class="ps">{rev}</td>{ticks(3, w[2])}{ticks(3, w[3])}<td>{ink(w[4])}</td>')
    return page(head("0415") + title("ورقة الحفظ والتكرار", RACHID, "حلقة القرآن", "الاثنين 28 ديسمبر 2026 · <bdi dir=\"ltr\">13:30–14:30</bdi>")
                + f'<div class="how">{CROSS} لا تضع شيئًا لمن لم يسمّع.</div>'
                + '<table class="g cir rec"><thead><tr><th class="n" rowspan="2">#</th><th class="e" rowspan="2" style="width:35mm">التلميذ</th><th colspan="3" class="e">تكرار المرة السابقة</th><th colspan="4" class="e">الحفظ الجديد</th>'
                  '<th colspan="4" class="e">المراجعة</th><th colspan="3" class="e">يكرّر للمرة القادمة</th><th rowspan="2">مقطع آخر<small>بخط اليد</small></th></tr>'
                + f'<tr><th style="width:16mm">المطلوب</th>{names(("كلّه", "نصفه"))}<th style="width:26mm">المقطع</th>{names(LEVELS, "w3")}<th style="width:26mm">المقطع</th>{names(LEVELS, "w3")}{names(NEXT)}</tr></thead>'
                + f"<tbody>{rows}</tbody></table>" + foot("في نهاية يوم الحصة."), True)


UNITS = ("سورة كاملة", "عدد من الآيات", "صفحة", "ثُمن حزب", "رُبع حزب", "نصف حزب", "حزب كامل")
START = {0: (1, "10", "النبأ", "21"), 1: (0, "", "عبس", "1"), 2: (1, "8", "النبأ", "12"), 3: (2, "", "البقرة", "6"), 4: (1, "12", "النازعات", "15"), 5: (0, "", "الغاشية", "1"), 6: (1, "10", "الغاشية", "17"),
         7: (1, "10", "النبأ", "31"), 8: (1, "11", "البروج", "1"), 9: (3, "", "عبس", "33"), 11: (0, "", "التكوير", "1")}


def start():
    rows = "".join(row(i, n, ticks(7) + "<td></td>" * 3) for i, n in enumerate(GQ))
    return page(head("0411") + title("ورقة البداية", RACHID, "حلقة القرآن", "مرّة واحدة، وعند كل تغيير")
                + f'<div class="how">{CROSS} اختر لكل تلميذ مقدار ما يحفظه في كل مرة، ثم اكتب من أين يبدأ.</div>'
                + '<table class="g cir rec"><thead><tr><th class="n" rowspan="2">#</th><th class="e" rowspan="2" style="width:38mm">التلميذ</th><th colspan="7" class="e">كم يحفظ في كل مرة؟</th><th rowspan="2" style="width:22mm">كم آية؟<small>إن اخترت «عدد من الآيات»</small></th><th colspan="2">من أين يبدأ؟</th></tr>'
                + f'<tr>{names(UNITS, "w3")}<th>السورة</th><th style="width:20mm">الآية</th></tr></thead><tbody>{rows}</tbody></table>' + foot("قبل أول ورقة حفظ."), True)


EX = [("إعراب الجملة الاسمية", "20 ديسمبر"), ("دورة الماء", "24 ديسمبر"), ("أجزاء النبتة", "29 ديسمبر")]
HANDED = [{0, 1, 2, 3, 5, 6, 8, 9, 10, 12, 13}, {0, 1, 3, 4, 5, 6, 8, 9, 10, 12, 13}, {0, 1, 3, 5, 8, 9, 12}]


def exercises():
    rows = "".join(f'<tr><td class="n">{i + 1}</td><td class="nm">{n}</td>' + "".join(
        '<td class="pre">سُلِّم</td>' if k == 0 and i in HANDED[0] else f"<td>{o()}</td>" for k in range(3)) + "</tr>" for i, n in enumerate(G3))
    new = "".join(f'<div class="fl"><span>التمرين</span><i></i><span>المادة</span><i style="flex:.45"></i><span>يُسلَّم يوم</span><i style="flex:.4"></i></div>' for _ in range(2))
    return page(head("0418") + title("ورقة التمارين", SAID, "الثالثة أ", "الأسبوع من 27 إلى 31 ديسمبر 2026")
                + '<div class="how">لكل من سلّم تمرينه، ولو متأخرًا: ' + CROSS + '</div>'
                + '<table class="g"><thead><tr><th class="n">#</th><th style="width:56mm">التلميذ</th>' + "".join(f"<th>{t}<small>موعده {d}</small></th>" for t, d in EX)
                + f'</tr></thead><tbody>{rows}</tbody></table><div class="box" style="margin-top:4mm"><h2>تمارين جديدة</h2>{new}</div>' + foot("يوم الخميس 31 ديسمبر."))


GOOD, BETTER, HOME = ("الاجتهاد", "المشاركة", "التحسّن"), ("الانتباه", "المراجعة", "ترتيب الكراس"), ("مراجعة يومية", "قراءة", "تكرار الحفظ")
TERM = {0: ({0, 1}, {2}, {0}, 10, 5), 1: ({1, 2}, set(), {1}, 5, 5), 2: (set(), {1}, {0}, 5, 10)}


def term():
    rows = "".join(row(i, n, ticks(3) * 5) for i, n in enumerate(G3))
    goal = names(("5", "10", "15"))
    return page(head("0421") + title("ورقة آخر الفصل", SAID, "الثالثة أ", "الفصل الأول 2026/2027")
                + f'<div class="how">{CROSS} يقرأ الوليّ ما اخترته. لملاحظة أخرى: اكتبها خلف الورقة مع رقم التلميذ، <b>دون تفاصيل صحية</b>.</div>'
                + '<table class="g cir term"><thead><tr><th class="n" rowspan="2">#</th><th class="e" rowspan="2" style="width:40mm">التلميذ</th><th colspan="3" class="e">أحسن في</th><th colspan="3" class="e">يحتاج إلى تحسين</th><th colspan="3" class="e">في البيت</th><th colspan="3" class="e">الهدف: مقاطع جديدة</th><th colspan="3" class="e">الهدف: مقاطع مراجعة</th></tr>'
                + f"<tr>{names(GOOD, 'w3')}{names(BETTER, 'w3')}{names(HOME, 'w3')}{goal * 2}</tr></thead><tbody>{rows}</tbody></table>" + foot("قبل يوم الخميس 7 جانفي."), True)


def slip():
    kinds = [("إشادة", ["ساعد غيره", "شارك بفاعلية", "أتقن الحفظ", "رتّب مكانه", "أخرى"]),
             ("تنبيه", ["الكلام أثناء الدرس", "لم يُحضر الواجب", "لم يُحضر الأدوات", "تشتّت الانتباه", "أخرى"]),
             ("حادثة", ["شجار بسيط", "إتلاف أدوات", "الخروج دون إذن", "أخرى"])]
    k = "".join(f'<div class="ops" style="flex-wrap:nowrap;gap:4.5mm;font-size:11pt;white-space:nowrap"><b style="width:19mm"><span class="bx r"></span>{t}</b>' + "".join(f'<span><span class="bx"></span>{x}</span>' for x in xs) + "</div>" for t, xs in kinds)
    one = ('<div class="slip">' + head(form="slip") + title("ملاحظة سلوك")
           + f'<div class="fl" style="margin-top:0"><span>المعلّم: <b>{SAID}</b></span><span style="margin-inline-start:auto">التاريخ</span><i style="flex:.5"></i></div><div class="fl"><span>التلميذ</span><i></i><span>القسم</span><i style="flex:.5"></i></div>'
           + f'<div style="margin-top:3mm">{k}</div><div class="fl"><span>ماذا حدث؟</span><i></i></div><span class="ln"></span>'
             '<div class="ops" style="margin-top:3mm"><b>إلى من؟</b><span><span class="bx r"></span>الإدارة فقط</span><span><span class="bx r"></span>الأولياء فقط</span><span><span class="bx r"></span>الإدارة والأولياء</span></div>'
             '<div style="margin-top:auto;font-size:10pt;color:#575044">لا تكتب تفاصيل صحية، ولا أسماء تلاميذ آخرين. تلميذ واحد في كل قسيمة.</div></div>')
    return f'<section class="pg" style="padding:0;display:block">{one}{one}</section>'


def request():
    b = '<span class="bx"></span>'
    when = '<div class="fl"><span>يوم</span><i></i><span>من الساعة</span><i style="flex:.6"></i><span>إلى الساعة</span><i style="flex:.6"></i></div>'
    return page(head(form="request") + title("طلب إلى الإدارة") + f'<div class="fl" style="margin:0 0 3mm"><span>المعلّم: <b>{SAID}</b></span><span style="margin-inline-start:auto">التاريخ</span><i style="flex:.5"></i></div>'
                + f'<div class="box"><h2>{b}سأغيب</h2>{when}<div class="fl"><span>السبب (اختياري، دون تفاصيل صحية)</span><i></i></div></div>'
                + f'<div class="box"><h2>{b}حصة إضافية</h2><div class="fl"><span>القسم</span><i></i><span>القاعة</span><i style="flex:.6"></i><span>سببها</span><i></i></div>{when}</div>'
                + f'<div class="box"><h2>{b}إلغاء حصة</h2><div class="fl"><span>القسم</span><i></i><span>يوم</span><i></i><span>الساعة</span><i style="flex:.5"></i></div><div class="fl"><span>السبب</span><i></i></div></div>'
                + f'<div class="box"><h2>{b}رسالة إلى أولياء القسم</h2><div class="fl"><span>القسم</span><i></i></div><span class="ln"></span><span class="ln"></span></div>'
                + f'<div class="box"><h2>{b}اقتراح أو طلب آخر</h2><span class="ln"></span><span class="ln"></span></div>'
                + foot("في أي وقت. الغياب المفاجئ: اتصل بالإدارة."))


def availability():
    hours = [f"{h:02d}:00" for h in range(8, 18)]
    body = "".join(f'<tr><td class="pre"><bdi dir="ltr">{h}–{int(h[:2]) + 1:02d}:00</bdi></td>' + f"<td>{o()}</td>" * 7 + "</tr>" for h in hours)
    return page(head("0423") + title("أوقات التفرّغ", SAID, "الفصل الثاني 2026/2027")
                + '<div class="how">لكل ساعة يمكنك أن تعمل فيها: ' + CROSS + '</div>'
                + '<table class="g"><thead><tr><th style="width:27mm">الساعة</th>' + "".join(f"<th>{d}</th>" for d in ("الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"))
                + f'</tr></thead><tbody>{body}</tbody></table><div class="fl" style="margin-top:5mm"><span>ملاحظة</span><i></i></div>' + foot("قبل بداية الفصل."))


def cover():
    cell = '<b>الثالثة أ</b><br><span class="pre">غرفة 5</span>'
    return page(head() + title(f"أسبوع {SAID}", "من 27 إلى 31 ديسمبر 2026")
                + '<h2 style="margin:1mm 0 2mm">حصصك</h2><table class="g"><thead><tr><th style="width:27mm">الوقت</th>' + "".join(f"<th>{a}<small>{b}</small></th>" for a, b in DAYS)
                + f'</tr></thead><tbody><tr><td class="pre"><bdi dir="ltr">10:30–11:30</bdi></td>' + f'<td style="height:17mm">{cell}</td>' * 5 + "</tr></tbody></table>"
                + '<h2>تغيّر هذا الأسبوع</h2><ul><li>حصة إضافية للثالثة أ يوم الخميس <bdi dir="ltr">16:00–17:00</bdi> مع نادية حمدي: مراجعة قبل الامتحان.</li></ul>'
                + '<h2>إعلانات المدرسة</h2><ul><li><b>أسبوع الامتحانات</b> · يبدأ يوم 10 جانفي 2027 بجدول خاص، يصلك مطبوعًا قبله بأسبوع.</li>'
                  '<li><b>اجتماع المعلّمين</b> · الخميس 31 ديسمبر، الساعة <bdi dir="ltr">12:00</bdi>، المكتبة.</li></ul>'
                + '<h2>أوراق هذا الملف</h2><table class="g"><thead><tr><th style="width:22mm">الرقم</th><th>الورقة</th><th style="width:62mm">متى تعيدها</th></tr></thead><tbody>'
                + "".join(f'<tr><td>{a}</td><td class="nm">{b}</td><td>{c}</td></tr>' for a, b, c in (("0412", "الحضور · الثالثة أ", "نهاية كل يوم"), ("0418", "التمارين · الثالثة أ", "الخميس 31 ديسمبر"), ("–", "ملاحظة سلوك (قسيمتان)", "عند الحاجة"), ("–", "طلب إلى الإدارة", "عند الحاجة")))
                + "</tbody></table>" + '<div class="foot"><div><b>هذه الورقة تبقى عندك.</b><br>رقم الإدارة: <bdi dir="ltr">021 00 00 00</bdi></div></div>')


SHEETS = {"cover": cover(), "attendance": attendance(), "attendance_filled": attendance(True), "start": start(), "recitation": recitation(), "recitation_filled": recitation(True),
          "exercises": exercises(), "term": term(), "slip": slip(), "request": request(), "availability": availability()}


def document(body, fonts="../../../static/fonts/"):
    face = "".join(f"@font-face{{font-family:'{f}';font-weight:{w};src:url({fonts}{u})}}" for f, w, u in (
        ("Noto Kufi Arabic", "400 700", "noto-kufi-arabic.woff2"), ("IBM Plex Sans Arabic", "400", "plex-arabic-400.woff2"), ("IBM Plex Sans Arabic", "600 700", "plex-arabic-600.woff2")))
    return f'<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><style>{face}:root{{--main:#0F5A50;--second:#C4913A}}{DOC}{CSS}</style></head><body>{LOGO}{body}</body></html>'
