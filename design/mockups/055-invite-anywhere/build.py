#!/usr/bin/env python3
"""Builds index.html from pages captured from the demo app, adding only the invite controls.

Usage: python3 build.py <dir with captured *.html>. Fictional demo data only.
"""
import json
import pathlib
import re
import sys

src = pathlib.Path(sys.argv[1])
out = pathlib.Path(__file__).parent / "index.html"


def icon(name, cls="icon icon-md"):
    return f'<svg class="{cls}" aria-hidden="true"><use href="#i-{name}"/></svg>'


def load(name):
    s = (src / f"{name}.html").read_text()
    # keep only the scripts that drive the data view, sheets and toasts
    s = re.sub(r"<script\b(?![^>]*(?:ui|data-view|toast)\.js)[^>]*>.*?</script>", "", s, flags=re.S)
    s = re.sub(r'<link rel="(?:preload|manifest|icon|apple-touch-icon)"[^>]*>', "", s)
    s = re.sub(r'<img[^>]*profile-photos[^>]*>', "", s)
    s = re.sub(r'(href|src)="/(css|js|img|fonts)/', r'\1="../../../static/\2/', s)
    s = s.replace('"/icons.svg', '"../../../static/icons.svg')
    s = re.sub(r"<html\b", '<html data-theme="light"', s, count=1) if 'data-theme=' not in s[:300] else s
    return re.sub(r"demo-[0-9a-f]{8}", "school", s)


CHIP = {
    "none": ("unmarked", "circle-dashed", "بلا حساب"),
    "nomail": ("unmarked", "circle-dashed", "بلا بريد"),
    "sent": ("late", "clock", "دعوة مرسلة"),
    "has": ("present", "check", "لديه حساب"),
}


def chip(state):
    kind, ic, label = CHIP[state]
    return f'<span class="chip" data-kind="{kind}">{icon(ic, "icon chip-icon")}<span>{label}</span></span>'


def act(label="دعوة", ic="mail"):
    return f'<a class="dv-act" href="#invite">{icon(ic)}<span>{label}</span></a>'


def menu_items():
    return (f'<a class="dv-mi" href="#">{icon("send")}<span>إعادة إرسال الدعوة</span></a>'
            f'<a class="dv-mi" href="#" data-danger>{icon("x")}<span>إلغاء الدعوة</span></a>')


STATES = ["none", "sent", "has", "nomail", "none", "has", "none"]


def drop_last_optional(page):
    """Makes room for the account column: the last optional column goes."""
    head = re.search(r"<colgroup>.*?</thead>", page, re.S)
    if not head or "c-opt" not in head[0]:
        return page
    cols = re.findall(r'<col(?![a-z])[^>]*>', head[0])
    cols = [c for c in cols if "dv-cck" not in c and "dv-cact" not in c]
    last = max(i for i, c in enumerate(cols) if "c-opt" in c)
    page = page.replace(head[0], head[0].replace(cols[last], "", 1) if head[0].count(cols[last]) == 1 else
                        "".join(head[0].rsplit(cols[last], 1)), 1)
    ths = [t for t in re.findall(r'<th role="columnheader" scope="col".*?</th>', page, re.S)]
    page = page.replace(ths[last], "", 1)

    def drop(m):
        tds = re.findall(r'<td role="cell"(?: class="(?!dv-ckc|dv-end)[^"]*")[^>]*>.*?</td>', m[0], re.S)
        return m[0].replace(tds[last], "", 1) if last < len(tds) else m[0]

    return re.sub(r'<tr role="row"[^>]*class="dv-r.*?</tr>', drop, page, flags=re.S)


def invite_list(page, label="دعوة", header="دعوة من بلا حساب"):
    """Adds the account column, the row button, the menu items, the bulk and header actions."""
    n = 0

    def row(m):
        nonlocal n
        state = STATES[n % len(STATES)]
        n += 1
        tr = m.group(0)
        tr = tr.replace('<td role="cell" class="dv-end">', f'<td role="cell">{chip(state)}</td><td role="cell" class="dv-end">', 1)
        if state in ("none", "nomail"):
            tr = re.sub(r'(<div class="dv-acts">)', lambda g: g[1] + act(label), tr, count=1)
        if state == "sent":
            tr = re.sub(r'(<span class="dv-second">[^<]*)', r'\1 · دعوة مرسلة', tr, count=1)
            tr = re.sub(r'(<div class="dv-menu"[^>]*>)', lambda g: g[1] + menu_items(), tr, count=1)
        return tr

    page = drop_last_optional(page)
    page = re.sub(r'<tr role="row"[^>]*class="dv-r.*?</tr>', row, page, flags=re.S)
    page = page.replace('<col class="dv-cact">', '<col data-w="20"><col class="dv-cact">')
    page = re.sub(r'(<th role="columnheader"><span class="visually-hidden">)',
                  r'<th role="columnheader" scope="col">الحساب</th>\1', page)
    page = header_action(page, header, "#bulk")
    bulk = f'<button type="button" class="dv-tool is-icon" aria-label="دعوة المحدّدين" title="دعوة المحدّدين">{icon("mail")}</button>'
    return page.replace('<span class="dv-gap"></span>', '<span class="dv-gap"></span>' + bulk)


def header_action(page, label, href="#invite"):
    """Appends to the header band in the style of its neighbours: icon only beside icon
    buttons (record pages), icon and label beside labelled ones; never first, so never filled."""
    start = page.index("band-titles", page.index("<main"))
    end = page.index("</header>", start)
    band = page[start:end]
    if "header-action" in band:
        button = f'<a class="hdr-btn header-action" href="{href}">{icon("mail")}<span>{label}</span></a>'
    else:
        button = f'<a class="hdr-btn" href="{href}" aria-label="{label}" title="{label}">{icon("mail")}</a>'
    if "band-actions" in band:
        i = start + band.rindex("</div>")
        return page[:i] + button + page[i:]
    return page[:end] + f'<div class="page-actions band-actions">{button}</div>' + page[end:]


def card_invite(label):
    """The record's invite: a wide button closing the info block, drawn only without an account."""
    return (f'<a class="btn" data-variant="primary" data-size="wide" href="#invite" style="grid-column:1/-1">'
            f'{icon("mail")}<span class="btn-label">{label}</span></a>')


def teacher_record(page, label="دعوة للدخول"):
    i = page.index('</section>', page.index('data-testid="staff-facts"'))
    return page[:i] + card_invite(label) + page[i:]


def sheet(title, body, confirm):
    return (f'<dialog class="sheet" id="mk" aria-labelledby="mk-t"><div class="sheet-handle" aria-hidden="true"></div>'
            f'<div class="sheet-head"><h2 class="sheet-title t-heading" id="mk-t">{title}</h2>'
            f'<form method="dialog"><button class="sheet-close" aria-label="إغلاق">{icon("x")}</button></form></div>'
            f'<div class="sheet-body"><div class="stack">{body}<div class="sheet-actions">'
            f'<button class="btn" data-variant="primary" type="button"><span class="btn-label">{confirm}</span></button>'
            f'<button class="btn" data-variant="secondary" type="button"><span class="btn-label">إلغاء</span></button>'
            '</div></div></div></dialog>')


STYLE = """<style>
.mk-pop{border:1px solid var(--mb-line-strong);border-radius:12px;background:var(--mb-raised);box-shadow:var(--mb-shadow-raised);margin-block-start:4px;overflow:hidden}
.mk-opt{display:flex;gap:10px;align-items:center;min-block-size:56px;padding:4px 12px;border-block-end:1px solid var(--mb-line)}
.mk-opt:last-child{border:0}.mk-opt[aria-selected=true]{background:var(--mb-main-tint)}.mk-opt[aria-disabled=true]{opacity:.6}
.mk-opt>div,.mk-who>div{flex:1;min-inline-size:0;display:grid;line-height:21px}.mk-opt small,.mk-who small{color:var(--mb-fg2)}
.mk-av{display:grid;place-items:center;inline-size:36px;block-size:36px;border-radius:99px;background:var(--mb-main-tint);color:var(--mb-main-text);flex:none}
.mk-who{display:flex;gap:10px;align-items:center;padding:8px 12px;border:1px solid var(--mb-line-strong);border-radius:12px}
.mk-opt mark{background:none;color:inherit;font-weight:700}
.mk-more>summary{display:flex;gap:8px;align-items:center;justify-content:space-between;min-block-size:44px;cursor:pointer;color:var(--mb-main-text);border-block-start:1px solid var(--mb-line)}
.mk-more[open]>summary .icon{transform:rotate(180deg)}
</style>"""

AV = lambda n: f'<span class="mk-av">{n[0]}</span>'


def person_field(value=""):
    return ('<div class="field"><label class="field-label" for="mk-who">الشخص</label>'
            f'<input class="field-input" id="mk-who" role="combobox" aria-expanded="{"true" if value else "false"}" aria-controls="mk-list" '
            f'autocomplete="off" dir="auto" value="{value}" placeholder="اكتب اسمًا"></div>')


def option(name, sub, state, selected=False):
    off = ' aria-disabled="true"' if state == "has" else ""
    return (f'<div class="mk-opt" role="option" aria-selected="{"true" if selected else "false"}"{off}>{AV(name)}'
            f'<div><span><mark>أم</mark>{name[2:]}</span><small>{sub}</small></div>{chip(state)}</div>')


SUGGEST = ('<div class="mk-pop" id="mk-list" role="listbox">'
           + option("أمينة بوزيد", "معلّمة العربية", "none", True)
           + option("أمين زروقي", "وليّ أمر مريم", "nomail")
           + option("أميرة حداد", "موظفة · سكرتيرة", "sent")
           + option("أمجد بلقاسم", "طالب · الأولى أ", "has") + '</div>')


def who(name, sub):
    return (f'<div class="field"><span class="field-label">الشخص</span><div class="mk-who">{AV(name)}<div><b>{name}</b><small>{sub}</small></div>'
            f'<button type="button" class="dv-tool is-icon" aria-label="تغيير الشخص">{icon("x")}</button></div></div>')


def email(value=""):
    return ('<div class="field" data-kind="email"><label class="field-label" for="mk-e">البريد الإلكتروني</label>'
            f'<input class="field-input" id="mk-e" type="email" dir="ltr" value="{value}" placeholder="name@example.com"></div>')


def role(label):
    return ('<div class="field" data-kind="select"><label class="field-label" for="mk-r">الدور</label>'
            f'<span class="field-wrap select-wrap"><select class="field-input" id="mk-r"><option>{label}</option></select>'
            f'<span class="select-chevron" aria-hidden="true">{icon("chevron-down")}</span></span></div>')


def check(label, hint=""):
    h = f'<p class="fmsg" data-kind="help"><span>{hint}</span></p>' if hint else ""
    return ('<div class="choice-field"><label class="check"><input class="check-input" type="checkbox">'
            f'<span class="check-mark" aria-hidden="true"></span><span class="check-label">{label}</span></label>{h}</div>')


# the lists mirror domain::Permission::applies_to for the role; nothing else can be granted
TEACHER = [check("الاطّلاع على أرقام الهواتف"), check("نشر إعلانات التغطية"), check("مسح بطاقات الطلاب عند المدخل")]
ADMIN = [check("إدارة الأدوار والصلاحيات"), check("التعامل مع الرسوم الدراسية"),
         check("الاطّلاع على الرواتب", "لا تُمنح تلقائيًا لأي دور."), check("الاطّلاع على أرقام الهواتف"),
         check("مسح بطاقات الطلاب عند المدخل")]


def more(checks, opened=False):
    note = '<p class="t-small">استثنائية: أغلب الدعوات لا تحتاجها.</p>'
    return (f'<details class="mk-more"{" open" if opened else ""}><summary><span>صلاحيات إضافية وخيارات</span>{icon("chevron-down")}</summary>'
            f'<div class="stack">{note}{"".join(checks)}<a class="link" href="#">تحديد مدة الدور</a> <a class="link" href="#">إضافة صورة</a></div></details>')


def invite(body):
    return STYLE + sheet("دعوة", body, "إرسال الدعوة")


NEW = {
    "f_empty": invite(person_field()),
    "f_typing": invite(person_field("أم") + SUGGEST),
    "f_teacher": invite(who("أمينة بوزيد", "معلّمة العربية") + email("amina.b@example.com") + role("المعلّم") + more(TEACHER)),
    "f_teacher_open": invite(who("أمينة بوزيد", "معلّمة العربية") + email("amina.b@example.com") + role("المعلّم") + more(TEACHER, True)),
    "f_admin_open": invite(who("أميرة حداد", "موظفة · سكرتيرة") + email("amira.h@example.com") + role("مسؤول الإدارة") + more(ADMIN, True)),
    "f_nomail": invite(who("أمين زروقي", "وليّ أمر مريم") + email() + role("وليّ الأمر")),
}


BULK = sheet("دعوة من بلا حساب",
             '<dl class="details">'
             '<div class="details-row"><dt class="details-label t-small">تُرسل الآن</dt><dd class="details-value">5 دعوات</dd></div>'
             '<div class="details-row"><dt class="details-label t-small">بلا بريد</dt><dd class="details-value">2 · <a class="link" href="#">إضافة البريد</a></dd></div>'
             '<div class="details-row"><dt class="details-label t-small">دعوتهم سارية</dt><dd class="details-value">3 · لن تُكرَّر</dd></div>'
             '</dl>', "إرسال 5 دعوات")


def with_toast(page):
    # static copy of toast.js's element: the shipped one hides after 8 s
    toast = ('<div class="toast-region"><div class="toast"><span class="toast-text">أُرسلت الدعوة إلى أمينة بوزيد</span>'
             '<button type="button" class="toast-undo">إلغاء</button></div></div>')
    return page.replace("</body>", toast + "</body>")


def with_sheet(page, html):
    return page.replace("</body>", html + "</body>")


def guardian_record(page):
    page = page.replace('<dd class="details-value">لا يوجد حساب</dd>',
                        f'<dd class="details-value">{chip("nomail")}</dd>')
    return re.sub(r'<p><a class="link" href="[^"]*/admin/people">.*?</a></p>', card_invite("دعوة للدخول"), page, flags=re.S)


def guardian_tab(page, variant):
    """Three ways to fit invite in a guardian row. Guardians 1 and 2: no account, invited."""
    parts = page.split('<li class="guardian-row"')
    for n in range(1, len(parts)):
        li, state = parts[n], "none" if n == 1 else "sent"
        link = f'<a class="btn" data-variant="secondary" href="#invite">{icon("mail")}<span class="btn-label">دعوة</span></a>'
        msg = re.search(r'<a class="btn"[^>]*data-testid="write">.*?</a>', li, re.S)
        ask = re.search(r'<a class="btn"[^>]*data-testid="presence-ask">.*?</a>', li, re.S)
        if variant == "swap":
            # no account: message cannot reach them, so invite takes its place
            if msg:
                li = li.replace(msg[0], link if state == "none" else "", 1)
            if state == "sent":
                li = li.replace('<div class="guardian-row-detail">', f'<div class="guardian-row-detail">{chip("sent")}', 1)
        else:
            if msg:
                li = li.replace(msg[0], "", 1)
            if variant == "detail":
                extra = chip("none") + f' <a class="link" href="#invite">دعوة</a>' if state == "none" else chip("sent")
                li = li.replace('<div class="guardian-row-detail">', f'<div class="guardian-row-detail">{extra}', 1)
            else:  # menu: call and invite stay, the rest moves under ⋯
                if ask:
                    li = li.replace(ask[0], link if state == "none" else chip("sent"), 1)
                items = "".join(f'<a class="dv-mi" href="#">{icon(i)}<span>{t}</span></a>' for i, t in (
                    ("bell", "اطلب الحضور"), ("pencil", "تعديل"), ("arrow-down", "تأخير في ترتيب الاتصال")))
                items += f'<a class="dv-mi" href="#" data-danger>{icon("x")}<span>إنهاء</span></a>'
                more = (f'<button type="button" class="dv-more" popovertarget="mk-m{n}" aria-label="إجراءات أخرى">{icon("ellipsis")}</button>'
                        f'<div class="dv-menu" id="mk-m{n}" popover>{items}</div>')
                a = li.index('<div class="guardian-row-actions">')
                b = li.index('</form>', a) if '</form>' in li[a:] else li.index('</div>', a)
                b = li.index('</div>', b) + 6
                li = li[:a] + li[b:]
                c = li.index('<div class="guardian-row-contact">')
                c = li.index('</div>', c)
                li = li[:c] + more + li[c:]
        parts[n] = li
    return header_action('<li class="guardian-row"'.join(parts), "دعوة الأولياء")


def absent(page):
    n = 0

    def row(m):
        nonlocal n
        n += 1
        if n % 2 == 0:
            return m.group(0)
        return m.group(0).replace('<div class="dv-acts">', '<div class="dv-acts">' + act("دعوة الوليّ"), 1)

    return re.sub(r'<tr role="row"[^>]*class="dv-r.*?</tr>', row, page, flags=re.S)


def home(page):
    card = ('<li class="attn-card" data-testid="attention-card" data-kind="invite"><div class="attn-text">'
            '<p class="attn-kind"><span>بلا حساب</span></p><h3 class="attn-title">31 عائلة و4 موظفين</h3>'
            '<p class="attn-status">لا تصلهم الإعلانات ولا الرسائل</p></div>'
            '<a class="btn" data-variant="primary" data-size="small" href="#bulk"><span class="btn-label">دعوتهم</span></a></li>')
    return page.replace('id="home-attention-list">', 'id="home-attention-list">' + card, 1)


staff = invite_list(load("staff"))
students = invite_list(load("students"), "دعوة الوليّ", "دعوة العائلات")
guardians = invite_list(load("guardians"))
people = invite_list(load("people"))
teacher = teacher_record(load("staff_record"))
guardian = guardian_record(load("guardians_record"))
student = guardian_tab(load("students_tab"), "swap")
student_detail = guardian_tab(load("students_tab"), "detail")
student_menu = guardian_tab(load("students_tab"), "menu")


pages = {
    "staff": staff, "students": students, "guardians": guardians, "people": people,
    "teacher": teacher, "guardian": guardian, "student": student, "student_detail": student_detail, "student_menu": student_menu,
    "absent": absent(load("absent")), "home": home(load("home")),
    **{k: with_sheet(staff, v) for k, v in NEW.items()},
    "bulk": with_sheet(guardians, BULK), "sent": with_toast(teacher_record(load("staff_record"), "إعادة إرسال الدعوة")),
}

WEB, PHONE = "web", "phone"
# (id, title, text, [(page, device, caption, action)])
sections = [
    ("lists", "1 · Lists: the data view's own slots",
     "New «الحساب» column with the shared status chip. The row button is the data view's existing row action "
     "(the one «اتصال» uses). Resend and cancel sit in ⋯. Bulk invite joins the selection bar; the header button is the shipped header action.",
     [("staff", WEB, "Staff / teachers", ""), ("students", WEB, "Students: invite the guardian", ""),
      ("guardians", WEB, "Guardians", ""), ("people", WEB, "People", ""),
      ("guardians", WEB, "Selection: bulk invite in the existing bar", "select"),
      ("staff", WEB, "Invited row: resend and cancel in ⋯", "menu")]),
    ("records", "2 · Record pages",
     "Teacher and guardian: one wide button closing the info block, only when there is no account. A guardian row shows either the button or the status chip.",
     [("teacher", WEB, "Teacher", ""), ("guardian", WEB, "Guardian", ""), ("student", WEB, "Student · A: invite takes «مراسلة»’s place (no account, so no message)", ""),
      ("student_detail", WEB, "Student · B: status and invite link in the detail line", ""),
      ("student_menu", WEB, "Student · C: call and invite only, the rest under ⋯", "rowmenu")]),
    ("tap", "3 · What a tap does",
     "Email on file and one role: sent, with the shipped toast and undo. No email: one field. Several roles: "
     "the shipped invite sheet with its role list, photo, grants and dates. Bulk: a summary before sending.",
     [("sent", WEB, "Sent, with undo", "toast"), 
      ("bulk", WEB, "Bulk summary", "sheet")]),
    ("form", "3b · The invite form, redesigned (one component everywhere)",
     "One autocomplete instead of search, button and select. The role is preset from who the person is. "
     "Permissions are closed by default and list only what the access policy allows for that role. "
     "A row that already knows the person, email and role skips the form.",
     [("f_empty", WEB, "Opened with no one chosen", "sheet"), ("f_typing", WEB, "Typing: suggestions with their account state", "sheet"),
      ("f_teacher", WEB, "Teacher chosen: the happy path", "sheet"), ("f_teacher_open", WEB, "Teacher, exceptional permissions opened", "sheet"),
      ("f_admin_open", WEB, "Administrator: a different list", "sheet"), ("f_nomail", WEB, "No email: the field is empty and required", "sheet")]),
    ("else", "4 · Where a missing account blocks something",
     "Absence follow-up and the director's home.",
     [("absent", WEB, "Absent pupils", ""), ("home", WEB, "Home", "")]),
    ("phone", "5 · Phone width",
     "The same real pages at 390px. Android and iPhone use the same data view, sheet and toast components.",
     [("guardians", PHONE, "Guardians", ""), ("staff", PHONE, "Staff", ""), ("teacher", PHONE, "Teacher", ""),
      ("student", PHONE, "Student", ""), ("f_typing", PHONE, "Autocomplete", "sheet"),
      ("f_teacher", PHONE, "Teacher chosen", "sheet"), ("f_teacher_open", PHONE, "Permissions opened", "sheet"), ("sent", PHONE, "Sent", "toast")]),
]

data = json.dumps({"pages": pages, "sections": sections}, ensure_ascii=False).replace("</", "<\\/")

out.write_text("""<!doctype html><html lang="en" dir="ltr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Manbitna · 055 · Invite from anywhere (mockup)</title>
<link href="https://fonts.googleapis.com/css2?family=Figtree:wght@400;600;700&display=swap" rel="stylesheet">
<style>body{margin:0;background:#FAF9F7;color:#1C1B19;font-family:Figtree,system-ui,sans-serif}
main{max-width:1330px;margin:0 auto;padding:40px 24px 100px}h1{font-size:32px;margin:0}h2{font-size:23px;margin:56px 0 4px}
p{color:#57534C;max-width:90ch;line-height:1.55;margin:4px 0}nav{display:flex;flex-wrap:wrap;gap:6px 18px;margin-top:12px}a{color:inherit}
figure{margin:24px 0 0}figcaption{font-weight:600;margin-bottom:8px}.scroll{overflow-x:auto}
iframe{display:block;border:1px solid #D8D2C6;border-radius:12px;background:#fff}iframe.web{width:1280px;height:760px}
iframe.phone{width:375px;height:780px;border:8px solid #1C1B19;border-radius:40px}
.phones{display:flex;flex-wrap:wrap;gap:24px}.phones figcaption{text-align:center}</style></head><body><main id="m">
<h1>055 · Invite from anywhere</h1><p>Real pages captured from the demo school, with only the invite controls added. Account states are invented for the mockup.</p></main>
<script type="application/json" id="data">""" + data + """</script>
<script>
const D=JSON.parse(document.getElementById('data').textContent),m=document.getElementById('m');
const nav=m.appendChild(document.createElement('nav'));
function act(f,what){const d=f.contentDocument,w=f.contentWindow;if(!d)return;
 if(what==='sheet')d.getElementById('mk').showModal();
 if(what==='sheetend'){const s=d.getElementById('mk');s.showModal();[s,...s.querySelectorAll('*')].forEach(e=>e.scrollTop=e.scrollHeight);}
 if(what==='select')[...d.querySelectorAll('input[name=id]')].slice(0,3).forEach(c=>c.click());
 if(what==='menu'){const b=[...d.querySelectorAll('.dv-r')].find(r=>r.textContent.includes('إعادة إرسال'));b?.querySelector('.dv-menu').showPopover();}
}
for(const [id,title,text,frames] of D.sections){
 nav.insertAdjacentHTML('beforeend',`<a href="#${id}">${title}</a>`);
 const s=m.appendChild(document.createElement('section'));s.id=id;s.innerHTML=`<h2>${title}</h2><p>${text}</p>`;
 const phones=id==='phone'?s.appendChild(Object.assign(document.createElement('div'),{className:'phones'})):null;
 for(const [page,device,caption,what] of frames){
  const fig=(phones||s).appendChild(document.createElement('figure'));
  fig.innerHTML=`<figcaption>${caption}</figcaption><div class="scroll"></div>`;
  const f=document.createElement('iframe');f.className=device;f.title=caption;f.loading=what?'eager':'lazy';
  f.onload=()=>setTimeout(()=>act(f,what),600);f.srcdoc=D.pages[page];fig.lastElementChild.appendChild(f);
 }
}
</script></body></html>
""")
print(out, out.stat().st_size)
