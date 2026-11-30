(() => {
  const targetClass = 'السنة الثالثة · أ';
  const substitute = 'سمية عمار';
  const roster = [
    {id:'layla', name:'ليلى بن عمر', className:targetClass, guardian:'نادية بن عمر', phone:'050 000 0101', initials:'لب'},
    {id:'malak', name:'ملاك زروقي', className:targetClass, guardian:'سعاد زروقي', phone:'050 000 0102', initials:'مز'},
    {id:'youssef', name:'يوسف منصوري', className:targetClass, guardian:'كريم منصوري', phone:'050 000 0103', initials:'يم'},
    {id:'salma', name:'سلمى مراد', className:targetClass, guardian:'هدى مراد', phone:'050 000 0104', initials:'سم'},
    {id:'amine', name:'أمين حمدان', className:targetClass, guardian:'رامي حمدان', phone:'050 000 0105', initials:'أح'},
    {id:'adam', name:'آدم بن عمر', className:'السنة الأولى · ب', guardian:'نادية بن عمر', phone:'050 000 0101', initials:'آب'}
  ];
  window.demoRoster = roster;
  const staff = [
    {name:'مريم بلقاسم', className:'اللغة العربية', phone:'050 000 0201', initials:'مب', status:'غائبة اليوم'},
    {name:substitute, className:'اللغة العربية', phone:'050 000 0202', initials:'سع', status:'متاحة'},
    {name:'نجيب حمدي', className:'الرياضيات', phone:'050 000 0203', initials:'نح', status:'متاح'},
    {name:'هالة الشريف', className:'النشاط العلمي', phone:'050 000 0204', initials:'ها', status:'متاحة'}
  ];
  const slots = [
    {time:'08:30', title:'الرياضيات', teacher:'نجيب حمدي', room:'القاعة ٢', tag:'انتهت'},
    {time:'10:00', title:'اللغة العربية', teacher:'مريم بلقاسم', room:'القاعة ٢', tag:''},
    {time:'11:30', title:'النشاط العلمي', teacher:'هالة الشريف', room:'مختبر العلوم', tag:'مجدولة'},
    {time:'13:30', title:'التربية الفنية', teacher:'مريم بن صالح', room:'قاعة الأنشطة', tag:'مجدولة'}
  ];
  const statuses = ['حاضر','متأخر','غائب'];
  const classRoster = roster.filter(p => p.className === targetClass);
  let peopleView = 'pupils';
  let focusedRecord = '';
  let draft = null;
  const get = () => window.demo;
  const esc = value => get().escape(String(value ?? ''));
  const icon = (name, size) => get().icon(name, size);
  const btn = (label, action, style = 'primary') => `<button class="ops-btn ops-btn--${style}" data-ops="${action}">${label}</button>`;
  const pill = (label, kind = 'neutral') => `<span class="ops-pill ops-pill--${kind}">${label}</span>`;
  const datetime = value => `<bdi class="ops-time">${value}</bdi>`;
  const header = (label, title, description, tools = '') => `<header class="ops-header"><div><span class="ops-kicker">${label}</span><h1>${title}</h1><p>${description}</p></div>${tools}</header>`;
  const heading = (title, description = '', extra = '') => `<div class="ops-card-head"><div><h2>${title}</h2>${description ? `<p>${description}</p>` : ''}</div>${extra}</div>`;
  const weekdays = 'الاثنين، ٣٠ نوفمبر ٢٠٢٦';
  const count = n => n.toLocaleString('ar-EG');
  const cover = () => get().state.cover;
  const attendance = () => get().state.attendance;
  const isTeacher = () => ['teacher','معلم','المعلم'].includes(get().state.role);
  const summary = () => Object.fromEntries(statuses.map(s => [s, classRoster.filter(p => attendance()?.[p.id] === s).length]));

  const illustration = `<div class="ops-illustration" aria-hidden="true">
    <div class="ops-orbit ops-orbit-a"></div><div class="ops-orbit ops-orbit-b"></div><div class="ops-sun"></div>
    <div class="ops-steps"></div><div class="ops-building ops-building--left"></div><div class="ops-building ops-building--right"></div>
    <div class="ops-building ops-building--main"><div class="ops-door"><i></i><i></i><i></i></div></div>
    <div class="ops-window ops-window--left"></div><div class="ops-window ops-window--right"></div>
    <div class="ops-spark ops-spark--a">✦</div><div class="ops-spark ops-spark--b">✦</div><div class="ops-spark ops-spark--c">✧</div>
  </div>`;
  const timetable = (all = false) => `<div class="ops-timeline">
    ${slots.slice(0, all ? 4 : 3).map((slot, i) => {
      const handoff = i === 1;
      const state = handoff ? cover() ? pill('تمت التغطية','good') : pill('تحتاج تغطية','warm') : pill(slot.tag);
      return `<div class="ops-slot ${handoff ? 'ops-slot--focus' : ''}">${datetime(slot.time)}<div><strong>${slot.title}</strong><small>${slot.room} <span>·</span> ${handoff && cover() ? esc(cover()) : slot.teacher}</small></div>${state}</div>`;
    }).join('')}
  </div>`;
  const coverCard = () => `<section class="ops-card ops-cover">
    ${heading('تغطية الحصة', weekdays, cover() ? pill('معتمدة','good') : pill('طلب مفتوح','warm'))}
    <div class="ops-cover-topic"><div class="ops-icon-tile">${icon('calendar',20)}</div><div><strong>اللغة العربية</strong><small>${targetClass} <span>·</span> القاعة ٢ <span>·</span> ${datetime('10:00')}</small></div></div>
    <dl class="ops-keyvalues"><div><dt>المعلّمة الغائبة</dt><dd>مريم بلقاسم</dd></div><div><dt>${cover() ? 'المعلّمة البديلة' : 'البديلة المقترحة'}</dt><dd>${esc(cover() || substitute)}</dd></div></dl>
    ${cover() ? `<p class="ops-notice">${icon('check',18)} ${esc(cover())} مكلّفة بهذه الحصة.</p>${btn('فتح سجل الحضور','go:attendance','outline')}` : isTeacher() ? '<p class="ops-notice">بانتظار اعتماد التغطية من الإدارة.</p>' : btn('اعتماد تغطية سمية عمار','approve')}
  </section>`;
  const today = () => {
    const stats = summary();
    const marked = attendance();
    const covered = cover();
    return `<div class="ops-page">
      <section class="ops-hero">
        <div class="ops-hero-copy"><span class="ops-kicker">${weekdays}</span><h1>${isTeacher() ? 'يومي في مدرسة السدر' : 'اليوم في مدرسة السدر'}</h1><p>${covered ? marked ? 'اعتُمدت تغطية حصة اللغة العربية، وحُفظ سجل حضور الصف.' : 'اعتُمدت تغطية حصة اللغة العربية. سجل حضور الصف جاهز للتعبئة.' : 'غياب معلّمة اللغة العربية يتطلّب ترتيب بديلة لحصة العاشرة.'}</p>
        ${btn(covered ? 'فتح سجل الحضور' : 'مراجعة تغطية الحصة', covered ? 'go:attendance' : 'go:schedule')}</div>${illustration}
      </section>
      <section class="ops-stats" aria-label="ملخص اليوم">
        <div class="ops-card ops-stat"><span class="ops-icon-tile ops-icon-tile--warm">${icon('calendar',19)}</span><div><span>تغطيات مفتوحة</span><strong>${covered ? '٠' : '١'}</strong><small>${covered ? 'اعتُمدت تغطية اللغة العربية' : 'اللغة العربية · ١٠:٠٠'}</small></div></div>
        <div class="ops-card ops-stat"><span class="ops-icon-tile">${icon('check',19)}</span><div><span>حضور الصف</span><strong>${marked ? `${count(stats['حاضر'] + stats['متأخر'])} من ${count(classRoster.length)}` : 'قيد الانتظار'}</strong><small>${targetClass}</small></div></div>
        <div class="ops-card ops-stat"><span class="ops-icon-tile ops-icon-tile--blue">${icon('users',19)}</span><div><span>تلاميذ الصف</span><strong>${count(classRoster.length)}</strong><small>كشف الحصة التجريبي</small></div></div>
      </section>
      <div class="ops-grid">
        <section class="ops-card">${heading('الحصص اليوم', targetClass, btn('عرض الجدول','go:schedule','quiet'))}${timetable()}</section>
        <section class="ops-card">${heading('متابعة اليوم')}<div class="ops-feed">
          <button data-ops="go:schedule"><span class="ops-icon-tile ops-icon-tile--warm">${icon('calendar',18)}</span><span><strong>${covered ? 'اعتُمدت تغطية الحصة' : 'تغطية حصة اللغة العربية'}</strong><small>${covered ? esc(cover()) : 'مريم بلقاسم · قاعة ٢'}</small></span></button>
          <button data-ops="go:attendance"><span class="ops-icon-tile">${icon('check',18)}</span><span><strong>${marked ? 'تم إرسال الحضور' : 'سجل حضور حصة العاشرة'}</strong><small>${marked ? `${count(stats['غائب'])} غياب · ${count(stats['متأخر'])} تأخر` : targetClass}</small></span></button>
          ${!isTeacher() ? `<button data-ops="go:people"><span class="ops-icon-tile ops-icon-tile--blue">${icon('users',18)}</span><span><strong>سجلات المدرسة</strong><small>التلاميذ وأولياء الأمور والموظفون</small></span></button>` : ''}
        </div></section>
      </div>
    </div>`;
  };
  const schedule = () => `<div class="ops-page">
    ${header('تنظيم اليوم','جدول الحصص','حصص اليوم وتكليف المعلّمين بالتغطية.',pill(weekdays))}
    <div class="ops-grid">
      <section class="ops-card">${heading('حصص الاثنين', targetClass)}${timetable(true)}</section>
      ${coverCard()}
    </div>
  </div>`;
  const attendanceScreen = () => {
    const saved = attendance();
    const readOnly = !cover() || (saved && draft === null);
    const stats = summary();
    return `<div class="ops-page">
      ${header('المتابعة الصفية','سجل الحضور','حضور حصة اللغة العربية في الساعة ١٠:٠٠.',pill(weekdays))}
      <section class="ops-card ops-attendance">
        ${heading(targetClass, cover() ? `القاعة ٢ · ${esc(cover())}` : 'القاعة ٢ · مريم بلقاسم', saved && !draft ? pill('أُرسل السجل','good') : pill(cover() ? 'جاهز للتعبئة' : 'بانتظار التغطية', cover() ? 'neutral' : 'warm'))}
        ${!cover() ? `<p class="ops-notice">${icon('calendar',18)} يمكن تسجيل الحضور بعد اعتماد تغطية الحصة.</p>` : saved && !draft ? `<p class="ops-notice">${icon('check',18)} ${count(stats['حاضر'])} حاضر · ${count(stats['متأخر'])} متأخر · ${count(stats['غائب'])} غائب</p>` : `<div class="ops-attendance-tools">${btn('تحديد الجميع حاضر','all-present','outline')}</div>`}
        <div class="ops-records">
          ${classRoster.map((p, i) => `<div class="ops-record"><div class="ops-person"><span class="ops-avatar ops-avatar--${i % 3}">${p.initials}</span><strong>${p.name}</strong></div><div class="ops-statuses" aria-label="حضور ${p.name}">${statuses.map((s, k) => {
            const selected = (draft ?? saved)?.[p.id] === s;
            return `<button data-ops="mark:${p.id}:${s}" class="ops-status ops-status--${k}" aria-pressed="${Boolean(selected)}" ${readOnly ? 'disabled' : ''}>${s}</button>`;
          }).join('')}</div></div>`).join('')}
        </div>
        <div class="ops-card-actions">
          ${!cover() ? btn('مراجعة تغطية الحصة','go:schedule','outline') : saved && !draft ? btn('تعديل الحضور','edit-attendance','outline') : btn('إرسال الحضور','submit-attendance')}
        </div>
      </section>
    </div>`;
  };
  const peopleList = () => {
    const pupils = peopleView === 'pupils';
    return (pupils ? roster : staff).map((p, i) => `<div class="ops-record" data-ops-record data-value="${esc(p.name + ' ' + p.className + ' ' + (p.guardian || ''))}">
      <button class="ops-person ops-person--link" data-ops="person:${pupils ? p.id : i}"><span class="ops-avatar ops-avatar--${i % 3}">${p.initials}</span><span><strong>${p.name}</strong><small>${p.className}</small></span></button>
      ${pupils ? `<span class="ops-guardian">${p.guardian}</span>` : pill(p.status, p.status === 'غائبة اليوم' ? 'warm' : 'good')}
      ${btn('عرض السجل',`person:${pupils ? p.id : i}`,'quiet')}
    </div>`).join('');
  };
  const detail = () => {
    if (!focusedRecord) return '';
    const p = peopleView === 'pupils' ? roster.find(x => x.id === focusedRecord) : staff[Number(focusedRecord)];
    if (!p) return '';
    const sibling = p.guardian && roster.find(other => other.id !== p.id && other.guardian === p.guardian);
    return `<dialog open class="ops-dialog" aria-modal="true" aria-label="${p.name}"><section class="ops-card">
      ${heading(p.name,p.className,btn('إغلاق','close-person','quiet'))}
      <dl class="ops-keyvalues">
        ${p.guardian ? `<div><dt>ولي الأمر</dt><dd>${p.guardian}</dd></div>` : `<div><dt>الحالة</dt><dd>${p.status}</dd></div>`}
        <div><dt>${p.guardian ? 'هاتف ولي الأمر' : 'الهاتف الوظيفي'}</dt><dd><bdi>${p.phone}</bdi></dd></div>
        ${sibling ? `<div><dt>الأخ أو الأخت</dt><dd>${btn(sibling.name,`person:${sibling.id}`,'quiet')}</dd></div>` : ''}
      </dl>
      ${btn('محاكاة الاتصال','mock-phone','outline')}
      <p class="ops-notice" data-ops-phone hidden role="status"></p>
    </section></dialog>`;
  };
  const people = () => `<div class="ops-page">
    ${header('دليل المدرسة','سجلات المدرسة','بيانات التلاميذ وأولياء الأمور وفريق المدرسة.')}
    <section class="ops-card">
      <div class="ops-people-tools"><div class="ops-tabs" aria-label="نوع السجل">
        ${btn('التلاميذ','tab:pupils',peopleView === 'pupils' ? 'primary' : 'quiet')}${btn('الموظفون','tab:staff',peopleView === 'staff' ? 'primary' : 'quiet')}
      </div><label class="ops-search">${icon('search',18)}<input data-ops-search type="search" placeholder="ابحث عن اسم أو صف" aria-label="ابحث عن اسم أو صف"></label></div>
      <div class="ops-records">${peopleList()}<p hidden class="ops-empty" data-ops-empty>لا توجد سجلات تطابق البحث.</p></div>
    </section>
    ${detail()}
  </div>`;

  window.opsScreen = page => ({today, schedule, attendance:attendanceScreen, people})[page]?.() || '';

  document.addEventListener('input', event => {
    if (!event.target.matches('[data-ops-search]')) return;
    const query = event.target.value.trim().toLowerCase().replace(/[إأآ]/g, 'ا');
    let visible = 0;
    document.querySelectorAll('[data-ops-record]').forEach(record => {
      record.hidden = !record.dataset.value.toLowerCase().replace(/[إأآ]/g, 'ا').includes(query);
      visible += Number(!record.hidden);
    });
    document.querySelector('[data-ops-empty]').hidden = visible !== 0;
  });

  document.addEventListener('click', event => {
    const control = event.target.closest('[data-ops]');
    if (!control) return;
    const [action, argument, status] = control.dataset.ops.split(':');
    const demo = get();
    switch (action) {
      case 'go':
        focusedRecord = '';
        demo.go(argument);
        return;
      case 'approve':
        if (cover() || isTeacher()) return;
        demo.state.cover = substitute;
        demo.save();
        demo.toast('اعتُمدت تغطية حصة اللغة العربية');
        break;
      case 'mark':
        if (!cover()) return;
        draft = {...(draft ?? attendance()), [argument]:status};
        break;
      case 'all-present':
        if (!cover()) return;
        draft = Object.fromEntries(classRoster.map(p => [p.id, 'حاضر']));
        break;
      case 'submit-attendance':
        if (!cover()) return;
        if (classRoster.some(p => !draft?.[p.id])) {
          demo.toast('حدّد حالة الحضور لكل تلميذ');
          return;
        }
        demo.state.attendance = {...draft};
        draft = null;
        demo.save();
        demo.toast('تم إرسال سجل حضور الحصة');
        break;
      case 'edit-attendance':
        draft = {...attendance()};
        break;
      case 'tab':
        peopleView = argument;
        focusedRecord = '';
        break;
      case 'person':
        focusedRecord = argument;
        break;
      case 'close-person':
        focusedRecord = '';
        break;
      case 'mock-phone':
        const phoneStatus = document.querySelector('[data-ops-phone]');
        phoneStatus.hidden = false;
        phoneStatus.textContent = 'تمت محاكاة الاتصال. لم تُجرَ مكالمة.';
        return;
      default:
        return;
    }
    demo.render();
    if (action === 'person') document.querySelector('.ops-dialog button')?.focus();
    if (action === 'mark') document.querySelector(`[data-ops="mark:${argument}:${status}"]`)?.focus();
  });

  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && document.querySelector('.ops-dialog')) {
      focusedRecord = '';
      get().render();
    }
  });
})();
