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


SCREENS = (("p_shot", p_shot), ("p_bad", lambda i: p_shot(i, False)), ("p_read", p_read), ("p_readrec", p_read_rec))
PHONES = {f"{n}{'_ios' if ios else ''}": f(ios) for n, f in SCREENS for ios in (0, 1)}
shell = P.SHELL[0].replace("</style></head>", (here / "photo.css").read_text() + "</style></head>")
data = json.dumps({"shell": shell, "phones": PHONES, "sheets": {"attendance_filled": S.SHEETS["attendance_filled"]}, "doc": S.document("@@")}, ensure_ascii=False).replace("</", "<\\/")
(here / "index.html").write_text((here / "page.html").read_text().replace("/*DATA*/", data))
print((here / "index.html").stat().st_size)
