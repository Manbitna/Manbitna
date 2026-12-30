#!/usr/bin/env python3
"""Builds quick-access.html from the pages already captured into index.html. Fictional demo data only."""
import json
import pathlib
import re

here = pathlib.Path(__file__).parent
s = (here / "index.html").read_text()
d = json.JSONDecoder().raw_decode(s[s.index('{"shell"'):].replace("<\\/", "</"))[0]
(head, tail), web = d["shell"], d["web"]


def I(n, c="icon icon-md"):
    return f'<svg class="{c}" aria-hidden="true"><use href="#i-{n}"/></svg>'


def card(title, status, action, variant="primary"):
    return (f'<li class="attn-card"><div class="attn-text"><p class="attn-kind">{I("printer", "icon icon-sm")}<span>المتابعة الورقية</span></p>'
            f'<h3 class="attn-title">{title}</h3><p class="attn-status">{status}</p></div><a class="btn" data-variant="{variant}" data-size="small" href="#"><span class="btn-label">{action}</span></a></li>')


# round 2: paper follow-up has its own menu entry with the number to enter; the home carries no paper card
item = (f'<li><a class="side-item" href="#"{{}}>{I("printer", "icon icon-lg")}<span class="side-label">المتابعة الورقية</span>'
        '<span class="badge">4</span></a></li>')


def shell(current):
    h = head.replace(' aria-current="page"', "")
    h = re.sub(r'(<li>(?:(?!</li>).)*?المعلّمون(?:(?!</li>).)*?</li>)', lambda m: m[1] + item.replace("{}", ' aria-current="page"' if current == "المتابعة الورقية" else ""), h, count=1, flags=re.S)
    if current != "المتابعة الورقية":
        h = re.sub(r'(<a class="side-item" href="#")(>(?:(?!</a>).)*?<span class="side-label">' + current + "</span>)", r'\1 aria-current="page"\2', h, count=1, flags=re.S)
    assert "المتابعة الورقية" in h
    return h


home = re.sub(r'<li class="attn-card"><div class="attn-text"><p class="attn-kind">(?:(?!</li>).)*?المتابعة الورقية(?:(?!</li>).)*?</li>\s*', "", web["home"], count=1, flags=re.S)
home = home.replace("مسح بطاقات الطلاب", "مسح")
assert "4 أوراق" not in home
lst = re.sub(r'<div class="place-tabs">.*?</div>', "", web["list"], count=1, flags=re.S)


def phone(ios, title, content, current):
    bar = "".join(f'<span{" aria-current=page" if t == current else ""}>{I(i, "icon icon-lg")}{t}</span>'
                  for i, t in [("house", "الرئيسية"), ("sun", "اليوم"), ("camera", "المسح"), ("message-circle", "الرسائل"), ("layout-grid", "المدرسة")])
    # the product's <head> (theme attributes and styles) and icon sprite, around a phone frame
    top = head[:head.index("</head>") + 7]
    sprite = "".join(re.findall(r"<symbol\b.*?</symbol>", head, re.S))
    return (f'{top}<body class="phone"><svg hidden>{sprite}</svg><div class="ph{" ios" if ios else ""}"><div class="st"><span>9:41</span><span>▮▮▮</span></div>'
            f'<div class="tp"><b>{title}</b></div><div class="sc">{content}</div><div class="bb">{bar}</div></div></body></html>')


def line(icon, label, end=""):
    return (f'<div style="display:flex;align-items:center;gap:12px;min-height:52px;padding:0 14px;border-bottom:1px solid var(--mb-line)">{I(icon, "icon icon-lg")}'
            f'<b style="flex:1;font-weight:600">{label}</b>{end}</div>')


menu = '<div class="card" style="padding:0">' + "".join(line(i, t) for i, t in [("graduation-cap", "الطلاب"), ("users", "المجموعات"), ("user", "المعلّمون")]) \
    + line("printer", "المتابعة الورقية", '<span class="badge">4</span>') + line("wallet", "المالية") + "</div>"
late = ('<section class="of-panel attn"><div class="of-panel-head"><h2 class="of-title">يحتاج انتباهك</h2></div><ul class="attn-list">'
        '<li class="attn-card" style="display:flex;flex-direction:row;align-items:center;gap:12px"><div class="attn-text" style="flex:1">'
        f'<p class="attn-kind">{I("printer", "icon icon-sm")}<span>المتابعة الورقية</span></p><h3 class="attn-title">ورقتان متأخّرتان</h3><p class="attn-status">من الأسبوع الماضي</p></div>'
        '<a class="btn" data-variant="secondary" data-size="small" href="#"><span class="btn-label">إدخال</span></a></li></ul></section>')

frames = [
    ("1 · Home, with nothing added", "No paper card in «يحتاج انتباهك». The menu entry and its number carry it. The yellow button says «مسح»; building that means the web scanner must also open sheet codes.", [shell("الرئيسية") + home + tail]),
    ("2 · Its own place in the menu", "Your pick. Leaves the «اليوم» tabs. Shown only in schools with a teacher on paper; the number is the sheets waiting to be entered.", [shell("المتابعة الورقية") + lst + tail]),
    ("3 · The teacher's own page", "How the teacher works, and a printer button for their sheets only.", [shell("المعلّمون") + web["staff"] + tail]),
]
phones = [
    ("4 · Android and iPhone: the «المدرسة» tab", "The same entry and number.", [phone(False, "المدرسة", menu, "المدرسة"), phone(True, "المدرسة", menu, "المدرسة")]),
    ("5 · Optional: a home card only when sheets are late", "Not recommended unless sheets get forgotten. One card, with the button beside the text.", [phone(False, "مدرسة السدر", late, "الرئيسية"), phone(True, "مدرسة السدر", late, "الرئيسية")]),
]


def esc(x):
    return x.replace("&", "&amp;").replace('"', "&quot;")


out = ['<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Manbitna · 061 · Quick access to paper sheets (mockup)</title>'
       '<style>body{margin:0 auto;max-width:1330px;padding:40px 24px 100px;background:#FAF9F7;color:#1C1B19;font:16px/1.6 Figtree,system-ui,sans-serif}h1{margin:0}h2{margin:56px 0 4px;font-size:22px}p{margin:4px 0 16px;color:#57534C;max-width:90ch}'
       'iframe{display:block;border:1px solid #D8D2C6;border-radius:12px;background:#fff}.row{display:flex;flex-wrap:wrap;gap:28px;overflow-x:auto}</style></head><body>'
       '<h1>061 · Where the paper sheets should be reachable</h1><p>Spotlight actions are already built («طباعة أوراق الأسبوع», «إدخال ورقة»). Round 2.</p>']
for group, w, h in ((frames, 1280, 800), (phones, 392, 802)):
    for t, p, docs in group:
        out.append(f"<h2>{t}</h2><p>{p}</p><div class=row>" + "".join(f'<iframe width="{w}" height="{h}" title="{t}" srcdoc="{esc(doc)}"></iframe>' for doc in docs) + "</div>")
(here / "quick-access.html").write_text("".join(out) + "</body></html>")
