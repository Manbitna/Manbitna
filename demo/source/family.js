(() => {
  const classes = [
    { id: 'grade3', name: 'السنة الثالثة · أ', pupil: 'ليلى بن عمر' },
    { id: 'grade1', name: 'السنة الأولى · ب', pupil: 'آدم بن عمر' }
  ];
  const initialTitle = 'تغيير قاعة حصة الرياضيات غدًا';
  const initialMessage = 'أولياء الأمور الكرام، ستُقام حصة الرياضيات للسنة الثالثة أ يوم الثلاثاء ١ ديسمبر في القاعة ٣. يبقى توقيت الحصة كما هو.';
  const starterDraft = () => ({ selected: ['grade3'], title: initialTitle, message: initialMessage, wantsAck: true });
  let draft = starterDraft();
  let parentSection = 'home';
  let noticeOpen = false;
  let replyDraft = '';
  let staffSection = 'compose';

  const ui = () => window.demo;
  const e = (value) => ui().escape(String(value ?? ''));
  const ic = (name, size) => ui().icon(name, size);
  const date = 'الاثنين، ٣٠ نوفمبر ٢٠٢٦';
  const currency = (amount) => new Intl.NumberFormat('ar-DZ-u-nu-arab').format(amount) + ' د.ج';
  const allowed = () => ui().state.role === 'teacher' ? classes.slice(0, 1) : classes;
  const selected = () => allowed().filter((group) => draft.selected.includes(group.id));
  const noticeTitle = () => ui().state.notice?.title || initialTitle;
  const noticeBody = () => ui().state.notice?.message || ui().state.notice?.body || initialMessage;
  const noticeGroups = () => classes.filter((group) => (ui().state.notice?.classes || ['grade3']).includes(group.id));
  const hasNotice = () => Boolean(ui().state.notice);
  const noNotice = () => 'ستظهر هنا رسائل المدرسة الموجّهة إلى أسرتك.';
  const pill = (text, kind = '') => `<span class="fam-pill ${kind}">${e(text)}</span>`;

  function inbox() {
    const groups = selected();
    return `
      <section class="fam-view" dir="rtl">
        <header class="fam-heading"><div><p class="fam-kicker">التواصل المدرسي</p><h1>صندوق المراسلات</h1><p>أرسل تنبيهًا للأسر وتابع تأكيدات الاطّلاع والردود.</p></div>${pill('وضع العرض', 'fam-muted-pill')}</header>
        <nav class="fam-tabs" aria-label="المراسلات">
          <button class="${staffSection === 'compose' ? 'fam-selected' : ''}" onclick="familyAction('staff','compose')">إنشاء تنبيه</button>
          <button class="${staffSection === 'sent' ? 'fam-selected' : ''}" onclick="familyAction('staff','sent')">المرسلة ${hasNotice() ? pill('١') : ''}</button>
        </nav>
        ${staffSection === 'sent' ? sent() : `<div class="fam-split">
          <form class="fam-card fam-form" onsubmit="event.preventDefault();familyAction('send')">
            <div class="fam-card-head"><span class="fam-icon">${ic('mail',22)}</span><div><h2>تنبيه جديد</h2><p>يظهر في تطبيق وليّ الأمر.</p></div></div>
            <fieldset class="fam-fieldset"><legend>الأقسام المستهدفة</legend><div class="fam-choice-list">
              ${allowed().map((group) => `<label class="fam-choice"><input type="checkbox" ${draft.selected.includes(group.id) ? 'checked' : ''} onchange="familyAction('class','${group.id}')"><span>${group.name}</span></label>`).join('')}
            </div></fieldset>
            <label class="fam-field">عنوان التنبيه<input required maxlength="100" value="${e(draft.title)}" oninput="familyAction('title',this.value)"></label>
            <label class="fam-field">نص الرسالة<textarea required rows="5" maxlength="1000" oninput="familyAction('message',this.value)">${e(draft.message)}</textarea></label>
            <label class="fam-choice fam-toggle"><input type="checkbox" ${draft.wantsAck ? 'checked' : ''} onchange="familyAction('wantsAck')"><span><strong>طلب تأكيد الاطّلاع</strong><small>يظهر زر التأكيد عند فتح التنبيه.</small></span></label>
            <div class="fam-form-footer"><button class="fam-button" type="submit">إرسال تنبيه تجريبي ${ic('send',17)}</button><small>محاكاة فقط. لا تُرسل إشعارات فعلية.</small></div>
          </form>
          <aside class="fam-card fam-audience">
            <div class="fam-card-head"><span class="fam-icon">${ic('users',22)}</span><div><h2>معاينة المستلمين</h2><p>يُحتسب وليّ الأمر مرة واحدة.</p></div></div>
            <div class="fam-metrics"><div><strong>${groups.length ? '١' : '٠'}</strong><small>وليّ أمر</small></div><div><strong>${['٠', '١', '٢'][groups.length]}</strong><small>تلميذ</small></div></div>
            ${groups.length ? `<div class="fam-person"><span class="fam-avatar">ب</span><div><strong>أسرة بن عمر</strong><small>${groups.map((group) => group.pupil).join('، ')}</small></div></div>` : '<p class="fam-empty">اختر قسمًا لمعاينة الأسر المستلمة.</p>'}
          </aside>
        </div>`}
      </section>`;
  }

  function sent() {
    const { state } = ui();
    if (!hasNotice()) return '<div class="fam-card fam-empty">ستجد هنا التنبيهات بعد إرسالها في العرض.</div>';
    return `<div class="fam-split"><article class="fam-card">
      <div class="fam-card-head"><span class="fam-icon">${ic('mail',22)}</span><div><h2>${e(noticeTitle())}</h2><p>${date} · ${noticeGroups().map((group) => group.name).join('، ')}</p></div></div>
      <p class="fam-message">${e(noticeBody())}</p>
      <div class="fam-tags">${pill('إرسال تجريبي')}${state.notice?.wantsAck === false ? '' : pill(state.ack ? 'أكّدت الأسرة الاطّلاع' : 'بانتظار تأكيد الاطّلاع', state.ack ? 'fam-success' : 'fam-muted-pill')}</div>
    </article><aside class="fam-card">
      <div class="fam-card-head"><span class="fam-icon">${ic('message-circle',22)}</span><div><h2>ردود خاصة</h2><p>أسرة بن عمر</p></div></div>
      ${state.reply ? `<blockquote class="fam-reply">${e(state.reply)}</blockquote>` : '<p class="fam-empty">لم يصل ردّ بعد.</p>'}
    </aside></div>`;
  }

  function notification() {
    const { state } = ui();
    if (!hasNotice()) return `<div class="fam-app-empty">${ic('bell',25)}<p>${noNotice()}</p></div>`;
    if (!noticeOpen) return `<button class="fam-app-notice" onclick="familyAction('open')">
      <span class="fam-icon">${ic('bell',19)}</span><span><small>المدرسة · اليوم</small><strong>${e(noticeTitle())}</strong></span><span class="fam-arrow">‹</span>
    </button>`;
    return `<article class="fam-app-detail">
      <button class="fam-link" onclick="familyAction('close')">العودة إلى الرسائل</button>
      <h3>${e(noticeTitle())}</h3><small>${noticeGroups().map((group) => group.name).join('، ')}</small><p class="fam-message">${e(noticeBody())}</p>
      ${state.notice?.wantsAck === false ? '' : state.ack ? pill('تم تأكيد الاطّلاع', 'fam-success') : '<button class="fam-button" onclick="familyAction(\'ack\')">تأكيد الاطّلاع</button>'}
      <form class="fam-app-reply" onsubmit="event.preventDefault();familyAction('reply')">
        ${state.reply ? `<small>ردّك الخاص إلى المدرسة</small><blockquote class="fam-reply">${e(state.reply)}</blockquote>` : `<label class="fam-field">ردّ خاص<textarea required maxlength="600" rows="2" placeholder="اكتب ردّك للمدرسة" oninput="familyAction('replyDraft',this.value)">${e(replyDraft)}</textarea></label><button class="fam-button fam-secondary" type="submit">إرسال الرد</button>`}
      </form>
    </article>`;
  }

  function attendanceCards() {
    const { attendance } = ui().state;
    return classes.map((group, index) => {
      const attendanceStatus = attendance?.[index === 0 ? 'layla' : 'adam'];
      return `<div class="fam-person"><span class="fam-avatar ${index ? 'fam-alt-avatar' : ''}">${index ? 'آ' : 'ل'}</span><div><strong>${group.pupil}</strong><small>${group.name}</small></div>${pill(typeof attendanceStatus === 'string' ? attendanceStatus : 'قيد التحديث', 'fam-muted-pill')}</div>`;
    }).join('');
  }

  function parent() {
    const { state } = ui();
    const balance = Math.max(0, 6000 - (Number(state.payment) || 0));
    const sections = [['home', 'home', 'الرئيسية'], ['messages', 'bell', 'التنبيهات'], ['children', 'users', 'أبنائي']];
    const inMessages = parentSection === 'messages' || noticeOpen;
    return `<section class="fam-view" dir="rtl">
      <header class="fam-heading"><div><p class="fam-kicker">تطبيق الأسرة</p><h1>واجهة وليّ الأمر</h1><p>رسائل المدرسة وحضور الأبناء والرصيد العائلي في مكان واحد.</p></div>${pill('أسرة بن عمر', 'fam-muted-pill')}</header>
      <div class="fam-parent-grid">
        <div class="fam-phone" aria-label="تطبيق وليّ الأمر">
          <div class="fam-phone-top"><span>٩:٤١</span><span>◉ ◔</span></div>
          <header class="fam-app-header"><span class="fam-icon">${ic('school',20)}</span><div><strong>مدرسة السدر</strong><small>حساب وليّ الأمر</small></div><button aria-label="التنبيهات" onclick="familyAction('parent','messages')">${ic('bell',20)}${hasNotice() && !state.notice.read ? '<i></i>' : ''}</button></header>
          <div class="fam-app-main">
            ${inMessages ? `<h2>التنبيهات</h2>${notification()}` : parentSection === 'children' ? `<h2>أبنائي</h2><p>${date}</p><div class="fam-app-block">${attendanceCards()}</div>` : `<span class="fam-app-date">${date}</span><h2>مرحبًا، أسرة بن عمر</h2><div class="fam-app-label"><strong>آخر التنبيهات</strong><button class="fam-link" onclick="familyAction('parent','messages')">عرض الكل</button></div>${notification()}<div class="fam-app-label"><strong>الأبناء</strong></div><div class="fam-app-block">${attendanceCards()}</div><div class="fam-app-balance"><small>الرصيد المستحق</small><strong>${currency(balance)}</strong></div>`}
          </div>
          <nav class="fam-app-nav" aria-label="تنقّل التطبيق">${sections.map(([page, icon, label]) => `<button class="${(inMessages ? 'messages' : parentSection) === page ? 'fam-selected' : ''}" onclick="familyAction('parent','${page}')">${ic(icon,20)}<span>${label}</span></button>`).join('')}</nav>
        </div>
        <aside class="fam-parent-side">
          <div class="fam-card">
            <div class="fam-card-head"><span class="fam-icon">${ic('bell',22)}</span><div><h2>التنبيه الوارد</h2><p>معاينة إشعار الهاتف</p></div></div>
            ${hasNotice() ? `<button class="fam-app-notice" onclick="familyAction('open')"><span class="fam-icon">${ic('school',18)}</span><span><small>مدرسة السدر · الآن</small><strong>${e(noticeTitle())}</strong></span><span class="fam-arrow">‹</span></button><div class="fam-tags">${pill('إشعار تجريبي')}${state.ack ? pill('تم الاطّلاع', 'fam-success') : ''}${state.reply ? pill('تم إرسال الرد', 'fam-success') : ''}</div>` : '<p class="fam-empty">يظهر التنبيه هنا بعد إرساله من المراسلات.</p>'}
          </div>
          <div class="fam-card">
            <div class="fam-card-head"><span class="fam-icon">${ic('users',22)}</span><div><h2>ملخص الأسرة</h2><p>${date}</p></div></div>
            ${attendanceCards()}
            <div class="fam-balance"><span>الرصيد المستحق</span><strong>${currency(balance)}</strong></div>
          </div>
        </aside>
      </div>
    </section>`;
  }

  function student() {
    const getsNotice = hasNotice() && noticeTitle() === initialTitle && noticeBody() === initialMessage
      && noticeGroups().some((group) => group.id === 'grade3');
    return `<section class="fam-view" dir="rtl">
      <header class="fam-heading"><div><p class="fam-kicker">بوابة التلميذ</p><h1>مرحبًا، ليلى</h1><p>السنة الثالثة · أ · ${date}</p></div><span class="fam-avatar fam-large-avatar">ل</span></header>
      <div class="fam-split">
        <article class="fam-card">
          <div class="fam-card-head"><span class="fam-icon">${ic('calendar',22)}</span><div><h2>حصص اليوم</h2><p>الاثنين، ٣٠ نوفمبر</p></div></div>
          <div class="fam-lesson"><strong>الرياضيات</strong><span>٠٨:٣٠</span></div>
          <div class="fam-lesson"><strong>اللغة العربية</strong><span>١٠:٠٠</span></div>
          <div class="fam-lesson"><strong>النشاط العلمي</strong><span>١١:٣٠</span></div>
          <div class="fam-lesson"><strong>التربية الفنية</strong><span>١٣:٣٠</span></div>
        </article>
        <aside class="fam-card">
          <div class="fam-card-head"><span class="fam-icon">${ic('bell',22)}</span><div><h2>تنبيهات القسم</h2><p>آخر المستجدات</p></div></div>
          ${getsNotice ? `<div class="fam-student-notice"><strong>${initialTitle}</strong><p class="fam-message">حصة الثلاثاء ١ ديسمبر في القاعة ٣، في توقيتها المعتاد.</p></div>` : '<p class="fam-empty">لا توجد تنبيهات للقسم اليوم.</p>'}
        </aside>
      </div>
    </section>`;
  }

  window.familyReset = () => {
    draft = starterDraft();
    parentSection = 'home';
    noticeOpen = false;
    replyDraft = '';
    staffSection = 'compose';
  };

  window.familyScreen = (page) => ({ inbox, parent, student }[page]?.() ?? '');

  window.familyAction = (action, value) => {
    const { state, save, render, toast } = ui();
    switch (action) {
      case 'title': draft.title = value; return;
      case 'message': draft.message = value; return;
      case 'replyDraft': replyDraft = value; return;
      case 'wantsAck': draft.wantsAck = !draft.wantsAck; return;
      case 'staff': staffSection = value; break;
      case 'class':
        draft.selected = draft.selected.includes(value) ? draft.selected.filter((id) => id !== value) : [...draft.selected, value];
        break;
      case 'send':
        if (!selected().length || !draft.title.trim() || !draft.message.trim()) {
          toast('اختر قسمًا وأكمل عنوان التنبيه ونصّه.');
          return;
        }
        state.notice = { title: draft.title.trim(), message: draft.message.trim(), classes: selected().map((group) => group.id), wantsAck: draft.wantsAck };
        state.ack = false;
        state.reply = '';
        replyDraft = '';
        noticeOpen = false;
        staffSection = 'sent';
        save();
        toast('أُرسل التنبيه داخل العرض.');
        break;
      case 'parent':
        parentSection = value;
        noticeOpen = false;
        break;
      case 'open':
        if (!hasNotice()) return;
        parentSection = 'messages';
        noticeOpen = true;
        state.notice.read = true;
        save();
        break;
      case 'close': noticeOpen = false; break;
      case 'ack':
        if (!hasNotice()) return;
        state.ack = true;
        save();
        toast('تم تأكيد الاطّلاع.');
        break;
      case 'reply':
        if (!hasNotice() || !replyDraft.trim()) return;
        state.reply = replyDraft.trim();
        replyDraft = '';
        save();
        toast('أُضيف ردّك إلى صندوق المدرسة.');
        break;
      default: return;
    }
    render();
  };
})();
