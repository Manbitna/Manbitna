(() => {
  'use strict';

  let activeTab = 'tuition';
  let showPaymentForm = false;
  let selectedReceipt = null;
  const historicalPayment = { id: 'REC-001', amount: 4000, balance: 6000, method: 'نقدًا', date: '23 نوفمبر 2026' };
  const schoolDate = '30 نوفمبر 2026';
  const feesAfterDiscount = 10000;
  const originalBalance = 6000;
  const number = new Intl.NumberFormat('ar-DZ');
  const money = amount => `<bdi class="fin-money">${number.format(amount)}</bdi> <span class="fin-currency">د.ج</span>`;

  function payments(state) {
    if (Array.isArray(state.financePayments)) return state.financePayments;
    const legacyAmount = Number(state.payment) || 0;
    return legacyAmount > 0
      ? [{ id: 'REC-002', amount: legacyAmount, balance: originalBalance - legacyAmount, method: 'نقدًا', date: schoolDate }]
      : [];
  }

  function ledger(entries, balance) {
    const rows = [...entries].reverse().map(entry => `
      <tr>
        <td data-label="رقم الوصل"><bdi>${entry.id}</bdi></td>
        <td data-label="التاريخ">${entry.date}</td>
        <td data-label="طريقة الدفع">${entry.method}</td>
        <td data-label="المبلغ المدفوع">${money(entry.amount)}</td>
        <td data-label="الرصيد بعد الدفع">${money(entry.balance)}</td>
        <td><button type="button" class="fin-link" data-fin-receipt="${entry.id}">عرض الوصل</button></td>
      </tr>`).join('');

    return `
      <div class="fin-kpis">
        <article class="fin-kpi"><span>الرسوم بعد الخصم</span><strong>${money(feesAfterDiscount)}</strong><small>خصم العائلة ${money(2000)}</small></article>
        <article class="fin-kpi fin-kpi-paid"><span>إجمالي المحصّل</span><strong>${money(feesAfterDiscount - balance)}</strong><small>حساب عائلة بن عمر</small></article>
        <article class="fin-kpi fin-kpi-balance"><span>الرصيد المتبقي</span><strong>${money(balance)}</strong><small>${balance > 0 ? 'مستحق على العائلة' : 'تم تسديد كامل الرسوم'}</small></article>
      </div>

      <div class="fin-card">
        <div class="fin-card-heading">
          <div class="fin-family">
            <span class="fin-family-icon" aria-hidden="true">${window.demo.icon('users', 22)}</span>
            <div><h3>عائلة بن عمر</h3><p>حساب العائلة · السنة الدراسية 2026–2027</p></div>
          </div>
          ${balance > 0
            ? '<button type="button" class="fin-button" data-fin-action="open-payment"><span aria-hidden="true">＋</span> تسجيل دفعة</button>'
            : '<span class="fin-paid-tag">مسدّد بالكامل</span>'}
        </div>

        ${showPaymentForm && balance > 0 ? `
          <form class="fin-form" id="finance-payment-form">
            <h4>تسجيل دفعة للعائلة</h4>
            <div class="fin-form-inputs">
              <label>المبلغ بالدينار الجزائري
                <input name="amount" type="number" inputmode="numeric" min="1" max="${balance}" step="1" placeholder="${Math.min(balance, 2000)}" required aria-describedby="fin-payment-help">
              </label>
              <label>طريقة الدفع
                <select name="method"><option>نقدًا</option><option>تحويل بنكي</option><option>شيك</option></select>
              </label>
            </div>
            <p id="fin-payment-help">يمكن تسجيل دفعة جزئية حتى ${money(balance)}.</p>
            <div class="fin-form-actions">
              <button type="submit" class="fin-button">حفظ الدفعة وإنشاء الوصل</button>
              <button type="button" class="fin-link" data-fin-action="cancel-payment">إلغاء</button>
            </div>
          </form>` : ''}

        <div class="fin-students">
          <div><span class="fin-initial" aria-hidden="true">ل</span><div><strong>ليلى بن عمر</strong><small>السنة الثالثة</small></div><span>${money(6000)}</span></div>
          <div><span class="fin-initial" aria-hidden="true">آ</span><div><strong>آدم بن عمر</strong><small>السنة الأولى</small></div><span>${money(6000)}</span></div>
        </div>

        <div class="fin-history">
          <h4>سجل الدفعات</h4>
          <div class="fin-table-scroll" role="region" aria-label="سجل الدفعات" tabindex="0">
            <table class="fin-table">
              <thead><tr><th scope="col">رقم الوصل</th><th scope="col">التاريخ</th><th scope="col">طريقة الدفع</th><th scope="col">المبلغ المدفوع</th><th scope="col">الرصيد بعد الدفع</th><th scope="col">الوصل</th></tr></thead>
              <tbody>${rows}</tbody>
            </table>
          </div>
        </div>
      </div>`;
  }

  function teacherPay() {
    return `
      <div class="fin-kpis">
        <article class="fin-kpi"><span>مستحقات نوفمبر</span><strong>${money(65000)}</strong><small>مستحقات معلّمَين</small></article>
        <article class="fin-kpi fin-kpi-paid"><span>المدفوع للمعلمين</span><strong>${money(35000)}</strong><small>نوفمبر 2026</small></article>
        <article class="fin-kpi fin-kpi-balance"><span>المتبقي للمعلمين</span><strong>${money(30000)}</strong><small>نوفمبر 2026</small></article>
      </div>
      <div class="fin-card fin-teacher">
        <div class="fin-card-heading"><div><h3>مستحقات المعلّمين</h3><p>كشف شهر نوفمبر 2026</p></div></div>
        <div class="fin-table-scroll" role="region" aria-label="كشف مستحقات المعلّمين" tabindex="0">
          <table class="fin-table">
            <thead><tr><th scope="col">المعلّم</th><th scope="col">المستحق</th><th scope="col">المدفوع</th><th scope="col">الرصيد</th><th scope="col">الحالة</th></tr></thead>
            <tbody>
              <tr><td>سمية</td><td>${money(35000)}</td><td>${money(35000)}</td><td>${money(0)}</td><td><span class="fin-paid-tag">مدفوع</span></td></tr>
              <tr><td>مهدي</td><td>${money(30000)}</td><td>${money(0)}</td><td>${money(30000)}</td><td><span class="fin-due-tag">قيد الدفع</span></td></tr>
            </tbody>
          </table>
        </div>
      </div>`;
  }

  function receipt(entry) {
    if (!entry) return '';
    return `
      <dialog class="fin-receipt-dialog" id="finance-receipt-dialog" aria-labelledby="fin-receipt-title">
        <div class="fin-receipt-toolbar">
          <button type="button" class="fin-link" data-fin-action="close-receipt" autofocus>إغلاق</button>
          <button type="button" class="fin-button" data-fin-action="print-receipt">طباعة الوصل</button>
        </div>
        <div class="fin-receipt">
          <div class="fin-receipt-school">
            <span class="fin-receipt-seal" aria-hidden="true">س</span>
            <div><strong>مدرسة السدر</strong><small>السنة الدراسية 2026–2027</small></div>
          </div>
          <h3 id="fin-receipt-title">وصل دفع الرسوم المدرسية</h3>
          <p class="fin-receipt-id"><bdi>${entry.id}</bdi> · ${entry.date}</p>
          <dl>
            <div><dt>حساب العائلة</dt><dd>عائلة بن عمر</dd></div>
            <div><dt>التلميذان</dt><dd>ليلى بن عمر، آدم بن عمر</dd></div>
            <div><dt>طريقة الدفع</dt><dd>${entry.method}</dd></div>
            <div><dt>المبلغ المقبوض</dt><dd>${money(entry.amount)}</dd></div>
          </dl>
          <div class="fin-receipt-balance"><span>الرصيد بعد هذه الدفعة</span><strong>${money(entry.balance)}</strong></div>
        </div>
      </dialog>`;
  }

  window.financeScreen = page => {
    if (page !== 'finance') return '';
    const entries = payments(window.demo.state);
    const totalNew = entries.reduce((total, payment) => total + payment.amount, 0);
    const allEntries = [historicalPayment, ...entries];
    const currentReceipt = allEntries.find(entry => entry.id === selectedReceipt);
    return `
      <section class="fin-screen" dir="rtl" aria-labelledby="fin-title">
        <header class="fin-header">
          <div><h2 id="fin-title">المالية</h2><p>متابعة رسوم التلاميذ ومستحقات المعلّمين</p></div>
          <span class="fin-year">السنة الدراسية 2026–2027</span>
        </header>
        <nav class="fin-tabs" aria-label="أقسام المالية">
          <button type="button" data-fin-tab="tuition" aria-pressed="${activeTab === 'tuition'}">الرسوم المدرسية</button>
          <button type="button" data-fin-tab="teacher" aria-pressed="${activeTab === 'teacher'}">مستحقات المعلّمين</button>
        </nav>
        ${activeTab === 'tuition' ? ledger(allEntries, originalBalance - totalNew) : teacherPay()}
        ${receipt(currentReceipt)}
      </section>`;
  };

  function openReceipt(id) {
    selectedReceipt = id;
    window.demo.render();
    const dialog = document.getElementById('finance-receipt-dialog');
    if (!dialog) return;
    dialog.addEventListener('close', () => {
      selectedReceipt = null;
      window.demo.render();
      document.querySelector(`[data-fin-receipt="${id}"]`)?.focus();
    }, { once: true });
    dialog.showModal();
  }

  document.addEventListener('click', event => {
    const button = event.target.closest('.fin-screen button');
    if (!button) return;
    const { finTab, finAction, finReceipt } = button.dataset;
    if (finTab) {
      activeTab = finTab;
      showPaymentForm = false;
      window.demo.render();
      document.querySelector(`[data-fin-tab="${finTab}"]`)?.focus();
      return;
    }
    if (finReceipt) {
      openReceipt(finReceipt);
      return;
    }
    switch (finAction) {
      case 'open-payment':
        showPaymentForm = true;
        window.demo.render();
        document.querySelector('#finance-payment-form input')?.focus();
        break;
      case 'cancel-payment':
        showPaymentForm = false;
        window.demo.render();
        document.querySelector('[data-fin-action="open-payment"]')?.focus();
        break;
      case 'close-receipt':
        document.getElementById('finance-receipt-dialog')?.close();
        break;
      case 'print-receipt':
        window.print();
        break;
    }
  });

  document.addEventListener('submit', event => {
    const form = event.target;
    if (form.id !== 'finance-payment-form') return;
    event.preventDefault();
    const demo = window.demo;
    const entries = payments(demo.state);
    const entered = new FormData(form);
    const amount = Number(entered.get('amount'));
    const method = entered.get('method');
    const prior = entries.reduce((total, payment) => total + payment.amount, 0);
    const outstanding = originalBalance - prior;
    if (!Number.isInteger(amount) || amount < 1 || amount > outstanding) {
      const input = form.elements.namedItem('amount');
      input.max = outstanding;
      input.reportValidity();
      return;
    }
    const id = `REC-${String(entries.length + 2).padStart(3, '0')}`;
    demo.state.financePayments = [...entries, { id, amount, balance: outstanding - amount, method, date: schoolDate }];
    demo.state.payment = prior + amount;
    demo.save();
    showPaymentForm = false;
    openReceipt(id);
    demo.toast('تم تسجيل الدفعة وإنشاء الوصل');
  });
})();
