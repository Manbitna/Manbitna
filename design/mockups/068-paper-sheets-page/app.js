const ic=(n,s="icon-md")=>`<svg class="icon ${s}" aria-hidden="true"${/arrow|chevron-(left|right)/.test(n)?' data-mirror="true"':""}><use href="#i-${n}"/></svg>`;
const act=(icon,label)=>`<a class="hdr-btn header-action">${ic(icon)}<span class="header-action-label">${label}</span></a>`;
const hero=(title,actions="",back=true)=>`<header class="page-header band lattice hero-responsive">${back?`<a class="hdr-btn">${ic("arrow-left","icon-lg")}</a>`:""}<div class="page-titles band-titles"><h1 class="page-title t-title">${title}</h1></div><div class="page-actions band-actions">${actions}</div></header>`;
const pageHero=hero("المتابعة الورقية",act("printer","طباعة الأسبوع")+act("circle-check","استلام الأوراق")+act("plus","إدخال ورقة")+`<a class="hdr-btn" title="عبارات نهاية الفصل">${ic("settings","icon-lg")}</a>`);
const tabs=i=>`<div class="p-tabs">${["الأوراق","المعلّمون على الورق"].map((t,k)=>`<span${k===i?' aria-current="page"':""}>${t}</span>`).join("")}</div>`;
const chip=(kind,label)=>`<span class="chip" data-kind="${kind}"><span>${label}</span></span>`;
const table=(head,rows)=>`<table class="p"><thead><tr>${head}</tr></thead><tbody>${rows}</tbody></table>`;
const sheets=()=>{const rows=[["0003","خالد بن صالح","العربية للمبتدئين","حضور","27 – 31 ديسمبر",chip("late","لم تُعد")],["0002","أمينة بوزيد","الأولى أ","تلاوة","27 – 31 ديسمبر",chip("present","عادت · للإدخال")],["0001","أمينة بوزيد","الأولى أ","حضور","27 – 31 ديسمبر",chip("unmarked","بقي يوم الثلاثاء")]]
.map(r=>`<tr><td><b>${r[0]}</b></td><td>${r[1]}</td><td class="opt">${r[2]}</td><td class="opt">${r[3]}</td><td class="opt">${r[4]}</td><td>${r[5]}</td></tr>`).join("");
return `<div class="p-card"><div class="p-bar"><div class="p-chips"><span aria-pressed="true">للإدخال 3</span><span>لم تُعد 1</span><span>غير مطبوعة 2</span><span>مُدخلة</span></div><span class="p-field p-search">${ic("search")}رقم أو معلّم أو مجموعة</span></div>${table(`<th>الرقم</th><th>المعلّم</th><th class="opt">المجموعة</th><th class="opt">النوع</th><th class="opt">الأسبوع</th><th>الحالة</th>`,rows)}</div>`};
const teachers=()=>{const way=p=>`<span class="p-field">${p?"على الورق":"على التطبيق"}${ic("chevron-down")}</span>`;
const rows=[["أمينة بوزيد","الأولى أ · الثانية أ",1],["خالد بن صالح","العربية للمبتدئين",1],["رشيد زيتوني","الأولى ب",0],["سعاد مرابط","الثانية أ",0]]
.map(r=>`<tr><td><b>${r[0]}</b></td><td class="opt">${r[1]}</td><td>${way(r[2])}</td><td class="p-end">${r[2]?`<span class="icon-btn" title="طباعة أوراق الأسبوع">${ic("printer")}</span>`:""}</td></tr>`).join("");
return `<div class="p-card">${table(`<th>المعلّم</th><th class="opt">المجموعات</th><th>طريقة العمل</th><th></th>`,rows)}</div>`};
const opt=(on,title,hint,pages)=>`<div class="p-opt"><span class="p-box"${on?" data-on":""}>${on?ic("check","icon-sm"):""}</span><span><b>${title}</b><small>${hint}</small></span><small>${pages}</small></div>`;
const printDialog=`<div class="p-scrim"><div class="p-dialog"><h2 class="t-title">طباعة أوراق الأسبوع</h2>
<div><div class="p-label">الأسبوع · <bdi data-range>27 – 31 ديسمبر</bdi></div><div class="of-week-nav p-week"><button type="button" class="of-week-btn" data-step="-1">${ic("arrow-left","icon-sm")}الأسبوع السابق</button><button type="button" class="of-week-btn" data-step="0" aria-current="true">هذا الأسبوع</button><button type="button" class="of-week-btn" data-step="1">الأسبوع التالي${ic("arrow-right","icon-sm")}</button></div></div>
<div><div class="p-label">المعلّمون</div><div class="p-who"><span aria-pressed="true">${ic("check","icon-sm")}أمينة بوزيد</span><span aria-pressed="true">${ic("check","icon-sm")}خالد بن صالح</span></div></div>
<div><div class="p-label">ما يُطبع</div><div class="p-opts">
${opt(1,"الحضور والبرنامج","برنامج الأسبوع وورقة الحضور","5 صفحات")}
${opt(1,"الحفظ","الأولى أ · العربية للمبتدئين — تغيير","3 صفحات")}
${opt(1,"قسائم السلوك وطلب إلى الإدارة","تُكتب باليد","2 صفحتان")}
${opt(0,"التمارين","","")}${opt(0,"نهاية الفصل","","")}${opt(0,"أوقات التوفّر","","")}</div></div>
<div class="p-actions"><button class="btn" data-variant="primary">${ic("printer")}<span class="btn-label">طباعة</span></button><button class="btn" data-variant="secondary">إلغاء</button><span class="p-count">10 صفحات</span></div></div></div>`;
const checkHero=hero("استلام الأوراق",act("camera","الكاميرا")+`<a class="hdr-btn" title="اختيار صورة">${ic("upload","icon-lg")}</a><a class="hdr-btn" title="إدخال الرقم يدويًا">${ic("pencil","icon-lg")}</a>`)
.replace("band lattice","band lattice p-progressed").replace("</h1>",'</h1><p class="p-sub">عادت 1 من 3</p>')
.replace("</header>",'<i class="p-line" role="progressbar" aria-valuenow="1" aria-valuemax="3" aria-label="عادت 1 من 3"></i></header>');
const checkin=checkHero+`<div class="p-card">${table(`<th>الرقم</th><th>المعلّم</th><th class="opt">المجموعة</th><th>الحالة</th><th></th>`,
`<tr><td><b>0003</b></td><td>خالد بن صالح</td><td class="opt">العربية للمبتدئين</td><td>${chip("late","منتظرة")}</td><td></td></tr><tr><td><b>0001</b></td><td>أمينة بوزيد</td><td class="opt">الأولى أ</td><td>${chip("late","منتظرة")}</td><td></td></tr><tr><td><b>0002</b></td><td>أمينة بوزيد</td><td class="opt">الأولى أ</td><td>${chip("present","عادت")}</td><td class="p-end"><button class="btn" data-variant="secondary">تراجع</button></td></tr>`)}</div>`;
const empty=pageHero.replace(/<div class="page-actions.*<\/div><\/header>/,"</header>")+`<div class="p-card p-empty">${ic("printer","icon-lg")}<h2 class="t-heading">لا أحد يعمل على الورق</h2><p>اختر من يعمل على الورق ثم اطبع أوراق الأسبوع.</p><button class="btn" data-variant="primary">اختيار المعلّمين</button></div>`;
const SCREENS={sheets:pageHero+tabs(0)+sheets(),print:pageHero+tabs(0)+sheets()+printDialog,teachers:pageHero+tabs(1)+teachers(),checkin,empty};
for(const f of document.querySelectorAll("iframe[data-screen]")){
  let head=SHELL[0].replace(/ aria-current="page"/g,"");
  if(f.dataset.theme) head=head.replace('data-theme="light"',`data-theme="${f.dataset.theme}"`);
  f.onload=()=>{let w=0;const d=f.contentDocument;d.querySelectorAll("[data-step]").forEach(b=>b.onclick=()=>{
    w=+b.dataset.step?w+ +b.dataset.step:0;
    const day=n=>new Date(2026,11,27+7*w+n),fmt=o=>new Intl.DateTimeFormat("ar-DZ",o);
    const a=day(0),z=day(4);
    d.querySelector("[data-range]").textContent=fmt({day:"numeric",...(a.getMonth()!==z.getMonth()&&{month:"long"})}).format(a)+" – "+fmt({day:"numeric",month:"long"}).format(z);
    d.querySelector('[data-step="0"]').toggleAttribute("aria-current",!w);
    if(!w)d.querySelector('[data-step="0"]').setAttribute("aria-current","true");
  })};
  f.srcdoc=head+SCREENS[f.dataset.screen]+SHELL[1];
}
