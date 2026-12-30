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


# home: the captured page already carries the "to enter" card; add the "to print" one above it
home = web["home"].replace('id="home-attention-list">', 'id="home-attention-list">' + card("أوراق الأسبوع القادم لم تُطبع", "معلّمان · 3 إلى 7 جانفي", "طباعة"), 1)

# sidebar variant: the list gets its own entry after the teachers
item = f'<li><a class="side-item" href="#" aria-current="page">{I("printer", "icon icon-lg")}<span class="side-label">المتابعة الورقية</span></a></li>'
own = head.replace(' aria-current="page"', "")
own = re.sub(r'(<li>(?:(?!</li>).)*?المعلّمون(?:(?!</li>).)*?</li>)', lambda m: m[1] + item, own, count=1, flags=re.S)
assert item in own
lst = re.sub(r'<div class="place-tabs">.*?</div>', "", web["list"], count=1, flags=re.S)


def phone(ios):
    title = "مدرسة السدر"
    bar = "".join(f'<span{" aria-current=page" if t == "الرئيسية" else ""}>{I(i, "icon icon-lg")}{t}</span>'
                  for i, t in [("house", "الرئيسية"), ("sun", "اليوم"), ("camera", "المسح"), ("message-circle", "الرسائل"), ("layout-grid", "المدرسة")])
    body = ('<section class="of-panel attn"><div class="of-panel-head"><h2 class="of-title">يحتاج انتباهك</h2></div><ul class="attn-list">'
            + card("أوراق الأسبوع القادم لم تُطبع", "معلّمان · 3 إلى 7 جانفي", "طباعة") + card("4 أوراق بانتظار الإدخال", "منها حضور الثالثة أ اليوم", "إدخال", "secondary") + "</ul></section>")
    # the product's <head> (theme attributes and styles) and icon sprite, around a phone frame
    top = head[:head.index("</head>") + 7]
    sprite = "".join(re.findall(r"<symbol\b.*?</symbol>", head, re.S))
    return (f'{top}<body class="phone"><svg hidden>{sprite}</svg><div class="ph{" ios" if ios else ""}"><div class="st"><span>9:41</span><span>▮▮▮</span></div>'
            f'<div class="tp"><b>{title}</b></div><div class="sc">{body}</div><div class="bb">{bar}</div></div></body></html>')


frames = [
    ("1 · Home card, to print and to enter", "Recommended. «إدخال» was approved in the first mockup (FR-006) and never built. «طباعة» is new: it shows from Thursday while next week's sheets are not printed, and opens the print form.", [head + home + tail]),
    ("2 · The teacher's own page", "Approved in the first mockup, never built: how the teacher works, and a printer button that prints only their sheets.", [head + web["staff"] + tail]),
    ("3 · Its own place in the menu", "Alternative to the sixth tab of «اليوم»: one tap from anywhere. Costs a menu line in every school, including those with no teacher on paper, unless it shows only when one exists (recommended).", [own + lst + tail]),
]
phones = [("4 · Android and iPhone home", "The same two cards. «طباعة» opens the print sheet, «إدخال» the list.", [phone(False), phone(True)])]


def esc(x):
    return x.replace("&", "&amp;").replace('"', "&quot;")


out = ['<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Manbitna · 061 · Quick access to paper sheets (mockup)</title>'
       '<style>body{margin:0 auto;max-width:1330px;padding:40px 24px 100px;background:#FAF9F7;color:#1C1B19;font:16px/1.6 Figtree,system-ui,sans-serif}h1{margin:0}h2{margin:56px 0 4px;font-size:22px}p{margin:4px 0 16px;color:#57534C;max-width:90ch}'
       'iframe{display:block;border:1px solid #D8D2C6;border-radius:12px;background:#fff}.row{display:flex;flex-wrap:wrap;gap:28px;overflow-x:auto}</style></head><body>'
       '<h1>061 · Where the paper sheets should be reachable</h1><p>Spotlight actions are already built («طباعة أوراق الأسبوع», «إدخال ورقة»). Pick any of the four.</p>']
for group, w, h in ((frames, 1280, 800), (phones, 392, 802)):
    for t, p, docs in group:
        out.append(f"<h2>{t}</h2><p>{p}</p><div class=row>" + "".join(f'<iframe width="{w}" height="{h}" title="{t}" srcdoc="{esc(doc)}"></iframe>' for doc in docs) + "</div>")
(here / "quick-access.html").write_text("".join(out) + "</body></html>")
