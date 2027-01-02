# Manbitna · منبتنا — Arabic catalog (source of truth), feature 001.
#
# TODO(T087): an Arabic-speaking school user must still review every string here (wording,
# tone, direction, truncation) before the pilot. fr.ftl and en.ftl follow this file.
#
# Conventions:
# - Modern standard Arabic, short and clear; verbal nouns on buttons (إرسال، حفظ).
# - No exclamation marks; errors say what to do and do not apologise.
# - Variables: $count (plural selector), $gender (male|female), $school, $role, $name, $email,
#   $code, $link, $size, $from, $to. Numbers and digits follow the school's digit setting (crates/arabic).
# - Constructs allowed (tools/i18n-export lints for them): plain text, { $variable }, one top-level
#   plural select on $count with all six Arabic categories, one top-level select on $gender.
# - Message ids are kebab-case; Android names replace "-" with "_".

## Application shell

app-name = منبتنا
provider-endorsement = بدعم من منبتنا
skip-to-content = الانتقال إلى المحتوى
header-school = المدرسة
header-role = الدور
nav-home = الرئيسية
nav-account = حسابي
nav-switch-context = تبديل المدرسة أو الدور
nav-administration = إدارة المدرسة
nav-label = التنقل الرئيس
nav-more = المزيد
nav-more-title = المزيد من الصفحات
nav-inbox-short = الرسائل
nav-timetable-short = الجداول
nav-calendar-short = التقويم
nav-section-today = اليوم والتخطيط
nav-section-community = المجتمع المدرسي
nav-section-admin = الإدارة
search-label = ابحث عن طالب أو عائلة أو موظف
search-title = البحث
search-hint = اكتب حرفين على الأقل من اسم أو رقم.
search-none = لا نتائج لهذا البحث.
search-none-kind = لا أحد.
search-guardians = أولياء الأمور
search-all = عرض الكل
language-direction-note = اتجاه الصفحة من اليمين إلى اليسار
form-failed-rejected = لم يُحفظ التعديل لأن الطلب لم يُقبل. راجع الحقول ثم احفظ من جديد.
form-failed-unconfirmed = تعذّر التأكد من أن التعديل قد حُفظ. ما أدخلته ما زال في مكانه. تحقّق أولًا حتى لا يُنفَّذ مرتين.
form-failed-check = تحقّق مما حُفظ
form-failed-retry = إعادة الإرسال

## Common actions

action-send = إرسال
action-save = حفظ
action-cancel = إلغاء
action-confirm = تأكيد
action-back = رجوع
action-continue = متابعة
action-add = إضافة
action-open = فتح
action-close = إغلاق
action-search = بحث
action-revoke = إبطال
action-resend = إعادة الإرسال
action-end = إنهاء
action-grant = منح
action-upload = رفع
action-archive = أرشفة
action-sign-out = تسجيل الخروج
action-sign-out-all = تسجيل الخروج من كل الأجهزة
action-return-home = العودة إلى الرئيسية
contact-office-hint = تواصل مع مكتب المدرسة.
loading = جار التحميل
saved-notice = تم الحفظ.

## Common fields and statuses

field-email = البريد الإلكتروني
field-name-ar = الاسم بالعربية
field-name-latin = الاسم بالحروف اللاتينية (اختياري)
field-role = الدور
field-reason = السبب
field-reason-required = السبب (مطلوب)
field-date = التاريخ
field-status = الحالة
field-person = الشخص
status-invited = مدعوّ
status-active = نشِط
status-ended = منتهٍ
status-none = لا شيء

## Roles (FR-011)

role-director = مدير المدرسة
role-administrator = مسؤول الإدارة
role-teacher = المعلّم
role-student = الطالب
role-guardian = وليّ الأمر
role-finance-officer = مسؤول المالية
role-operator = مسؤول المنصّة
role-teacher-gendered =
    { $gender ->
        [female] المعلّمة
       *[male] المعلّم
    }
role-student-gendered =
    { $gender ->
        [female] الطالبة
       *[male] الطالب
    }
field-form-of-address = صيغة المخاطبة
form-of-address-f = بالمؤنث (المديرة، المعلّمة)
form-of-address-m = بالمذكر (المدير، المعلّم)
role-director-gendered =
    { $gender ->
        [female] المديرة
       *[male] المدير
    }
role-administrator-gendered =
    { $gender ->
        [female] مسؤولة الإدارة
       *[male] مسؤول الإدارة
    }
role-guardian-gendered =
    { $gender ->
        [female] وليّة الأمر
       *[male] وليّ الأمر
    }
role-finance-officer-gendered =
    { $gender ->
        [female] مسؤولة المالية
       *[male] مسؤول المالية
    }

## Sensitive permissions (FR-017)

permission-manage-roles = إدارة الأدوار والصلاحيات
permission-tuition = التعامل مع الرسوم الدراسية
permission-salary-visibility = الاطّلاع على الرواتب
permission-contact-visibility = الاطّلاع على أرقام الهواتف
permission-cover-announcements = نشر إعلانات التغطية
permission-card-scanning = مسح بطاقات الطلاب عند المدخل
permission-contact-visibility-hint = أرقام هواتف أولياء الأمور والموظفين.
permission-salary-visibility-hint = لا تُمنح تلقائيًا لأي دور، حتى المدير.

## Sign-in (FR-008, FR-009)

sign-in-title = تسجيل الدخول
sign-in-intro = أدخل بريدك الإلكتروني ليصلك رمز الدخول.
sign-in-email-label = البريد الإلكتروني
sign-in-submit = إرسال الرمز
sign-in-code-title = إدخال الرمز
sign-in-code-intro =
    { $count ->
        [zero] إن كان بريدك مسجّلًا فقد أرسلنا إليه رمزًا من ستة أرقام.
        [one] إن كان بريدك مسجّلًا فقد أرسلنا إليه رمزًا من ستة أرقام. يصلح لمدة دقيقة واحدة.
        [two] إن كان بريدك مسجّلًا فقد أرسلنا إليه رمزًا من ستة أرقام. يصلح لمدة دقيقتين.
        [few] إن كان بريدك مسجّلًا فقد أرسلنا إليه رمزًا من ستة أرقام. يصلح لمدة { $count } دقائق.
        [many] إن كان بريدك مسجّلًا فقد أرسلنا إليه رمزًا من ستة أرقام. يصلح لمدة { $count } دقيقة.
       *[other] إن كان بريدك مسجّلًا فقد أرسلنا إليه رمزًا من ستة أرقام. يصلح لمدة { $count } دقيقة.
    }
sign-in-code-label = الرمز
sign-in-code-submit = تأكيد الرمز
sign-in-code-resend = إعادة إرسال الرمز
sign-in-code-requested = إن كان البريد مسجّلًا، فتحقّق من صندوق الوارد واستخدم أحدث رمز وصلك.
sign-in-code-resend-wait =
    { $count ->
        [zero] يمكنك إعادة الإرسال الآن.
        [one] يمكنك إعادة الإرسال بعد ثانية واحدة.
        [two] يمكنك إعادة الإرسال بعد ثانيتين.
        [few] يمكنك إعادة الإرسال بعد { $count } ثوانٍ.
        [many] يمكنك إعادة الإرسال بعد { $count } ثانية.
       *[other] يمكنك إعادة الإرسال بعد { $count } ثانية.
    }
sign-in-change-email = تغيير البريد الإلكتروني
sign-in-no-account-hint = الحساب يُنشأ بدعوة من مكتب المدرسة.
sign-in-device-label = اسم الجهاز

## Context switcher (FR-013, FR-014)

choose-title = اختيار المدرسة والدور
choose-intro = اختر السياق الذي تريد العمل فيه.
choose-empty = ليس لديك دور نشِط حاليًا. تواصل مع مكتب المدرسة.
context-current = الحالي
context-switch = تبديل

## Role homes (FR-012): section titles and empty states

home-title = الرئيسية

section-todays-groups = مجموعات اليوم
empty-todays-groups = لا توجد مجموعات اليوم.
section-uncovered-sessions = الحصص غير المغطّاة
empty-uncovered-sessions = لا توجد حصص غير مغطّاة.
section-missing-registers = سجلّات الحضور الناقصة
empty-missing-registers = لا توجد سجلّات حضور ناقصة.
section-notices = الإعلانات
empty-notices = لا توجد إعلانات جديدة.
section-authorised-balances = الأرصدة المتاحة لك
empty-authorised-balances = عرض الأرصدة غير متاح في هذا الإصدار.

section-enrolment-queue = طلبات التسجيل
empty-enrolment-queue = لا توجد طلبات تسجيل.
section-timetable = الجدول الزمني
empty-timetable = لم يُعدّ الجدول الزمني بعد.
section-cover-desk = مكتب التغطية
empty-cover-desk = لا توجد حصص تحتاج إلى تغطية.
section-office-inbox = صندوق المكتب
empty-office-inbox = صندوق المكتب فارغ.

section-next-session = الحصة القادمة
empty-next-session = لا توجد حصة قادمة.
section-registers-due = سجلّات الحضور المطلوبة
empty-registers-due = لا توجد سجلّات حضور مطلوبة.

section-todays-classes = حصص اليوم
empty-todays-classes = لا توجد حصص اليوم.
section-class-notices = إشعارات الصفوف
empty-class-notices = لا توجد إشعارات للصفوف.
section-my-attendance = حضوري
empty-my-attendance = لا يوجد حضور منشور بعد.

section-child-chooser = اختيار الطفل
empty-child-chooser = لا يوجد أطفال مرتبطون بحسابك. تواصل مع مكتب المدرسة.
section-child-attendance = الحضور
empty-child-attendance = لا يوجد حضور منشور بعد.
section-child-notices = الإعلانات
empty-child-notices = لا توجد إعلانات.
section-child-statement = كشف الحساب
empty-child-statement = لا توجد حركات في كشف الحساب.
family-profile-title = البيانات
student-record-title = سجلّي

section-due-instalments = الأقساط المستحقة
empty-due-instalments = متابعة الأقساط غير متاحة في هذا الإصدار.
section-receipts = الإيصالات
empty-receipts = عرض الإيصالات غير متاح في هذا الإصدار.
section-open-pay-records = سجلّات الأجور المفتوحة
empty-open-pay-records = عرض سجلّات الأجور غير متاح في هذا الإصدار.

## Error pages

forbidden-title = تعذّر فتح هذه الصفحة
forbidden-body = دورك الحالي لا يتيح الوصول إلى هذه الصفحة. عُد إلى الرئيسية أو بدّل الدور.
not-found-title = الصفحة غير موجودة
not-found-body = تحقّق من الرابط أو عُد إلى الرئيسية.
invitation-gone-title = هذه الدعوة غير متاحة
invitation-gone-body = الدعوة منتهية أو مستخدمة أو مُبطلة. تواصل مع مكتب المدرسة ليرسل لك دعوة جديدة.
rate-limited-title = طلبات كثيرة
rate-limited-body = انتظر قليلًا ثم أعد المحاولة.
server-error-title = تعذّر إكمال الطلب
server-error-body = أعد المحاولة بعد قليل. إن تكرّر الأمر فتواصل مع مكتب المدرسة.
request-timeout-title = استغرق الطلب وقتًا أطول من المتوقع
request-timeout-read = أعد المحاولة بعد قليل.
request-timeout-write = تعذّر تأكيد النتيجة. تحقّق من حفظ التغيير قبل إرسال الطلب مرة أخرى.
database-unavailable-title = يتعذّر الاتصال بقاعدة البيانات مؤقتًا
request-reference = مرجع الطلب
staff-save-unconfirmed = لم نتمكّن من تأكيد الحفظ. تحقّق من دليل الموظفين قبل المحاولة مجددًا.

## Invitation landing (FR-006, FR-007)

invitation-title = دعوة للانضمام
invitation-intro = دعتك { $school } للانضمام بصفة { $role }.
invitation-name = الاسم: { $name }
invitation-accept = قبول الدعوة
invitation-accept-note = بعد القبول تسجّل الدخول برمز يصل إلى بريدك الإلكتروني.

## Account (FR-010)

account-title = حسابي
account-email = البريد الإلكتروني
account-preferences-title = التفضيلات
account-language = اللغة
language-default = لغة المدرسة
language-ar = العربية
language-fr = Français
language-en = English
account-appearance = المظهر
appearance-system = حسب الجهاز
appearance-light = فاتح
appearance-dark = داكن
account-preferences-saved = تم حفظ التفضيلات.
account-details = بياناتي
account-details-schools = في مدارسك
account-details-note = يصحّح مكتب المدرسة الاسم والدور.
account-devices = الأجهزة المتصلة
account-sessions-title = الجلسات النشطة
account-sessions-count =
    { $count ->
        [zero] لا توجد جلسات نشطة
        [one] جلسة نشطة واحدة
        [two] جلستان نشطتان
        [few] { $count } جلسات نشطة
        [many] { $count } جلسة نشطة
       *[other] { $count } جلسة نشطة
    }
account-session-device = الجهاز
account-session-last-seen = آخر استخدام
account-session-current = هذا الجهاز
account-sign-out-all-confirm = سيُسجَّل خروجك من كل الأجهزة، ومنها هذا الجهاز.
account-signed-out-all = تم تسجيل الخروج من كل الأجهزة.

## Administration: shared

admin-title = إدارة المدرسة
admin-nav-settings = الإعدادات
admin-nav-campuses = الفروع
admin-nav-people = الأشخاص
admin-nav-invitations = الدعوات
admin-nav-grants = الصلاحيات
admin-nav-audit = سجلّ التدقيق
admin-nav-support = وصول الدعم

## Administration: people

people-title = الأشخاص
people-list-label = قائمة الأشخاص
people-search-label = بحث بالاسم
people-empty = لا يوجد أشخاص مطابقون.
people-col-name = الاسم
people-col-roles = الأدوار
people-col-status = الحالة
people-col-grants = الصلاحيات
people-add = إضافة شخص
person-form-title = شخص جديد
person-created = تمت إضافة الشخص.
person-email-needed-hint = أضف بريدًا إلكترونيًا ليتمكّن الشخص من إنشاء حساب.
person-option-no-email = بلا بريد إلكتروني
person-pick-search-label = ابحث عن الشخص المراد دعوته
person-pick-more = يوجد أشخاص آخرون مطابقون. حدّد البحث أكثر.
people-filter-label = عرض
people-filter-staff = الموظفون
people-filter-guardians = أولياء الأمور
people-filter-students = الطلاب
people-filter-all = الجميع

## Administration: invitations

invitations-title = الدعوات
invitations-empty = لا توجد دعوات.
invite-form-title = دعوة شخص
invite-submit = إرسال الدعوة
invite-role-label = الدور
invite-initial-grants-label = الصلاحيات الأولية
invite-sent = أُرسلت الدعوة.
invite-queued = ستُرسل الدعوة لاحقًا لأن حدّ الرسائل اليومي استُنفد.
invite-no-email = لا يوجد بريد إلكتروني لهذا الشخص. أضفه ثم أعد الدعوة.
invite-expires-in =
    { $count ->
        [zero] تنتهي الدعوة اليوم
        [one] تنتهي الدعوة بعد يوم واحد
        [two] تنتهي الدعوة بعد يومين
        [few] تنتهي الدعوة بعد { $count } أيام
        [many] تنتهي الدعوة بعد { $count } يومًا
       *[other] تنتهي الدعوة بعد { $count } يوم
    }
invite-revoke = إبطال الدعوة
invite-revoked = أُبطلت الدعوة.
invite-resend = إرسال دعوة جديدة
invite-resent = أُرسلت دعوة جديدة. الرابط السابق لم يعد يعمل.
invite-status-pending = قيد الانتظار
invite-status-accepted = مقبولة
invite-status-expired = منتهية
invite-status-revoked = مُبطلة

## Administration: ending a role (FR-018, FR-019)

membership-end-title = إنهاء الدور
membership-end-warning = سيفقد الشخص الوصول المرتبط بهذا الدور. تبقى أدواره الأخرى كما هي.
membership-end-date-label = تاريخ الانتهاء
membership-end-reason-label = السبب (مطلوب)
membership-end-submit = إنهاء الدور
membership-ended = انتهى الدور.
end-sessions-action = إنهاء جلسات الشخص
end-sessions-confirm = سيُسجَّل خروج الشخص من كل أجهزته في هذه المدرسة.
end-sessions-done = أُنهيت جلسات الشخص.

## Administration: grants (FR-017)

grants-title = الصلاحيات الحسّاسة
grants-empty = لا توجد صلاحيات ممنوحة.
grant-add = منح صلاحية
grant-holder-label = المستفيد
grant-permission-label = الصلاحية
grant-reason-label = سبب المنح (مطلوب)
grant-ends-label = تاريخ الانتهاء (اختياري)
grant-submit = منح الصلاحية
grant-created = مُنحت الصلاحية.
grant-revoke = إبطال الصلاحية
grant-revoke-reason-label = سبب الإبطال (مطلوب)
grant-revoked = أُبطلت الصلاحية.

## Administration: audit trail (FR-020)

audit-title = سجلّ التدقيق
audit-empty = لا توجد أحداث مطابقة.
audit-filter-person = الشخص
audit-filter-action = الإجراء
audit-filter-from = من تاريخ
audit-filter-to = إلى تاريخ
audit-col-when = الوقت
audit-col-who = المنفِّذ
audit-col-action = الإجراء
audit-col-reason = السبب
audit-col-details = التفاصيل
audit-actor-operator = دعم منبتنا
audit-actor-operator-as = دعم منبتنا باسم { $name }
audit-action-support-opened = فُتح دخول المشغّل
audit-action-support-ended = انتهى دخول المشغّل
audit-action-support-request = صفحة فتحها المشغّل أو إجراء قام به
audit-actor-system = النظام
audit-action-person-created = إضافة شخص
audit-action-invitation-sent = إرسال دعوة
audit-action-invitation-revoked = إبطال دعوة
audit-action-membership-ended = إنهاء دور
audit-action-sessions-ended = إنهاء جلسات
audit-action-grant-created = منح صلاحية
audit-action-grant-revoked = إبطال صلاحية
audit-action-settings-updated = تعديل الإعدادات
audit-action-support-grant-created = منح وصول للدعم
audit-action-support-grant-revoked = إبطال وصول الدعم
audit-action-support-access = وصول الدعم إلى السجلات

## Administration: support grants (FR-022)

support-title = وصول الدعم
support-intro = يفتح مشغّلو منبتنا مدرستكم لحل المشاكل. تُبلَّغون في كل مرة، وتظهر هنا كل الدخولات، ويمكنكم إنهاء أيٍّ منها فوراً.
support-purpose-label = الغرض (مطلوب)
support-operator-label = مسؤول المنصّة
support-empty = لم يفتح أحد من منبتنا مدرستكم.
support-status-active = ساري

## Administration: settings (FR-003 to FR-005)

settings-title = إعدادات المدرسة
settings-section-identity = هوية المدرسة
settings-section-calendar = التقويم والأرقام
settings-section-languages = اللغات
settings-section-attendance = الحضور
setting-name-ar = اسم المدرسة بالعربية
setting-name-latin = اسم المدرسة بالحروف اللاتينية
setting-logo = الشعار
setting-logo-hint = PNG أو SVG أو WebP، بحجم لا يتجاوز 512 كيلوبايت.
setting-palette = لوحة الألوان
setting-palette-hint = اختر من اللوحات المعروضة فقط.
setting-contact-phone = هاتف المدرسة
setting-contact-email = بريد المدرسة
setting-contact-address = عنوان المدرسة
setting-timezone = المنطقة الزمنية
setting-currency = العملة
setting-weekend-days = أيام نهاية الأسبوع
setting-digit-system = نمط الأرقام
digit-arab = أرقام عربية (٠١٢٣)
digit-latn = أرقام غربية (0123)
setting-month-names = أسماء الأشهر
month-names-maghreb = جانفي، فيفري، مارس
month-names-mashreq = كانون الثاني، شباط، آذار
month-names-egyptian = يناير، فبراير، مارس
setting-calendar-display = عرض التاريخ
calendar-gregorian = ميلادي
calendar-hijri = هجري
calendar-both = ميلادي وهجري
hijri-era-suffix = هـ
setting-default-language = لغة المدرسة
setting-enabled-languages = اللغات المتاحة
setting-attendance-mode = نمط الحضور
attendance-daily = سجلّ يومي واحد
attendance-per-session = سجلّ لكل حصة
settings-saved = تم حفظ الإعدادات.
settings-save = حفظ إعدادات المدرسة
weekday-1 = الاثنين
weekday-2 = الثلاثاء
weekday-3 = الأربعاء
weekday-4 = الخميس
weekday-5 = الجمعة
weekday-6 = السبت
weekday-7 = الأحد

## Administration: campuses (FR-002)

campuses-title = الفروع
campuses-empty = لا توجد فروع مضافة.
campus-add = إضافة فرع
campus-name-label = اسم الفرع
campus-added = تمت إضافة الفرع.
campus-archived = تمت أرشفة الفرع.
campus-archive-confirm = أرشفة فرع «{ $name }»؟
campus-archive-effect = لن يظهر الفرع في الخيارات النشطة. تبقى سجلاته السابقة محفوظة.

## 013 add actions and people
erg-invite-action = دعوة شخص
erg-group-add-help = تبدأ العضوية من التاريخ المحدد. لا تتغير قوائم الطلاب السابقة.
erg-directory-subtitle = دليل الأشخاص وبياناتهم وحالة وصولهم إلى المدرسة
erg-person-relation = العلاقة بالمدرسة
erg-person-access = حالة الوصول
erg-account-linked = حساب مرتبط
erg-account-invited = بانتظار القبول
erg-account-none = بلا حساب
erg-account-needs-email = يحتاج بريدًا لبدء الدعوة
erg-account-not-invited = لم تُرسل دعوة
erg-person-added = شخص مضاف
erg-email-hidden = البريد غير متاح لك
erg-email-unset = لم يُضف بريد
erg-address-unset = غير محددة
erg-facets-label = تصفية دليل الأشخاص
erg-filter-all = الكل ({ $count })
erg-filter-without-email = بلا بريد إلكتروني ({ $count })
erg-filter-address-unset = صيغة المخاطبة غير محددة ({ $count })
erg-filter-invited = مدعوون ({ $count })
erg-person-edit = تعديل بيانات الشخص
erg-contact-email-help = عنوان التواصل مع الشخص لدى هذه المدرسة، وهو اختياري.
erg-address-help = لصياغة الكلمات فقط. عند عدم التحديد تُستخدم صيغة المذكر.
erg-contact-save-help = حفظ البيانات لا ينشئ حسابًا ولا يرسل دعوة ولا يمنح أي صلاحية. لإتاحة الدخول، أرسل دعوة منفصلة.
erg-sign-in-unchanged = يتغير بريد التواصل لدى المدرسة فقط. عنوان الدخول يبقى بريد الحساب.
erg-memberships-title = الأدوار والدعوات
erg-save-contact = حفظ التغييرات
erg-contact-saved = حُفظت بيانات الشخص.
erg-contact-saved-person = حُفظت بيانات { $name }.
erg-view-saved-person = عرض الشخص المحفوظ
erg-directory-help = صيغة المخاطبة اختيارية وتحدد صياغة الكلمات فقط. إضافة البريد لا تنشئ حسابًا ولا ترسل دعوة.
erg-stat-linked = لديهم حساب مرتبط

## Administration: school settings, logo and campuses (feature 001 US2)

settings-section-contacts = بيانات التواصل
settings-section-branding = الشكل
setting-phone-region = بلد أرقام الهاتف
setting-phone-region-hint = رمز البلد من حرفين كبيرين، مثل DZ أو FR.
setting-currency-hint = رمز العملة من ثلاثة أحرف كبيرة، مثل DZD.
setting-weekend-days-hint = اختر ثلاثة أيام على الأكثر.
settings-weekend-none = لا يوجد
settings-preview-title = هكذا تظهر التواريخ والأوقات
settings-preview-date = تاريخ اليوم
settings-preview-time = الساعة الآن في منطقة المدرسة
settings-preview-offset = الفرق عن التوقيت العالمي
settings-preview-weekend = نهاية الأسبوع
logo-choose = اختيار صورة
logo-empty = لم تُختر صورة
logo-current = الشعار الحالي
logo-none = لا يوجد شعار. تظهر أيقونة منبتنا بألوان المدرسة.
logo-alt = شعار { $school }
logo-saved = تم حفظ الشعار.
logo-removed = تمت إزالة الشعار.
logo-remove = إزالة الشعار
logo-type-error = الملف ليس صورة PNG أو SVG أو WebP.
logo-size-error = الملف أكبر من 512 كيلوبايت. اختر صورة أصغر.
logo-unsafe-svg = ملف SVG يحتوي على عناصر غير مسموحة، مثل نصوص برمجية أو أنماط أو روابط. صدّره كملف SVG بسيط أو استخدم PNG.
logo-size-label = 512 كيلوبايت
logo-required = اختر صورة أولًا.
branding-preview-label = معاينة
branding-preview-button = تأكيد الاطّلاع
branding-preview-notice = إعلان جديد من الإدارة
campus-archived-badge = مؤرشف
campus-name-taken = يوجد فرع نشط بهذا الاسم.
audit-action-campus-created = إضافة فرع
audit-action-campus-archived = أرشفة فرع
validation-too-long = النص أطول من المسموح.
validation-timezone-unsupported = هذه المنطقة الزمنية غير متاحة. اختر من القائمة.
validation-currency-invalid = أدخل رمز العملة من ثلاثة أحرف كبيرة، مثل DZD.
validation-weekend-days = اختر ثلاثة أيام على الأكثر، دون تكرار.
validation-choice-invalid = هذا الخيار غير متاح. اختر من القائمة.
validation-phone-region-invalid = أدخل رمز البلد من حرفين كبيرين، مثل DZ.
validation-contact-phone-invalid = أدخل رقم هاتف صحيحًا.
month-1 = يناير
month-2 = فبراير
month-3 = مارس
month-4 = أبريل
month-5 = مايو
month-6 = يونيو
month-7 = يوليو
month-8 = أغسطس
month-9 = سبتمبر
month-10 = أكتوبر
month-11 = نوفمبر
month-12 = ديسمبر

## Validation messages

validation-required = هذا الحقل مطلوب.
validation-email-invalid = أدخل بريدًا إلكترونيًا صحيحًا.
validation-name-required = أدخل الاسم بالعربية أو بالحروف اللاتينية.
validation-reason-required = اكتب السبب.
validation-code-format = أدخل الرمز المكوّن من ستة أرقام.
validation-palette-not-offered = هذه اللوحة غير متاحة. اختر لوحة من القائمة.
validation-language-not-enabled = اللغة الافتراضية يجب أن تكون ضمن اللغات المتاحة.
validation-date-invalid = أدخل تاريخًا صحيحًا.
validation-format-invalid = صيغة غير صحيحة. تحقّق من القيمة.

## Problem titles (one per `code` in contracts/openapi.yaml)

problem-code-invalid = الرمز غير صحيح. أعد إدخاله.
problem-code-attempts-left =
    { $count ->
        [zero] لم تبقَ محاولات.
        [one] بقيت محاولة واحدة.
        [two] بقيت محاولتان.
        [few] بقيت { $count } محاولات.
        [many] بقيت { $count } محاولة.
       *[other] بقيت { $count } محاولة.
    }
problem-code-expired = انتهت صلاحية الرمز. اطلب رمزًا جديدًا.
problem-code-locked = تعذّر قبول الرمز بعد محاولات كثيرة. اطلب رمزًا جديدًا.
problem-rate-limited = طلبات كثيرة. انتظر قليلًا ثم أعد المحاولة.
problem-invitation-unavailable = هذه الدعوة غير متاحة. تواصل مع مكتب المدرسة.
problem-unauthenticated = سجّل الدخول للمتابعة.
problem-forbidden = ليست لديك صلاحية فتح هذه الصفحة.
problem-membership-ended = انتهى دورك في هذه المدرسة. اختر دورًا آخر أو سجّل الخروج.
problem-school-suspended = المدرسة موقوفة مؤقتًا. تواصل مع مكتب المدرسة.
problem-validation-failed = تحقّق من الحقول المعلَّمة ثم أعد المحاولة.
problem-last-manager = لا يمكن إنهاء هذا الدور لأن المدرسة تحتاج دائمًا إلى من يدير الأدوار. امنح هذه الصلاحية لشخص آخر أولًا.
problem-file-too-large = الملف أكبر من { $size }. اختر ملفًا أصغر.
problem-guardian-required = يحتاج الطالب إلى وليّ أمر واحد على الأقل قبل التسجيل.
problem-possible-duplicate = يوجد طالب مطابق في المدرسة. راجع المطابقات ثم أكّد أنهما شخصان مختلفان.
problem-phone-in-use = هذا الرقم مسجّل لوليّ أمر آخر. أكّد استخدامه ليُحفظ.
problem-phone-invalid = رقم الهاتف غير صحيح. أدخله بالصيغة المحلية أو الدولية.
problem-school-number-taken = هذا الرقم المدرسي مستخدم لطالب آخر. اختر رقمًا آخر.
problem-invalid-status-transition = لا يمكن الانتقال إلى هذه الحالة من الحالة الحالية.
problem-status-date-invalid = لا يجوز أن يكون تاريخ تغيير الحالة في المستقبل أو قبل التغيير السابق.
problem-effective-date-in-past = يجب أن يكون تاريخ السريان اليوم أو بعده.
problem-link-overlap = توجد فترة أخرى لهذا الارتباط تتقاطع مع التواريخ المدخلة.
problem-last-guardian = هذا آخر وليّ أمر حالي للطالب. أكّد المتابعة لإنهاء الارتباط.
problem-self-link-invalid = صلة «الطالب نفسه» تخص الطالب البالغ وحده.
problem-import-open-exists = يوجد استيراد مفتوح. أكمله أو ألغِه قبل بدء استيراد جديد.
problem-import-too-large = الملف يتجاوز الحد الأقصى لعدد الصفوف في الاستيراد الواحد.
problem-import-unresolved = توجد صفوف تحتاج إلى قرار قبل التطبيق.
problem-import-invalid-state = لا يمكن تنفيذ هذا الإجراء في المرحلة الحالية من الاستيراد.

## Students and families (feature 002): shared vocabulary

student-status-applicant = قيد التسجيل
student-status-enrolled =
    { $gender ->
        [female] مسجَّلة
       *[male] مسجَّل
    }
student-status-withdrawn =
    { $gender ->
        [female] منسحبة
       *[male] منسحب
    }
student-status-graduated =
    { $gender ->
        [female] متخرّجة
       *[male] متخرّج
    }
sex-male = ذكر
sex-female = أنثى
contact-language-ar = العربية
contact-language-fr = الفرنسية
contact-language-en = الإنجليزية
relationship-mother = الأم
relationship-father = الأب
relationship-grandmother = الجدة
relationship-grandfather = الجد
relationship-aunt = العمة أو الخالة
relationship-uncle = العم أو الخال
relationship-sibling = الأخ أو الأخت
relationship-legal-guardian = الوصيّ القانوني
relationship-other = صلة أخرى
relationship-self =
    { $gender ->
        [female] الطالبة نفسها
       *[male] الطالب نفسه
    }
guardian-of-student =
    { $gender ->
        [female] وليّ أمر الطالبة { $name }
       *[male] وليّ أمر الطالب { $name }
    }
verification-document-id-card = بطاقة الهوية
verification-document-family-booklet = دفتر العائلة
verified-chip-verified = موثّق
verified-chip-unverified = غير موثّق

## Email: invitation

email-invitation-subject = دعوة للانضمام إلى { $school }
email-invitation-greeting = السلام عليكم { $name }،
email-invitation-body = دعتك { $school } للانضمام إلى منبتنا بصفة { $role }. افتح الرابط التالي لقبول الدعوة.
email-invitation-link = { $link }
email-invitation-expiry =
    { $count ->
        [zero] تنتهي صلاحية الدعوة اليوم.
        [one] تنتهي صلاحية الدعوة بعد يوم واحد.
        [two] تنتهي صلاحية الدعوة بعد يومين.
        [few] تنتهي صلاحية الدعوة بعد { $count } أيام.
        [many] تنتهي صلاحية الدعوة بعد { $count } يومًا.
       *[other] تنتهي صلاحية الدعوة بعد { $count } يوم.
    }
email-invitation-ignore = إن لم تكن تتوقع هذه الدعوة فتجاهل الرسالة.

## Email: sign-in code

email-code-subject = رمز الدخول إلى منبتنا
email-code-greeting = السلام عليكم،
email-code-body = رمز الدخول الخاص بك هو { $code }
email-code-expiry =
    { $count ->
        [zero] ينتهي الرمز الآن.
        [one] يصلح الرمز لمدة دقيقة واحدة.
        [two] يصلح الرمز لمدة دقيقتين.
        [few] يصلح الرمز لمدة { $count } دقائق.
        [many] يصلح الرمز لمدة { $count } دقيقة.
       *[other] يصلح الرمز لمدة { $count } دقيقة.
    }
email-code-ignore = إن لم تطلب هذا الرمز فتجاهل الرسالة، ولا تشاركه مع أحد.

## Sign-in, people and invitations: additions of user story 1

action-choose = اختر
home-no-access = لم تُمنح بعد صلاحية لعرض بيانات هنا. تواصل مع مكتب المدرسة.
date-open = فتح التقويم
date-prev-month = الشهر السابق
date-next-month = الشهر التالي
date-to = إلى تاريخ
date-choose = اختر التاريخ
date-choose-month = اختر الشهر والسنة
date-year = السنة
date-month = الشهر
date-clear = مسح التاريخ
time-choose = اختر الوقت
time-hour = الساعة
time-minute = الدقيقة
membership-window = من { $from } إلى { $to }
invite-status-queued = مؤجّلة إلى الغد
invite-revoke-body = سيتوقف رابط هذه الدعوة عن العمل.
invite-starts-on = يبدأ الدور في (اختياري)
invite-ends-on = ينتهي الدور في (اختياري)
invite-ends-help = اليوم الأول الذي لا يشغل فيه الشخص هذا الدور.
invite-action = دعوة
invite-record-action = دعوة للدخول
invite-account-column = الحساب
invite-state-none = بلا حساب
invite-state-no-email = بلا بريد
invite-state-sent = دعوة مرسلة
invite-state-account = لديه حساب
invite-sent-to = أُرسلت الدعوة إلى { $name }.
invite-queued-to = ستُرسل الدعوة إلى { $name } لاحقًا.
invite-undo = إلغاء
invite-title = دعوة
invite-who = الشخص
invite-who-placeholder = اكتب اسمًا
invite-change-person = تغيير الشخص
invite-no-match = لا يوجد شخص بهذا الاسم.
invite-email-guardian = يضيف البريد من لديه صلاحية الاطّلاع على أرقام الهواتف.
invite-more = صلاحيات إضافية وخيارات
invite-more-note = استثنائية: أغلب الدعوات لا تحتاجها.
validation-email-taken = هذا البريد مستخدم لشخص آخر في المدرسة.
validation-role-exists = لدى هذا الشخص هذا الدور أو دعوة إليه بالفعل.
validation-window-invalid = يجب أن يكون تاريخ الانتهاء بعد تاريخ البداية.

## Students and families (feature 002, user story 1): enrolment, the record and the guardians

students-new-title = تسجيل طالب
students-edit-title = تعديل بيانات الطالب
students-tabs-label = أقسام سجل الطالب
students-tab-overview = نظرة عامة
students-follow-up = المتابعة
students-record-data = البيانات
students-tile-attendance = الحضور
students-tile-timetable = الجدول
students-tile-progress = الحفظ
students-tile-presence = استدعاء
students-tab-guardians = أولياء الأمور
students-search-before-add = ابحث قبل الإضافة
students-search-label = ابحث بالاسم أو الرقم المدرسي
students-search-none = لا نتائج مطابقة. تابع بتسجيل الطالب الجديد.
students-search-students = طلاب مسجّلون
students-search-people = أولياء أمور وأشخاص في المدرسة
students-section-student = بيانات الطالب
students-section-guardians = أولياء الأمور
students-field-sex = الجنس
students-field-dob = تاريخ الميلاد
students-field-school-number = الرقم المدرسي
students-school-number-help = اتركه فارغًا ليُولَّد تلقائيًا.
students-field-adult = طالب بالغ
students-adult-help = الطالب البالغ هو جهة الاتصال والدافع لنفسه، ولا يحتاج إلى وليّ أمر.
students-field-status = حالة التسجيل
students-submit-enrol = تسجيل الطالب
students-submit-save = حفظ التعديلات
students-created = تم تسجيل الطالب.
students-detail-school-number = الرقم المدرسي
students-detail-name = الاسم
students-detail-latin = الاسم بالحروف اللاتينية
students-detail-sex = الجنس
students-detail-dob = تاريخ الميلاد
students-detail-age = العمر
students-detail-age-years =
    { $count ->
        [zero] { $years } سنة
        [one] سنة واحدة
        [two] سنتان
        [few] { $years } سنوات
        [many] { $years } سنة
       *[other] { $years } سنة
    }
students-detail-since = { $status } منذ
guardians-first = وليّ الأمر الأول
students-detail-status = الحالة
students-detail-account = حساب الدخول
students-account-none = لا يوجد حساب
students-status-since = منذ { $date }
students-edit-action = تعديل البيانات
students-reason-help = اكتب سبب التعديل. وهو مطلوب إذا غيّرت غير الاسم.
students-conflict-duplicate = يوجد طالب بالاسم نفسه أو باسم قريب جدًا وتاريخ الميلاد نفسه:
students-conflict-phone = هذا الرقم مسجّل لوليّ أمر آخر:
students-conflict-hint = لم يُحفظ شيء بعد. أكّد ثم أعد الإرسال.
students-confirm-distinct = ليسا الشخص نفسه
students-confirm-phone = أؤكد أن هذا الرقم يشترك فيه أكثر من وليّ أمر
students-warning-dob = عمر الطالب غير معتاد. راجع تاريخ الميلاد.
students-warning-email = بريد وليّ الأمر مستخدم لشخص آخر في المدرسة، فلم يُحفظ.
students-warning-phone = لوليّ الأمر رقم مسجّل أصلًا، فلم يُغيَّر.
students-validation-dob = يجب أن يكون تاريخ الميلاد بين عام 1930 واليوم.
students-validation-number = الرقم المدرسي من حرف إلى عشرين حرفًا: أرقام أو حروف لاتينية أو نقطة أو شرطة أو خط مائل.
guardians-section-n = وليّ الأمر { $number }
guardians-section-hint = اترك الأقسام التي لا تحتاجها فارغة.
guardians-add-title = إضافة وليّ أمر
guardians-add-action = إضافة وليّ أمر
guardians-add-submit = إضافة
guardians-added = تمت إضافة وليّ الأمر.
guardians-empty = لا يوجد وليّ أمر مرتبط بهذا الطالب.
guardians-field-relationship = الصلة
guardians-field-phone = رقم الهاتف
guardians-phone-help = بالصيغة المحلية أو الدولية.
guardians-field-language = لغة المراسلة
guardians-flags-label = خيارات الارتباط
guardians-flag-attendance = يستلم إشعارات الحضور
guardians-flag-charges = يرى الرسوم
guardians-flag-payer = الدافع
guardians-flag-yes = نعم
guardians-flag-no = لا
guardians-verify = تحقّقتُ من الهوية في المكتب
guardians-verify-document = الوثيقة التي اطّلعتُ عليها
guardians-verified-by = { $document }، بواسطة { $name }
guardians-existing-note = وليّ أمر مسجّل: { $name }
guardians-person-note = شخص مسجّل في المدرسة: { $name }
guardians-register-child = تسجيل طالب لهذا الولي
guardians-use-for-student = إضافته إلى هذا الطالب
guardians-same-person = هل هي نفس الشخص؟
guardians-search-label = ابحث عن وليّ أمر أو شخص في المدرسة
guardians-search-none = لا أحد بهذا الاسم. أدخل وليّ الأمر كشخص جديد.
guardians-priority-label = أولوية الاتصال { $number }
guardians-children-count =
    { $count ->
        [zero] لا طلاب
        [one] طالب واحد
        [two] طالبان
        [few] { $count } طلاب
        [many] { $count } طالبًا
       *[other] { $count } طالب
    }
## Students and families (feature 002): the directory, the call sheet and the family views (user story 2)

students-directory-title = الطلاب
students-directory-search-label = ابحث باسم الطالب أو وليّ الأمر أو الرقم المدرسي
students-directory-search-label-contact = ابحث باسم الطالب أو وليّ الأمر أو رقم هاتفه أو الرقم المدرسي
students-filter-status-label = حالة الطالب
students-filter-current = الحاليون
students-filter-archived = المؤرشفون
students-filter-all = الكل
students-filter-attention-label = يحتاج إلى متابعة
students-filter-attention-any = كل الطلاب
students-filter-apply = تطبيق
students-list-label = قائمة الطلاب
students-row-guardian = { $relationship }: { $name }
students-via-name = عبر: { $relationship } { $name }
students-via-phone = عبر رقم: { $relationship } { $name }
students-empty-office = لا طلاب بعد. ابدأ بتسجيل أول طالب.
students-empty-teacher = لا طلاب في مجموعاتك بعد.
students-empty-query = لا نتائج مطابقة لـ«{ $q }».
students-empty-hint = جرّب جزءًا من الاسم من غير تشكيل، أو آخر أرقام هاتف وليّ الأمر.
students-empty-filter = لا طلاب بهذه الحالة.
students-more = عرض المزيد
attention-no-guardian = بلا وليّ أمر
attention-no-phone = بلا رقم
attention-unverified-phone = رقم غير موثّق
attention-unverified-link = صلة غير موثّقة
attention-no-payer = بلا دافع
call-action = اتصال
call-action-aria = الاتصال بـ{ $name }
call-sheet-title = الاتصال بوليّ الأمر
call-sheet-who = { $relationship } — { $name }
call-sheet-close = إغلاق
call-no-number = لا رقم مسجّل
guardians-directory-title = أولياء الأمور
guardians-directory-search-label = ابحث باسم وليّ الأمر
guardians-directory-search-label-contact = ابحث باسم وليّ الأمر أو رقم هاتفه
guardians-directory-empty = لا أولياء أمور مطابقون.
guardians-directory-list-label = قائمة أولياء الأمور
guardians-identity-verified = الهوية موثّقة
guardians-identity-unverified = الهوية غير موثّقة
family-not-enrolled = غير مسجّل
family-child-history-only = هذا الطالب غير مسجّل حاليًا، ولذلك يظهر سجلّه التاريخي فقط.

## Students and families (feature 002, user story 3): importing a roster from a spreadsheet

import-action = استيراد
import-title = استيراد قائمة الطلاب
import-intro = اختر ملف CSV أو XLSX يحتوي على طلابك. يُقرأ الملف على جهازك، ولا يُنشأ أي سجل قبل أن تؤكد.
import-open-banner = يوجد استيراد مفتوح: { $file }
import-open-resume = فتح الاستيراد
import-file-label = الملف
import-file-choose = اختيار ملف
import-file-empty = لم يُختر ملف
import-file-help = اختر ملف Excel ‏(XLSX) أو CSV. سنقرأ الورقة الأولى فقط، حتى { $max } صف.
import-file-type-error = اختر ملف CSV أو XLSX.
import-file-size-error = حجم الملف أكبر من 5 ميغابايت. احذف الصفوف والأعمدة الفارغة أو قسّمه.
import-mapping-title = ربط الأعمدة
import-mapping-hint = اقترحنا الربط من عناوين الأعمدة. راجع كل عمود قبل المتابعة.
import-mapping-read = عدد الصفوف المقروءة: { $n }
import-mapping-none = غير موجود في الملف
import-field-student-name-ar = اسم الطالب (بالعربية)
import-field-student-name-latin = اسم الطالب (بالحروف اللاتينية)
import-field-student-date-of-birth = تاريخ الميلاد
import-field-student-sex = الجنس
import-field-student-school-number = الرقم المدرسي
import-field-student-enrolled-on = تاريخ التسجيل
import-field-student-adult-learner = متعلّم بالغ
import-guardian-section = وليّ الأمر { $slot }
import-field-guardian-name-ar = الاسم (بالعربية)
import-field-guardian-name-latin = الاسم (بالحروف اللاتينية)
import-field-guardian-relationship = صلة القرابة
import-field-guardian-phone = رقم الهاتف
import-field-guardian-email = البريد الإلكتروني
import-field-guardian-is-payer = يدفع الرسوم
import-phone-ignored = يُتجاهل عمود الهاتف ولا يُحفظ منه شيء، لأنك لا تملك صلاحية رؤية بيانات الاتصال.
import-date-format-label = طريقة كتابة التواريخ
import-date-format-auto = تلقائي (تُعلَّم التواريخ الملتبسة)
import-date-format-dmy = يوم / شهر / سنة
import-date-format-mdy = شهر / يوم / سنة
import-date-format-ymd = سنة / شهر / يوم
import-start = رفع وتحليل
import-progress-upload = رُفع من الصفوف: { $done } من { $total }
import-progress-analyse = جارٍ تحليل الصفوف…
import-progress-apply = عولج من الصفوف: { $done } من { $total }
import-error-open = يوجد استيراد مفتوح. أكمله أو ألغِه أولًا.
import-error-large = عدد صفوف الملف أكبر مما يحتمله استيراد واحد.
import-error-unreadable = تعذّرت قراءة الملف. جرّب ملف Excel ‏(XLSX)، أو ملف CSV بترميز UTF-8 أو Windows-1256.
import-error-failed = تعذّر إكمال العملية. أعد المحاولة.
import-history-title = عمليات الاستيراد السابقة
import-history-empty = لا توجد عمليات استيراد بعد.
import-history-by = { $name } · { $date }
import-history-counts = الطلاب المنشأون: { $students } · أولياء الأمور: { $guardians }
import-status-uploading = قيد الرفع
import-status-analysed = للمراجعة
import-status-applying = قيد التطبيق
import-status-completed = مكتمل
import-status-cancelled = ملغى
import-batch-title = الاستيراد: { $file }
import-uploading-note = لم يكتمل رفع الملف. ألغِ هذا الاستيراد ثم اختر الملف من جديد.
import-summary = { $ready } جاهز · { $review } للمراجعة · { $error } بها أخطاء
import-preview-title = المعاينة
import-preview-hint = لم يُنشأ أي سجل بعد. اتخذ قرارًا في الصفوف المعلَّمة ثم أكّد.
import-filter-label = عرض الصفوف
import-filter-all = الكل
import-filter-review = للمراجعة
import-filter-error = الأخطاء
import-col-file = الملف
import-col-row = الصف
import-col-student = الطالب
import-col-status = الحالة
import-col-issues = ملاحظات
import-col-decision = القرار
import-decision-none = اختر
import-decision-default = إنشاء
import-decision-create = إنشاء رغم ذلك
import-decision-skip = تخطّي
import-decision-label = القرار في الصف { $row }
import-rows-more = عرض مزيد من الصفوف
import-rows-empty = لا توجد صفوف للعرض.
import-rows-label = صفوف الملف
import-undecided =
    { $count ->
        [zero] كل الصفوف محسومة.
        [one] بقي صف واحد يحتاج إلى قرار.
        [two] بقي صفّان يحتاجان إلى قرار.
        [few] بقيت { $count } صفوف تحتاج إلى قرار.
        [many] بقي { $count } صفًا يحتاج إلى قرار.
       *[other] بقي { $count } صف يحتاج إلى قرار.
    }
import-confirm-open = تأكيد الاستيراد
import-confirm-title = تأكيد الاستيراد
import-confirm-body = عدد الطلاب الذين سيُنشؤون: { $create }. عدد الصفوف المتخطّاة: { $skip }. تُتخطّى الصفوف التي بها أخطاء. بعد ذلك تُعدَّل السجلات المنشأة من صفحاتها.
import-confirm-yes = إنشاء السجلات
import-cancel-open = إلغاء الاستيراد
import-cancel-title = إلغاء الاستيراد
import-cancel-body = لم يُنشأ أي سجل. وستُمحى البيانات المرفوعة.
import-cancel-yes = إلغاء الاستيراد
import-resume = متابعة
import-applying-note = يجري تطبيق الاستيراد. يمكنك المغادرة والمتابعة لاحقًا من أي جلسة.
import-done-title = اكتمل الاستيراد
import-cancelled-note = أُلغي الاستيراد. لم يُنشأ أي سجل ومُحيت البيانات المرفوعة.
import-purged-note = مُحيت البيانات المرفوعة عند انتهاء الاستيراد، وبقيت النتائج فقط.
import-outcome-pending = بالانتظار
import-outcome-created = أُنشئ
import-outcome-skipped = تُخطّي
import-outcome-failed = فشل
import-row-status-pending = لم يُحلَّل
import-row-status-ready = جاهز
import-row-status-needs-review = يحتاج مراجعة
import-row-status-error = خطأ
import-count-students = الطلاب المنشأون
import-count-guardians = أولياء الأمور المنشأون
import-count-linked = أولياء الأمور المربوطون
import-count-links = الروابط المنشأة
import-count-skipped = الصفوف المتخطّاة
import-count-failed = الصفوف الفاشلة
import-issue-name-missing = الاسم ناقص.
import-issue-dob-invalid = تاريخ الميلاد ليس تاريخًا صحيحًا.
import-issue-dob-ambiguous = يحتمل تاريخ الميلاد تاريخين. اختر طريقة كتابة التواريخ وأعد الرفع، أو تخطَّ هذا الصف.
import-issue-dob-serial = تاريخ الميلاد رقم مجرد وليس تاريخًا. نسّق العمود كتواريخ في الجدول.
import-issue-sex-invalid = الجنس ناقص أو غير معروف.
import-issue-phone-invalid = رقم هاتف غير صالح.
import-issue-relationship-invalid = صلة قرابة غير معروفة.
import-issue-enrolled-on-invalid = تاريخ التسجيل غير صالح أو في المستقبل.
import-issue-school-number-invalid = في الرقم المدرسي رموز غير مسموحة.
import-issue-school-number-taken = هذا الرقم المدرسي مستعمل لطالب آخر.
import-issue-school-number-in-file = الرقم المدرسي نفسه في الصف { $row }.
import-issue-no-guardian = ليس للطالب وليّ أمر، والقاصر يحتاج إلى واحد.
import-issue-dob-implausible = العمر غير معتاد لطالب.
import-issue-possible-duplicate = ربما هو الطالب نفسه: { $name }.
import-issue-duplicate-in-file = الطالب نفسه في الصف { $row }.
import-issue-phone-shared = رقم وليّ الأمر مستعمل لوليّ آخر أيضًا. قرّر هل هما شخصان مختلفان.
import-issue-phone-name-mismatch = الرقم لوليّ الأمر { $name }، لكن الاسم مختلف.
import-issue-email-in-use = بريد إلكتروني مستعمل عند شخص آخر، لذلك يُنشأ وليّ الأمر دونه.
import-proposal-student-existing = يبدو أنه الطالب الموجود { $name }.
import-proposal-guardian-create = وليّ الأمر { $slot }: يُنشأ وليّ أمر جديد.
import-proposal-guardian-link-existing = وليّ الأمر { $slot }: يُربط بوليّ الأمر الموجود { $name }.
import-proposal-guardian-link-in-file = وليّ الأمر { $slot }: وليّ الأمر نفسه في الصف { $row }.
import-proposal-guardian-create-shared = وليّ الأمر { $slot }: يُنشأ وليّ أمر جديد (الرقم مشترك).
audit-action-import-started = بدء استيراد
audit-action-import-confirmed = تأكيد استيراد
audit-action-import-completed = اكتمال استيراد
audit-action-import-cancelled = إلغاء استيراد

## Context switching, ending roles, account and audit: additions of user stories 4 and 5

account-session-client-web = متصفّح الويب
account-session-client-android = تطبيق أندرويد
account-session-client-ios = تطبيق آيفون
account-session-client-mcp = مساعد ذكي (MCP)
account-mcp-title = رموز الوصول للمساعد الذكي (MCP)
account-mcp-help = أنشئ رمز وصول خاصًا بدور المدير لربط مساعدك الذكي بمدرسة واحدة. يُعرض الرمز مرّة واحدة فقط عند إنشائه ويمكنك إلغاؤه في أي وقت.
account-mcp-school = المدرسة
account-mcp-label = اسم الرمز
account-mcp-label-placeholder = مثلًا: Claude Desktop
account-mcp-expiry = الصلاحية (بالأيام)
account-mcp-create = إنشاء رمز وصول
account-mcp-revoke = إلغاء الرمز
account-mcp-created-notice = تمّ إنشاء الرمز. انسخه الآن، فلن يُعرض مرّة أخرى:
account-mcp-revoked-notice = تمّ إلغاء رمز الوصول.
account-mcp-expires = ينتهي في
account-mcp-empty = لا توجد رموز وصول نشطة.
validation-mcp-token-label = أدخل اسمًا واضحًا للرمز (حتى 80 حرفًا).
validation-mcp-token-expiry = اختر مدّة صلاحية بين يوم واحد و365 يومًا.
validation-language-unavailable = هذه اللغة غير متاحة في مدارسك. اختر لغة من القائمة.
validation-appearance-invalid = اختر مظهرًا من القائمة: حسب الجهاز أو فاتح أو داكن.
validation-end-date-invalid = لا يجوز أن يكون تاريخ الانتهاء في المستقبل أو قبل بداية الدور.
membership-end-not-active = لا يمكن إنهاء هذا الدور لأنه ليس نشِطًا.
audit-filter-submit = تصفية
audit-filter-clear = مسح التصفية
audit-person-any = كل الأشخاص
audit-action-any = كل الإجراءات
audit-actor-unknown = غير معروف
audit-action-invitation-created = إنشاء دعوة
audit-action-invitation-resent = إعادة إرسال دعوة
audit-action-invitation-accepted = قبول دعوة
audit-action-sessions-revoked = إنهاء جلسات
audit-action-person-updated = تعديل بيانات شخص
audit-field-status = الحالة
audit-field-ends-on = تاريخ الانتهاء
audit-field-role = الدور
audit-field-revoked-sessions = الجلسات المنتهية
audit-change-set = { $name }: { $to }
audit-change-from-to = { $name }: من { $from } إلى { $to }

## User stories 6 and 7: sensitive permissions, support grants and the operator console

admin-nav-label = أقسام الإدارة
grants-intro = الصلاحيات الحسّاسة منفصلة، ولا يملك أحد منها شيئًا تلقائيًا إلا ما تمنحه المدرسة. تسري الصلاحية في الطلب التالي للشخص.
grant-ends-help = اليوم الأول الذي لا تسري فيه الصلاحية. اتركه فارغًا إن لم تكن لها نهاية.
grant-revoke-body = ستسقط الصلاحية عن صاحبها في طلبه التالي، ويُسجَّل السبب في سجلّ التدقيق.
grant-state-active = سارية
grant-state-expired = منتهية
grant-state-revoked = مُبطلة
grant-scoped = مقيّدة بمجموعة واحدة
grant-detail-reason = السبب: { $reason }
grant-detail-by = منحها { $name } في { $date }
grant-detail-by-default = مُنحت مع الدور في { $date }
grant-detail-ends = تنتهي في { $date }
grant-detail-revoked = أُبطلت في { $date }: { $reason }
grant-error-membership-ended = انتهى دور هذا الشخص، فلا يمكن منحه صلاحية.
grant-error-not-applicable = هذه الصلاحية لا تنطبق على دور هذا الشخص.
grant-error-ends-past = يجب أن يكون تاريخ الانتهاء في المستقبل.
grant-error-already-granted = يملك الشخص هذه الصلاحية بالفعل.
grant-error-not-active = هذه الصلاحية منتهية أو مُبطلة من قبل.
audit-field-permission = الصلاحية
audit-field-route = جهة المنح
audit-field-ends-at = تاريخ الانتهاء
audit-field-operator = مسؤول المنصّة
audit-field-starts-at = البداية
audit-route-manage-roles = إدارة الأدوار
audit-route-cover-desk = مكتب التغطية
support-audit-link = عرض سجلّ وصول الدعم
ops-title = وحدة تحكم المنصّة
ops-brand = منبتنا
ops-person = المشغّل
ops-account = الحساب
ops-school-about = المدرسة
ops-health-title = صحة المدرسة (آخر 30 يوما)
ops-health-email-sent = رسائل بريد أُرسلت
ops-health-email-failed = رسائل بريد فشلت
ops-health-push-sent = إشعارات أُرسلت
ops-health-push-failed = إشعارات فشلت
ops-health-queued = مهام في الانتظار
ops-health-stuck = مهام متوقفة
ops-nav-label = أقسام وحدة التحكم
ops-nav-schools = المدارس
ops-nav-usage = الاستهلاك
ops-nav-push = الإشعارات الفورية
ops-push-title = مراقبة الإشعارات الفورية
ops-push-intro = أرقام مجمعة فقط: حالة الإرسال، والأجهزة المتاحة، ومعدل الفتح. بدون أسماء أو بيانات اتصال أو محتوى رسائل.
ops-push-period = الفترة
ops-push-days-1 = آخر 24 ساعة
ops-push-days-7 = آخر 7 أيام
ops-push-days-30 = آخر 30 يوماً
ops-push-school = المدرسة
ops-push-all-schools = جميع المدارس
ops-push-apply = تطبيق
ops-push-kpis-title = ملخص
ops-push-kpi-sent = مُرسلة
ops-push-kpi-opened = مفتوحة (نسبة النقر)
ops-push-kpi-failed = فاشلة
ops-push-kpi-expired = أجهزة منتهية الصلاحية
ops-push-kpi-skipped = متخطاة
ops-push-kpi-stuck = عالقة في القائمة
ops-push-reach-title = إمكانية الوصول حسب الدور
ops-push-funnel-title = تفصيل الإرسال حسب الحدث والقناة
ops-push-col-role = الدور
ops-push-col-members = الأعضاء النشطون
ops-push-col-reachable = لديهم جهاز نشط
ops-push-col-fcm = Android
ops-push-col-apns = iPhone
ops-push-col-web = الويب
ops-push-col-event = الحدث
ops-push-col-category = الفئة
ops-push-col-channel = القناة
ops-push-col-sent = مُرسلة
ops-push-col-opened = مفتوحة (نسبة النقر)
ops-push-col-failed = فاشلة
ops-push-col-expired = منتهية
ops-push-col-skipped = متخطاة
ops-push-empty = لا توجد بيانات إشعارات لهذا الاختيار.
ops-schools-title = المدارس
ops-schools-intro = بيانات وصفية للمدارس فقط. للاطلاع على سجلات مدرسة افتح دخولاً من صفحتها، وتُبلَّغ المدرسة.
ops-schools-empty = لا توجد مدارس.
ops-schools-search = ابحث باسم المدرسة
ops-status-provisioning = قيد الإعداد
ops-status-active = نشطة
ops-status-suspended = موقوفة
ops-status-closed = مغلقة
ops-support-none = لا يوجد وصول دعم
ops-school-detail-slug = المعرّف
ops-school-detail-status = الحالة
ops-school-detail-created = تاريخ الإنشاء
ops-school-no-grant = لا يمكنك الاطّلاع على سجلّات هذه المدرسة. على المدرسة أن تمنحك وصول دعم محدّد المدة لغرض معلن.
ops-back = العودة إلى المدارس
android-report-my-absence = الإبلاغ عن غيابي
android-family-records = ملفات الأبناء
android-my-school-record = ملفّي المدرسي
android-own-staff-record = ملفّي الوظيفي
android-school-work-unavailable = تعذّر تحميل هذه الصفحة.
ops-usage-title = استهلاك الخدمة
ops-usage-intro = الحدود المجانية اليومية. يظهر تنبيه عند ٧٠٪ أو أكثر من أي حدّ، وهو الإشارة إلى قرار الترقية.
ops-usage-col-metric = المقياس
ops-usage-col-day = اليوم
ops-usage-col-value = الرقم
ops-usage-col-limit = الحدّ المجاني
ops-usage-col-percent = النسبة
ops-usage-col-status = الحالة
ops-usage-alert = تنبيه
ops-usage-ok = ضمن الحدّ
ops-usage-none = لا توجد أرقام بعد
ops-usage-alert-banner = بلغ استهلاك «{ $metric }» نسبة { $percent }٪ من الحدّ المجاني.
ops-usage-percent = { $percent }٪
ops-metric-worker-requests = طلبات العامل
ops-metric-hyperdrive-queries = استعلامات قاعدة البيانات
ops-metric-emails-sent = الرسائل المرسلة
ops-metric-queue-ops = عمليات الطابور
area-tuition-title = الرسوم الدراسية
area-tuition-empty = متابعة الرسوم غير متاحة في هذا الإصدار.
area-pay-title = رواتب المعلّمين
area-pay-empty = متابعة أجور المعلّمين غير متاحة في هذا الإصدار.
area-back = رجوع إلى الرئيسية

## Staff, groups and timetable: foundation and calendar (feature 003)
action-edit = تعديل
problem-slot-clash = هذا الموعد يتعارض مع حجز قائم للمجموعة أو القاعة أو المعلّم.
problem-teacher-not-assigned = المعلّم غير مكلّف بهذه المجموعة. كلّفه بها أولًا.
problem-outside-teaching-days = هذا اليوم ليس من أيام التدريس في برنامج المجموعة.
problem-stale-revision = غيّر شخص آخر هذه الحصة بعد أن فتحتها. أعد تحميل الصفحة ثم حاول مرة أخرى.
problem-timetable-stale = تغيّر الجدول بعد المعاينة. راجع المعاينة من جديد قبل النشر.
problem-capacity-exceeded = عدد الطلاب سيتجاوز سعة المجموعة. اكتب سببًا للمتابعة.
problem-group-in-use = لا يمكن أرشفة المجموعة لأن لها حصصًا من اليوم فصاعدًا.
problem-session-not-editable = لا يمكن تعديل هذه الحصة لأنها بدأت أو أُنجزت أو أُقفلت.
problem-session-has-marks = لا يمكن إلغاء هذه الحصة لأن لها علامات في سجل الحضور.
problem-term-has-taught-sessions = لا يمكن تقصير الفصل لأن فيه حصصًا أُنجزت خارج التواريخ الجديدة.
problem-teacher-inactive = المعلّم غير نشط في هذا التاريخ.
problem-draft-exists = توجد مسودة جدول مفتوحة. انشرها أو احذفها قبل إنشاء مسودة أخرى.
problem-not-a-draft = هذا العنصر لم يعد مسودة، ولا يمكن تعديله.
problem-timetable-started = بدأ سريان هذا الجدول ولا يمكن سحبه.
problem-timetable-overlap = تتداخل فترة هذا الجدول مع جدول منشور آخر من النوع نفسه.
problem-enrolment-overlap = للطالب عضوية أخرى في هذه المجموعة تتداخل مع التواريخ المُدخلة.
problem-publication-blocked = لا يمكن النشر قبل معالجة البنود المانعة المعروضة.
problem-page-body = ارجع إلى الصفحة السابقة وراجع المعلومات ثم حاول مرة أخرى.
session-status-scheduled = مجدولة
session-status-changed = معدّلة
session-status-cancelled = ملغاة
session-status-taught = منجزة
sched-empty-years = لم تُضف أي سنة دراسية بعد.
sched-empty-terms = لا توجد فصول في هذه السنة بعد.
sched-empty-exceptions = لا توجد عطل أو إغلاقات.
sched-empty-programmes = لم يُضف أي برنامج بعد.
sched-empty-rooms = لم تُضف أي قاعة بعد.
sched-empty-staff = لا يوجد موظفون مطابقون.
sched-empty-assignments = لا يوجد معلّمون مكلّفون بهذه المجموعة.
sched-empty-groups = لا توجد مجموعات.
sched-empty-roster = لا يوجد طلاب في هذه المجموعة في هذا التاريخ.
sched-empty-history = لا يوجد سجل بعد.
sched-empty-timetables = لم يُنشأ أي جدول بعد.
sched-empty-slots = لا توجد حصص في هذا اليوم.
sched-empty-sessions = لا توجد حصص في هذه الفترة.
sched-empty-changes = لا توجد تغييرات في انتظار النشر.
sched-reason-hint = اكتب سببًا من ثلاثة أحرف على الأقل. يُحفظ في سجل التدقيق.
calendar-title = التقويم والبنية
calendar-tabs-label = أقسام التقويم
calendar-tab-years = السنوات والفصول
calendar-tab-exceptions = العطل والإغلاق
calendar-tab-programmes = البرامج
calendar-tab-rooms = القاعات
calendar-range = من { $from } حتى { $to }
calendar-label = الاسم
calendar-first-day = أول يوم
calendar-last-day = حتى (آخر يوم)
calendar-year-add = إضافة سنة دراسية
calendar-terms = الفصول
calendar-term-add = إضافة فصل
calendar-exceptions-help = تبقى العطلة أو الإغلاق مسودة إلى أن تُنشر من صفحة المسودات.
calendar-exception-add = إضافة عطلة أو إغلاق
calendar-exception-draft = حفظ كمسودة
calendar-exception-kind = النوع
calendar-exception-programme = البرنامج
calendar-all-programmes = كل البرامج
calendar-kind-holiday = عطلة
calendar-kind-closure = إغلاق
calendar-status-draft = مسودة
calendar-status-published = منشورة
calendar-status-withdrawn = مسحوبة
calendar-exception-discard = حذف المسودة
calendar-exception-discard-title = حذف هذه المسودة؟
calendar-exception-discard-body = لن تتأثر أي حصة. يبقى السبب في سجل التدقيق.
calendar-programme-add = إضافة برنامج
calendar-programme-name = اسم البرنامج
calendar-programme-days = أيام التدريس
calendar-programme-days-help = اترك الكل بلا تحديد لاعتماد أيام المدرسة المعتادة، أي كل الأيام عدا العطلة الأسبوعية.
calendar-programme-default = أيام المدرسة المعتادة
calendar-programme-enabled = البرنامج مفعّل
calendar-programme-enabled-help = البرنامج المعطّل لا يقبل مجموعات جديدة وتستمر مجموعاته الحالية.
calendar-programme-disabled = معطّل
calendar-room-add = إضافة قاعة
calendar-room-name = اسم القاعة
calendar-room-campus = المقر
calendar-room-no-campus = بلا مقر
calendar-room-archived = مؤرشفة
calendar-notice-year-added = أُضيفت السنة الدراسية.
calendar-notice-year-saved = حُفظت السنة الدراسية.
calendar-notice-term-added = أُضيف الفصل.
calendar-notice-term-saved = حُفظ الفصل.
calendar-notice-exception-drafted = حُفظت مسودة العطلة أو الإغلاق.
calendar-notice-exception-saved = حُفظت المسودة.
calendar-notice-exception-discarded = حُذفت المسودة.
calendar-notice-programme-added = أُضيف البرنامج.
calendar-notice-programme-saved = حُفظ البرنامج.
calendar-notice-room-added = أُضيفت القاعة.
calendar-notice-room-saved = حُفظت القاعة.
calendar-notice-room-archived = أُرشفت القاعة.
calendar-error-date-invalid = أدخل تاريخًا صحيحًا.
calendar-error-range-order = يجب ألا يسبق آخر يوم أول يوم.
calendar-error-term-overlap = يتداخل هذا الفصل مع فصل آخر في المدرسة.
calendar-error-term-outside-year = يجب أن يقع الفصل ضمن تواريخ السنة الدراسية.
calendar-error-year-excludes-terms = بعض فصول السنة ستقع خارج التواريخ الجديدة.
calendar-error-label-taken = يوجد عنصر بهذا الاسم.
calendar-error-name-taken = يوجد عنصر فعّال بهذا الاسم.
calendar-error-kind-invalid = اختر عطلة أو إغلاقًا.
calendar-error-days-invalid = اختر أيامًا صحيحة من الأسبوع.

staff-title = الموظفون
staff-list-label = قائمة الموظفين
staff-add = إضافة موظف
staff-add-title = إضافة موظف
staff-search-label = ابحث بالاسم
staff-filter-kind = النوع
staff-filter-all-kinds = كل الأنواع
staff-filter-on = نشط في تاريخ
staff-kind-regular = دائم
staff-kind-occasional = عرضي
staff-kind-external = خارجي
staff-kind-label = نوع العمل
staff-title-label = المسمّى الوظيفي
staff-starts-label = تاريخ البدء
staff-ends-label = حتى (آخر يوم عمل)
staff-ends-help = مطلوب للموظف العرضي والخارجي.
staff-person-section = الشخص
staff-person-search-label = ابحث عن شخص من المدرسة
staff-person-existing = شخص مسجّل في المدرسة
staff-person-new = شخص جديد
staff-person-new-help = اختر شخصًا مسجّلًا أو اترك الاختيار فارغًا وأدخل بيانات شخص جديد.
staff-dates-open = منذ { $from }
staff-dates-range = من { $from } حتى { $to }
staff-ended-chip = انتهى
staff-leaving-chip = ينتهي قريبًا
staff-no-account = بلا حساب
staff-roles-label = الأدوار في النظام
staff-groups-label = المجموعات الحالية
staff-no-groups = لا توجد مجموعات
staff-other-employees = موظفون آخرون
staff-detail-kind = النوع
staff-detail-title = المسمّى
staff-detail-dates = مدة العمل
staff-detail-roles = الأدوار
staff-detail-ended-reason = سبب الانتهاء
staff-detail-none = –
staff-tab-overview = نظرة عامة
staff-tab-groups = المجموعات
staff-tab-availability = أوقات التفرّغ
staff-group-current = حالي
staff-group-ended = منتهٍ
staff-group-since = منذ { $from }
staff-group-range = من { $from } حتى { $to }
staff-group-pupils =
    { $count ->
        [zero] لا طلاب
        [one] طالب واحد
        [two] طالبان
        [few] { $count } طلاب
        [many] { $count } طالبًا
       *[other] { $count } طالب
    }
staff-assignments = التكليف بالمجموعات
staff-change = تعديل البيانات
staff-end = إنهاء العمل
staff-end-title = إنهاء عمل هذا الموظف؟
staff-end-body = يُنهى تكليفه بالمجموعات في اليوم التالي لآخر يوم عمل. تبقى الحصص اللاحقة باسمه وتظهر في قائمة الحصص التي تحتاج إلى معلّم.
staff-end-date = آخر يوم عمل
staff-availability = أوقات التفرّغ الأسبوعية
staff-availability-help = اترك الجدول فارغًا إن لم تُحدَّد أوقات التفرّغ؛ لن تظهر عندئذٍ أي تحذيرات.
staff-availability-day = اليوم
staff-availability-from = من
staff-availability-to = إلى
staff-availability-none = لم تُحدَّد أوقات التفرّغ.
staff-availability-save = حفظ أوقات التفرّغ
staff-availability-drag = اسحب فوق ساعات فارغة لإضافة وقت. المس وقتًا لتعديله.
staff-availability-times = أوقات بالأرقام
staff-availability-copy = نسخ إلى أيام أخرى
staff-availability-delete = حذف
staff-availability-unsaved = تغييرات غير محفوظة
staff-availability-discard = تراجع
staff-availability-hold = اضغط مطولًا ثم اسحب لإضافة وقت. المس وقتًا لتعديله.
staff-availability-add = إضافة وقت
staff-availability-edit = تعديل الوقت
staff-contact = رقم الهاتف
staff-contact-none = لا يوجد رقم مسجّل.
staff-contact-verified = موثّق
staff-contact-unverified = غير موثّق
staff-contact-field = رقم الهاتف
staff-contact-help = بالصيغة المحلية أو الدولية. يبقى الرقم القديم في السجل.
staff-contact-reason = سبب تغيير الرقم
staff-contact-save = حفظ الرقم
staff-planned-end-reason = مدة محددة عند الإضافة
staff-notice-added = أُضيف الموظف.
staff-add-without-login = إضافة دون تسجيل الدخول
staff-access-role = دور الوصول إلى التطبيق
staff-access-help = اختر دورًا لإرسال دعوة إلى البريد الإلكتروني لهذا الشخص.
staff-invite-submitted = أُضيف الموظف وأُرسلت الدعوة.
staff-invite-held = أُضيف الموظف. ستُرسل الدعوة لاحقًا لأن حدّ الرسائل اليومي استُنفد.
staff-invite-unconfirmed = أُضيف الموظف، لكن لم يتأكد إرسال الدعوة. راجع الدعوة الحالية وأعد إرسالها عند الحاجة.
staff-invite-replayed = الموظف مضاف بالفعل. راجع حالة الدعوة الحالية قبل إعادة إرسالها.
staff-invite-review = مراجعة الدعوة
staff-notice-saved = حُفظت بيانات الموظف.
staff-notice-ended = انتهى عمل الموظف. عدد الحصص اللاحقة التي تحتاج إلى معلّم: { $count }.
staff-left-sessions = { $count } من الحصص القادمة ما زالت باسم هذا المعلّم وتحتاج إلى معلّم. تعرض القائمة ما بين { $from } و{ $to }.
staff-left-sessions-show = عرض الحصص
staff-no-assignments = لم يُكلَّف بأي مجموعة بعد.
staff-assign-group = تكليف بمجموعة
staff-notice-availability = حُفظت أوقات التفرّغ.
staff-notice-contact = حُفظ رقم الهاتف.
staff-error-end-required = تاريخ الانتهاء مطلوب للموظف العرضي والخارجي.
staff-error-end-order = يجب أن يكون آخر يوم بعد تاريخ البدء.
staff-error-end-later = لا يمكن تأخير نهاية العمل عن التاريخ المحدد سابقًا.
staff-error-end-before-start = لا يمكن أن تسبق نهاية العمل بدايته.
staff-error-start-locked = لا يتغيّر تاريخ بدء عمل بدأ فعلًا.
staff-error-overlap = لهذا الشخص مدة عمل أخرى تتداخل مع هذه التواريخ.
staff-error-window-day = اختر يومًا صحيحًا من الأسبوع.
staff-error-window-order = يجب أن يسبق وقت البدء وقت الانتهاء.
staff-error-window-overlap = تتداخل فترتان في اليوم نفسه.
staff-error-time-invalid = أدخل وقتًا صحيحًا بالصيغة 08:30.
staff-me-title = بياناتي
staff-me-help = هذه بياناتك أنت فقط، ولا ترى بيانات زملائك.

groups-title = المجموعات
groups-list-label = قائمة المجموعات
groups-add = إضافة مجموعة
groups-search-label = ابحث باسم المجموعة
groups-filter-term = الفصل
groups-filter-programme = البرنامج
groups-filter-all-terms = كل الفصول
groups-filter-all-programmes = كل البرامج
groups-filter-archived = إظهار المجموعات المؤرشفة
groups-field-programme = البرنامج
groups-field-term = الفصل
groups-field-label = اسم المجموعة
groups-field-capacity = السعة
groups-capacity-help = اختياري. هي تنبيه فقط: يمكن تجاوزها بسبب مكتوب.
groups-choose = اختر…
groups-teachers-label = المعلّمون
groups-count-plain = { $count } طالبًا
groups-col-students = التلاميذ
groups-count-of = { $count } من { $capacity }
groups-full-chip = ممتلئة
groups-archived-chip = مؤرشفة
groups-fact-programme = البرنامج
groups-fact-term = الفصل
groups-fact-capacity = السعة
groups-fact-today = الطلاب اليوم
groups-capacity-none = بلا حدّ
groups-notice-created = أُضيفت المجموعة.
groups-notice-saved = حُفظت بيانات المجموعة.
groups-notice-archived = أُرشفت المجموعة.
groups-notice-assigned = كُلّف المعلّم بالمجموعة.
groups-notice-assignment-ended = انتهى تكليف المعلّم.
groups-notice-added = أُضيف الطالب إلى المجموعة.
groups-notice-enrolment-ended = انتهت عضوية الطالب في المجموعة.
groups-notice-transferred = نُقل الطالب إلى المجموعة الجديدة.
groups-change = تعديل المجموعة
groups-archive = أرشفة المجموعة
groups-archive-title = أرشفة هذه المجموعة؟
groups-archive-body = لا يمكن أرشفة مجموعة لها حصص من اليوم فصاعدًا. تبقى القوائم والسجلات السابقة كما هي.
groups-teachers-section = المعلّمون
groups-assignment-open = { $name }: منذ { $from }
groups-assignment-range = { $name }: من { $from } حتى { $to }
groups-assignment-end = إنهاء التكليف
groups-end-from = أول يوم لا يشمله
groups-end-from-help = اليوم أو تاريخ لاحق. لا تتغيّر القوائم قبل هذا التاريخ.
groups-assign-title = تكليف معلّم
groups-assign-staff = المعلّم
groups-assign-from = يبدأ من
groups-assign-button = تكليف المعلّم
groups-roster-title = قائمة الطلاب
groups-roster-on = القائمة في تاريخ
groups-roster-show = عرض القائمة
groups-roster-count = { $count } طالبًا في { $date }
groups-add-student-title = إضافة طالب
groups-student-search = ابحث عن طالب
groups-student-field = الطالب
groups-add-from = ينضم من
groups-capacity-warning = المجموعة ممتلئة: فيها { $count } من { $capacity } في هذا التاريخ. اكتب سببًا إن أردت المتابعة.
groups-override-reason = سبب تجاوز السعة
groups-add-button = إضافة الطالب
groups-history-title = سجل العضوية
groups-membership-open = { $name }: منذ { $from }
groups-membership-range = { $name }: من { $from } حتى { $to }
groups-membership-transferred = انتقل من مجموعة أخرى
groups-membership-reason = السبب
groups-membership-override = سبب تجاوز السعة
groups-membership-end = إنهاء العضوية
groups-transfer = نقل
groups-transfer-title = نقل طالب إلى مجموعة أخرى
groups-transfer-from = المجموعة الحالية
groups-transfer-to = المجموعة الجديدة
groups-transfer-date = أول يوم في المجموعة الجديدة
groups-transfer-date-help = اليوم أو تاريخ لاحق.
groups-transfer-stays = تبقى في { $group } كل القوائم والحصص والسجلات قبل هذا التاريخ كما هي. من التاريخ نفسه فصاعدًا فقط يظهر الطالب في المجموعة الجديدة. مجموعاته الأخرى لا تتغيّر.
groups-transfer-button = نقل الطالب
groups-student-title = مجموعات { $name }
groups-student-empty = لم يُضف هذا الطالب إلى أي مجموعة بعد.
groups-teacher-title = مجموعاتي
groups-teacher-empty = لا توجد مجموعات مكلّف بها اليوم.
groups-teacher-roster-help = أسماء الطلاب فقط.
groups-error-capacity = أدخل عددًا صحيحًا موجبًا أو اترك الحقل فارغًا.
groups-error-label-taken = توجد مجموعة بهذا الاسم في البرنامج والفترة نفسيهما.
groups-error-programme-disabled = هذا البرنامج معطّل ولا تُضاف إليه مجموعات جديدة.
groups-error-assignment-overlap = هذا المعلّم مكلّف بالمجموعة في فترة تتداخل مع هذه التواريخ.
groups-error-archived = المجموعة مؤرشفة ولا تقبل تغييرًا.
groups-error-student-inactive = لا يمكن إضافة طالب منسحب أو متخرّج إلى مجموعة.
groups-error-same-group = اختر مجموعة غير المجموعة الحالية.
groups-error-not-in-group = الطالب ليس في هذه المجموعة في هذا التاريخ.
groups-error-end-before-start = لا يمكن أن يسبق تاريخ الانتهاء تاريخ البداية.
groups-error-end-later = لا يمكن تأخير النهاية عن التاريخ المحدد سابقًا.
students-tab-groups = المجموعات

## The weekly timetable (feature 003, user story 4): versions, the editor, the preview and the publication
timetable-title = الجداول الأسبوعية
timetable-section-current = الجدول الحالي
timetable-section-drafts = المسودة
timetable-section-special = جداول الفترات الخاصة
timetable-section-history = السجل
timetable-no-draft = لا توجد مسودة مفتوحة.
timetable-no-special = لا توجد جداول لفترات خاصة.
timetable-new = جدول جديد
timetable-create = إنشاء المسودة
timetable-kind-regular = عادي
timetable-kind-special = فترة خاصة
timetable-status-draft = مسودة
timetable-status-published = منشور
timetable-status-superseded = حلّ محلّه جدول أحدث
timetable-status-discarded = محذوف
timetable-status-withdrawn = مسحوب
timetable-field-kind = النوع
timetable-field-label = الاسم
timetable-field-from = أول يوم
timetable-field-from-help = اليوم أو تاريخ لاحق.
timetable-field-to = آخر يوم
timetable-field-to-help = مطلوب للفترة الخاصة. اتركه فارغًا للجدول العادي.
timetable-field-source = البدء من
timetable-source-blank = جدول فارغ
timetable-dates-open = منذ { $from }
timetable-dates-range = من { $from } حتى { $to }
timetable-slot-count = الحصص: { $count }
timetable-notice-created = أُنشئت المسودة.
timetable-notice-saved = حُفظ التغيير.
timetable-notice-discarded = حُذفت المسودة.
timetable-notice-slot-added = أُضيفت الحصة.
timetable-notice-slot-saved = حُفظت الحصة.
timetable-notice-slot-removed = أُزيلت الحصة من المسودة.
timetable-notice-published = نُشر الجدول.
timetable-notice-withdrawn = سُحب الجدول.
timetable-change = تغيير الاسم أو التواريخ
timetable-discard = حذف المسودة
timetable-discard-title = حذف المسودة؟
timetable-discard-body = تُحذف المسودة بحصصها، ولا يتأثر الجدول المنشور.
timetable-withdraw = سحب الجدول
timetable-withdraw-title = سحب هذا الجدول؟
timetable-withdraw-body = لم يبدأ سريانه بعد. يعود الجدول السابق كما كان، وتُسحب الحصص التي أنشأها هذا الجدول. اكتب السبب.
timetable-fact-kind = النوع
timetable-fact-dates = الفترة
timetable-fact-slots = عدد الحصص
timetable-days-title = أيام الأسبوع
timetable-grid-label = شبكة الأسبوع
timetable-slot-add = إضافة حصة
timetable-slot-change = تعديل الحصة
timetable-slot-remove = إزالة
timetable-choose = اختر…
timetable-none = بلا
timetable-field-group = المجموعة
timetable-field-day = اليوم
timetable-field-start = من
timetable-field-end = إلى
timetable-field-teacher = المعلّم
timetable-field-room = القاعة
timetable-assign-continue = كلّف هذا المعلّم وتابع
timetable-blocking-title = بنود تمنع النشر
timetable-blocking-help = عالج هذه البنود قبل نشر الجدول.
timetable-warnings-title = تنبيهات
timetable-warnings-help = لا تمنع هذه التنبيهات الحفظ ولا النشر. راجعها قبل النشر.
timetable-warning-teacher_outside_availability = حصص خارج أوقات توفّر المعلّم: { $count }
timetable-warning-student_overlap = طلاب في مجموعتين تلتقيان في الوقت نفسه: { $count }
timetable-warning-no_teacher = حصص بلا معلّم: { $count }
timetable-warning-no_room = حصص بلا قاعة: { $count }
timetable-warning-teacher_ends_during = حصص معلّم تنتهي مدة عمله خلال فترة الجدول: { $count }
timetable-warning-group_term_ends = حصص مجموعة تنتهي فترة نشاطها خلال فترة الجدول: { $count }
timetable-warning-outside_teaching_days = حصص في يوم لم يعد من أيام التدريس: { $count }
timetable-mark-teacher_outside_availability = خارج التوفّر
timetable-mark-student_overlap = تداخل طلاب
timetable-mark-no_teacher = بلا معلّم
timetable-mark-no_room = بلا قاعة
timetable-mark-teacher_ends_during = ينتهي عمل المعلّم
timetable-mark-group_term_ends = تنتهي المجموعة
timetable-mark-outside_teaching_days = يوم غير تدريسي
timetable-clash-group = المجموعة { $name } محجوزة { $day } { $time }.
timetable-clash-room = القاعة { $name } محجوزة { $day } { $time } للمجموعة { $group }.
timetable-clash-teacher = المعلّم { $name } مكلّف { $day } { $time } بالمجموعة { $group }.
timetable-blocking-teacher_not_assigned = { $teacher } غير مكلّف بالمجموعة { $group } ({ $day } { $time }).
timetable-blocking-teacher_inactive = { $teacher } غير نشط في أول يوم من الجدول ({ $group }، { $day } { $time }).
timetable-blocking-slot_clash = حجز مزدوج للمجموعة { $group } ({ $day } { $time }).
timetable-error-time-invalid = اكتب الوقت بصيغة ساعة:دقيقة، مثل 08:30.
timetable-error-time-order = يجب أن يكون وقت النهاية بعد وقت البداية.
timetable-error-time-step = اختر وقتًا على فواصل خمس دقائق.
timetable-error-regular-open = الجدول العادي بلا تاريخ نهاية: يُنهيه نشر جدول عادي أحدث.
timetable-error-group-term = فترة نشاط المجموعة لا تتقاطع مع فترة الجدول.
timetable-error-not-published = يمكن سحب الجدول المنشور فقط.
timetable-error-confirm-one-offs = سيُسقط هذا النشر { $count } من تغييرات الحصص الفردية. أكّد ذلك للمتابعة.
timetable-preview-title = معاينة النشر
timetable-preview-publish = معاينة ونشر
timetable-publish = نشر الجدول
timetable-preview-affected = من يتأثر
timetable-preview-replaces = يحلّ محلّ
timetable-preview-replaces-none = لا شيء: يبدأ جدول جديد
timetable-preview-students = الطلاب
timetable-preview-guardians = أولياء الأمور
timetable-preview-teachers = المعلّمون
timetable-preview-groups = المجموعات
timetable-preview-changes = تغييرات الحصص
timetable-preview-no-changes = لا فرق في الحصص عن الجدول الحالي.
timetable-preview-before = قبل
timetable-preview-after = بعد
timetable-change-added = مضافة
timetable-change-removed = محذوفة
timetable-change-changed = معدّلة
timetable-preview-people = المعلّمون والمجموعات
timetable-preview-sessions = الحصص
timetable-preview-create = حصص تُنشأ
timetable-preview-update = حصص تُعدَّل
timetable-preview-withdraw = حصص تُسحب
timetable-preview-cancel = حصص تُلغى للعطلة
timetable-preview-one-offs = تغييرات فردية باقية: { $kept }. تغييرات ستسقط لأن حصتها لم تعد في الجدول: { $orphaned }.
timetable-preview-confirm-one-offs = أؤكّد إسقاط التغييرات الفردية التي لم تعد حصتها في الجدول
publication-title = سجل النشر
publication-empty = لم يُنشر أي جدول بعد.
publication-changes = تغييرات الحصص
publication-by = نشره { $name } في { $when }
publication-progress-pending = جارٍ توليد الحصص…
publication-progress-until = جارٍ توليد الحصص… اكتمل التوليد حتى { $date }
publication-progress-done = اكتمل توليد الحصص.
## 002 US4 and US5: links over time, the guardian record, status, history, duplicates

links-change-action = تعديل
links-end-action = إنهاء
links-change-title = تعديل ارتباط { $name }
links-end-title = إنهاء ارتباط { $name }
links-change-page-title = تعديل ارتباط وليّ أمر بالطالب { $name }
links-end-page-title = إنهاء ارتباط وليّ أمر بالطالب { $name }
links-change-confirm = حفظ التعديل
links-end-confirm = إنهاء الارتباط
links-field-relationship = الصلة
links-field-effective-on = يسري من
links-effective-help = اليوم أو تاريخ لاحق. لا يُغيَّر الماضي.
links-field-ends-on = أول يوم لا يسري فيه الارتباط
links-ends-help = اليوم أو تاريخ لاحق. يفقد وليّ الأمر الاطّلاع على الطالب من هذا اليوم.
links-last-guardian-warning = هذا آخر وليّ أمر حالي لطالب مسجَّل. بعد الإنهاء يظهر الطالب في قائمة «بلا وليّ أمر».
links-last-guardian-confirm = أؤكد إنهاء الارتباط وبقاء الطالب بلا وليّ أمر
links-last-guardian-banner = هذا آخر وليّ أمر حالي للطالب. أكّد المتابعة لإنهاء الارتباط.
links-order-mismatch = يجب ذكر كل أولياء الأمور الحاليين مرة واحدة.
links-priority-today = يسري تغيير ترتيب الاتصال من اليوم فقط.
links-order-stale = تغيّر ترتيب أولياء الأمور. عُد إلى القائمة الحالية وراجع الترتيب قبل الحفظ.
links-order-edit = تعديل ترتيب الاتصال
links-move-up = تقديم في ترتيب الاتصال
links-move-down = تأخير في ترتيب الاتصال
links-changed = تم تعديل الارتباط.
links-changed-scheduled = تمت جدولة التعديل. يظهر تاريخ سريانه تحت وليّ الأمر.
links-ended = تم إنهاء الارتباط.
links-reordered = تم حفظ ترتيب الاتصال.
links-effect-from = من { $date }: { $effect }
links-effect-ends = ينتهي الارتباط في { $date }
links-effect-relationship = الصلة: { $who }
links-effect-payer-on =
    { $gender ->
        [female] { $who } دافعة
       *[male] { $who } دافع
    }
links-effect-payer-off =
    { $gender ->
        [female] { $who } غير دافعة
       *[male] { $who } غير دافع
    }
links-effect-attendance-on =
    { $gender ->
        [female] { $who } تستلم إشعارات الحضور
       *[male] { $who } يستلم إشعارات الحضور
    }
links-effect-attendance-off =
    { $gender ->
        [female] { $who } لا تستلم إشعارات الحضور
       *[male] { $who } لا يستلم إشعارات الحضور
    }
links-effect-charges-on =
    { $gender ->
        [female] { $who } ترى الرسوم
       *[male] { $who } يرى الرسوم
    }
links-effect-charges-off =
    { $gender ->
        [female] { $who } لا ترى الرسوم
       *[male] { $who } لا يرى الرسوم
    }
links-effect-priority =
    { $gender ->
        [female] ترتيب الاتصال بـ{ $who }: { $priority }
       *[male] ترتيب الاتصال بـ{ $who }: { $priority }
    }

problem-link-ended = انتهى هذا الارتباط أو لم يعد فيه فترة مفتوحة.
problem-nothing-to-change = لم يتغيّر أي شيء: القيم المرسلة هي القيم الحالية نفسها.
problem-email-in-use = هذا البريد الإلكتروني مسجّل لشخص آخر في المدرسة.
problem-duplicate-reviewed = سبقت مراجعة هذا الزوج من الطلاب.

guardians-section-details = البيانات
guardians-section-comms = التواصل
guardians-section-children = الأبناء
guardians-section-number = رقم الهاتف
guardians-section-verify = التحقّق في المكتب
guardians-section-correct = تصحيح البيانات
guardians-detail-language = لغة التواصل
guardians-detail-email = البريد الإلكتروني
guardians-detail-none = غير مسجَّل
guardians-field-email = البريد الإلكتروني
guardians-invitation-link = دعوة الحساب وإدارته
guardians-no-children = لا أبناء مرتبطين
guardians-saved = تم حفظ البيانات.
guardians-number-change = تغيير الرقم
guardians-number-change-confirm = حفظ الرقم الجديد
guardians-number-changed = تم تغيير الرقم. الرقم الجديد غير موثّق حتى يتحقّق منه المكتب.
guardians-number-unchanged = هذا هو الرقم المسجَّل نفسه: لم يُكتب شيء.
guardians-number-unverified-help = يبقى الرقم القديم في السجل، ويبدأ الجديد غير موثّق.
guardians-number-history = أرقام سابقة وحالية
guardians-number-open = { $number } منذ { $from }
guardians-number-range = { $number } من { $from } حتى { $to }
guardians-number-empty = { $number }: صُحّح في اليوم نفسه ({ $from })
guardians-number-conflict = هذا الرقم مسجَّل لوليّ أمر آخر. يبقى لكل منهما ارتباطاته وصلاحياته.
guardians-number-confirm-shared = أؤكد أن الرقم مشترك بين أسرتين
guardians-shared-notice = يشترك في هذا الرقم وليّ أمر آخر:
guardians-verify-open = تسجيل تحقّق في المكتب
guardians-verify-covers = يشمل هذا التحقّق:
guardians-verify-identity = هوية وليّ الأمر
guardians-verify-link = الصلة ودور الدفع
guardians-verify-number = رقم الهاتف الحالي
guardians-verify-confirm = تسجيل التحقّق
guardians-verified = تم تسجيل التحقّق: الجهة التي تحقّقت ونوع الوثيقة والوقت. لا يُسجَّل رقم الوثيقة.
guardians-correct-open = تعديل الاسم واللغة والبريد

status-activate = تفعيل التسجيل
status-decline = رفض الطلب
status-withdraw = تسجيل الانسحاب
status-graduate = تسجيل التخرّج
status-reenrol = إعادة تسجيل
status-activate-title =
    { $gender ->
        [female] تفعيل تسجيل الطالبة { $name }
       *[male] تفعيل تسجيل الطالب { $name }
    }
status-decline-title =
    { $gender ->
        [female] رفض طلب الطالبة { $name }
       *[male] رفض طلب الطالب { $name }
    }
status-withdraw-title =
    { $gender ->
        [female] انسحاب الطالبة { $name }
       *[male] انسحاب الطالب { $name }
    }
status-graduate-title =
    { $gender ->
        [female] تخرّج الطالبة { $name }
       *[male] تخرّج الطالب { $name }
    }
status-reenrol-title =
    { $gender ->
        [female] إعادة تسجيل الطالبة { $name }
       *[male] إعادة تسجيل الطالب { $name }
    }
status-activate-body =
    { $gender ->
        [female] يلزم وليّ أمر حالي، إلا إذا كانت الطالبة بالغة.
       *[male] يلزم وليّ أمر حالي، إلا إذا كان الطالب بالغًا.
    }
status-decline-body =
    { $gender ->
        [female] تُؤرشف الطالبة ويبقى سجلها محفوظًا.
       *[male] يُؤرشف الطالب ويبقى سجله محفوظًا.
    }
status-withdraw-body =
    { $gender ->
        [female] تُنهى عضويات المجموعات المفتوحة، وتغادر الطالبة القوائم الحالية. تبقى السجلات والإشعارات والإيصالات السابقة كما هي.
       *[male] تُنهى عضويات المجموعات المفتوحة، ويغادر الطالب القوائم الحالية. تبقى السجلات والإشعارات والإيصالات السابقة كما هي.
    }
status-graduate-body =
    { $gender ->
        [female] تُنهى عضويات المجموعات المفتوحة، وتُؤرشف الطالبة مع بقاء سجلها.
       *[male] تُنهى عضويات المجموعات المفتوحة، ويُؤرشف الطالب مع بقاء سجله.
    }
status-reenrol-body =
    { $gender ->
        [female] يُستعمل السجل نفسه والرقم المدرسي وأولياء الأمور أنفسهم. يلزم وليّ أمر حالي، إلا إذا كانت الطالبة بالغة.
       *[male] يُستعمل السجل نفسه والرقم المدرسي وأولياء الأمور أنفسهم. يلزم وليّ أمر حالي، إلا إذا كان الطالب بالغًا.
    }
status-activate-confirm = تفعيل التسجيل
status-decline-confirm = رفض الطلب
status-withdraw-confirm = تأكيد الانسحاب
status-graduate-confirm = تأكيد التخرّج
status-reenrol-confirm = تأكيد إعادة التسجيل
status-field-effective-on = تاريخ السريان
status-effective-help = اليوم أو تاريخ سابق، ولا يسبق آخر تغيير للحالة.
status-changed = تم تغيير الحالة.
students-reenrol-action =
    { $gender ->
        [female] إعادة تسجيل الطالبة
       *[male] إعادة تسجيل الطالب
    }
students-tab-history = السجل
students-adult-chip = متعلّم بالغ

history-empty = لا توجد أحداث بعد.
history-more = المزيد
history-reason = السبب
history-periods-title = فترات التسجيل
history-period-open = مسجَّل منذ { $from }
history-period-ended = فترة تسجيل من { $from } إلى { $to } ({ $status })
history-student-created =
    { $gender ->
        [female] سُجّلت الطالبة بحالة { $status }
       *[male] سُجّل الطالب بحالة { $status }
    }
history-status-changed =
    { $gender ->
        [female] تغيّرت حالة الطالبة من { $from } إلى { $to }
       *[male] تغيّرت حالة الطالب من { $from } إلى { $to }
    }
history-link-created = أُضيف { $name } وليّ أمر ({ $relationship })
history-link-changed = بدأت فترة جديدة لارتباط { $name } ({ $relationship }) { $flags }
history-link-reordered = صار ترتيب الاتصال بـ{ $name }: { $priority }
history-link-ended = انتهى ارتباط { $name } ({ $relationship })
history-number-added = أُضيف رقم هاتف لـ{ $name } ينتهي بـ{ $number }
history-number-changed = تغيّر رقم هاتف { $name } إلى رقم ينتهي بـ{ $number }
history-verified = تحقّق المكتب من { $covers } لـ{ $name } على وثيقة: { $document }
history-covers-identity = الهوية
history-covers-relationship = الصلة ودور الدفع
history-covers-number = الرقم
history-group-joined =
    { $gender ->
        [female] انضمّت إلى المجموعة { $group }
       *[male] انضمّ إلى المجموعة { $group }
    }
history-group-left =
    { $gender ->
        [female] غادرت المجموعة { $group }
       *[male] غادر المجموعة { $group }
    }
reason-enrolment = تسجيل
reason-import = استيراد
reason-added = إضافة وليّ أمر
reason-reorder = تغيير ترتيب الاتصال
reason-duplicate = نسخة مكررة
reason-adult-learner = متعلّم بالغ
reason-confirmed-distinct-at-enrolment = أُكّد عند التسجيل أنهما شخصان مختلفان

duplicates-title = التكرارات المحتملة
duplicates-intro = أزواج من الطلاب بتاريخ الميلاد نفسه وبأسماء متطابقة أو متقاربة لم يراجعها أحد. المراجعة استشارية: لا يوجد دمج، ولا يُغيَّر أي سجل قديم.
duplicates-empty = لا توجد أزواج بانتظار المراجعة.
duplicates-basis-same = الاسم نفسه وتاريخ الميلاد نفسه
duplicates-basis-similar = اسمان متقاربان وتاريخ الميلاد نفسه
duplicates-distinct = ليسا الشخص نفسه
duplicates-archive-first = السجل الأول نسخة مكررة
duplicates-archive-second = السجل الثاني نسخة مكررة
duplicates-resolved = تم تسجيل المراجعة.

students-groups-full = سجل المجموعات الكامل

## التعديلات المؤقتة والعطل والجداول الشخصية (الميزة 003، القصتان 5 و6)
changes-title = مسودّات للنشر
changes-drafts-link = مسودّات للنشر
changes-drafts-count-label = مسودّات بانتظار النشر
changes-drafts-waiting = { $count } مسودّات بانتظار النشر.
changes-new-session = إضافة حصة إضافية
changes-new-title = إضافة حصة إضافية
changes-change-session = تعديل
changes-change-title = تعديل حصة
changes-form-title = ما الذي يتغيّر؟
changes-choose-group = اختر مجموعة
changes-no-teacher = بلا معلّم
changes-no-room = بلا غرفة
changes-discard = تجاهل
changes-draft-action = حفظ المسودّة
changes-error-outside-term = هذا التاريخ خارج فترة نشاط المجموعة.
changes-error-empty = اختر مسودّة واحدة على الأقل للنشر.
changes-error-nothing = لم يتغيّر شيء في هذه الحصة.
changes-help-fields = غيّر ما تريد من الغرفة والوقت والمعلّم. يُطبَّق كل ما غيّرته معًا.
changes-notify-families = إشعار أولياء الأمور
changes-notify-help = يُبلَّغ المعلّمون المعنيّون دائمًا. يذكر الإشعار المجموعة واليوم والوقت والغرفة، دون السبب.
change-notice-holiday-title = عطلة: { $label }
change-notice-holiday-day = لا حصص يوم { $from } بمناسبة «{ $label }».
change-notice-holiday-days = لا حصص من { $from } إلى { $to } بمناسبة «{ $label }».
choice-room-archived = { $name } (مؤرشفة)
choice-teacher-left = { $name } (غادر)
changes-exception-withdraw = سحب
changes-exception-withdraw-title = سحب هذه العطلة أو هذا الإغلاق؟
changes-exception-withdraw-body = تعود الحصص التي ألغتها ما لم تكن قد بدأت. يُحفظ السبب في سجلّ التدقيق.
changes-exceptions-edit = تعديل المسودّات في التقويم
changes-field-kind = ماذا تريد أن تفعل؟
changes-field-room = الغرفة
changes-field-teacher = المعلّم
changes-field-group = المجموعة
changes-field-date = التاريخ
changes-field-start = وقت البداية
changes-field-end = وقت النهاية
changes-help-room = تُستعمل عند تغيير الغرفة. اختر «بلا غرفة» لإزالتها.
changes-help-teacher = تُستعمل عند تغيير المعلّم. اختر «بلا معلّم» لترك الحصة دون معلّم.
changes-help-time = تُستعمل عند تغيير الوقت، بخطوات من 5 دقائق.
changes-kind-room = تغيير الغرفة
changes-kind-time = تغيير الوقت
changes-kind-teacher = تغيير المعلّم
changes-kind-cancel = إلغاء الحصة
changes-kind-restore = إعادة الحصة
changes-kind-add = حصة إضافية
changes-notice-drafted = حُفظ التعديل مسودّة. لا يُنشر شيء حتى تنشره.
changes-notice-discarded = تُجوهلت المسودّة.
changes-notice-published = نُشرت التعديلات.
changes-preview-action = معاينة ونشر
changes-preview-title = معاينة النشر
changes-preview-items = ما سيُنشر
changes-preview-period = الفترة
changes-preview-updated = حصص عُدّلت أو أُعيدت
changes-preview-cancelled = حصص أُلغيت
changes-preview-created = حصص أُضيفت
changes-publish-action = نشر الآن
changes-reason-line = السبب: { $reason }
changes-section-sessions = تعديلات الحصص
changes-section-exceptions = العطل والإغلاقات
changes-summary-room = الغرفة: { $room }
changes-summary-room-none = بلا غرفة
changes-summary-time = الوقت الجديد: { $time }
changes-summary-teacher = المعلّم: { $name }
changes-summary-teacher-none = بلا معلّم
changes-summary-cancel = إلغاء الحصة
changes-summary-restore = إعادة الحصة
changes-summary-add = حصة إضافية في { $time }، الغرفة: { $room }، المعلّم: { $name }
sessions-title = الحصص
sessions-week-view = الجدول الأسبوعي للحصص
sessions-list-view = قائمة الحصص
sessions-filter = التصفية
sessions-filter-apply = عرض الحصص
sessions-field-from = من
sessions-field-to-help = آخر يوم معروض، بحدّ أقصى 31 يومًا.
sessions-field-group = المجموعة
sessions-field-teacher = المعلّم
sessions-field-room = الغرفة
sessions-field-status = الحالة
sessions-all-groups = كل المجموعات
sessions-all-teachers = كل المعلّمين
sessions-all-rooms = كل الغرف
sessions-all-statuses = كل الحالات
today-title = حصص اليوم
today-groups = المجموعات التي تجتمع اليوم
today-groups-count = عدد المجموعات التي تجتمع اليوم: { $count }.
today-needs-teacher = تحتاج إلى معلّم
today-needs-count = { $count } حصص تحتاج إلى معلّم.
today-needs-none = لكل حصة اليوم معلّم.
today-counts = { $scheduled } مجدولة، { $changed } معدّلة، { $cancelled } ملغاة
today-empty = لا تجتمع أي مجموعة اليوم.
today-all-sessions = كل حصص اليوم
schedule-chip-changed = معدّلة
schedule-chip-cancelled = ملغاة
schedule-chip-extra = إضافية
schedule-mark-room = { $room } بدل { $usual }
schedule-mark-room-new = { $room } (لا غرفة معتادة)
schedule-mark-room-removed = بلا غرفة بدل { $usual }
schedule-mark-moved = معدّلة: كانت يوم { $date }
schedule-mark-time = { $time } بدل { $usual }
schedule-mark-teacher = المعلّم { $name } بدل { $usual }
schedule-mark-teacher-new = المعلّم { $name }
schedule-mark-teacher-removed = بلا معلّم بدل { $usual }
schedule-cancel-note = السبب: { $note }
schedule-cancel-absence = المعلّم غائب
schedule-banner-holiday = عطلة: { $label }
schedule-banner-closure = إغلاق: { $label }
schedule-needs-unassigned = بلا معلّم
schedule-needs-teacher-ended = غادر المعلّم
schedule-no-room = بلا غرفة
schedule-no-teacher = بلا معلّم
schedule-next-on = الحصة التالية: { $date }
schedule-week-link = جدول الأسبوع
schedule-week-nav = الأسابيع
schedule-week-prev = الأسبوع السابق
schedule-week-next = الأسبوع التالي
schedule-week-label = أسبوع { $from } إلى { $to }
schedule-week-back = العودة إلى الأسبوع الحالي
schedule-teacher-title = جدولي
schedule-teacher-empty = لا حصص لك هذا الأسبوع.
schedule-family-title = جدول الحصص
schedule-family-empty = لا حصص هذا الأسبوع.
schedule-family-no-child = لا يرتبط بحسابك أي طالب اليوم.
schedule-error-window = يجب أن تكون الفترة بين يوم و31 يومًا.
## 019 timetables where you look for them
subject-timetable-action = الجدول
nav-children-timetable = جداول الأبناء
subject-week-title-group = جدول { $name }
subject-week-title-teacher = جدول المعلّم { $name }
subject-week-title-student = جدول { $name }
subject-week-title-room = جدول { $name }
subject-week-inactive = لم يعد هذا نشطًا. يظهر الجدول للأسابيع التي كان فيها نشطًا.
subject-week-empty = لا حصص في هذا الأسبوع.
subject-week-add-help = تُضاف الحصة إلى مسودّة الجدول، ولا تظهر هنا قبل نشرها.
subject-week-versions = نسخة الجدول
subject-week-in-force = الجدول المعتمد
subject-week-draft = مسودة
subject-week-draft-label = { $name } (يبدأ { $start })
subject-week-overlap = تداخل
subject-week-other = جداول أخرى
subject-week-in-force-now = المطبَّق حاليًا
subject-week-draft-starts = مسودّة · يبدأ { $start }
subject-week-draft-warning = مسودّة غير منشورة · تبدأ { $start }
subject-week-child = الابن
## 013 week tables and timetables page

wg-current-week = الأسبوع الحالي
wg-choose-day = اختر يومًا
wg-time-axis = الوقت
wg-today = اليوم
wg-rest-day = عطلة أسبوعية
wg-day-empty = لا حصص
wg-partial-closure = { $name } (برنامج { $programme })
wg-cancelled = ملغاة
wg-room-changed = الغرفة معدّلة
wg-time-changed = الوقت معدّل
wg-cover = تعويض
wg-substitute = المعلّم معدّل
wg-session-details = تفاصيل الحصة
wg-overflow =
    { $count ->
        [zero] لا حصص
        [one] حصة واحدة، عرض التفاصيل
        [two] حصتان، عرض التفاصيل
        [few] { $count } حصص، عرض التفاصيل
        [many] { $count } حصة، عرض التفاصيل
       *[other] { $count } حصة، عرض التفاصيل
    }
tt-in-force = الجدول المعمول به الآن
tt-no-current = لا يوجد جدول معمول به الآن.
tt-preparing = قيد الإعداد
tt-no-draft = لا توجد مسودة قيد الإعداد.
tt-periods = الفترات الخاصة والمواعيد القادمة
tt-no-periods = لا توجد فترات خاصة أو جداول قادمة.
tt-past = الجداول السابقة
tt-history-log = سجل النشر
tt-prepare = إعداد جدول جديد
tt-changed-none = لم تغيّر شيئًا بعد
tt-changed = التغييرات: { $count }
tt-hours = أوقات الحصص
tt-hours-help = غيّر الأوقات هنا، فتتبعها كل الحصص في كل الأيام.
tt-taken-by = الوقت مشغول: { $who }
tt-hours-overlap = الساعتان تتداخلان: { $first } و{ $second }.
tt-full = عرض الجدول الكامل
tt-preview = معاينة قبل النشر
tt-source-current = نسخة من الجدول المعمول به: { $name }
tt-source-copy = نسخة من: { $name }
tt-source-unknown = نسخة من جدول سابق
tt-source-blank = جدول فارغ
tt-no-source = لا يوجد جدول معمول به، ابدأ بجدول فارغ.
tt-regular-draft = توجد مسودة عادية، أكملها أو أعدّ جدولًا لفترة خاصة.
tt-continue-draft = متابعة المسودة
tt-scheduled = مجدول
tt-stats = { $sessions } · { $groups }
tt-weekly-count =
    { $count ->
        [zero] لا حصص أسبوعية
        [one] حصة أسبوعية واحدة
        [two] حصتان أسبوعيتان
        [few] { $count } حصص أسبوعية
        [many] { $count } حصة أسبوعية
       *[other] { $count } حصة أسبوعية
    }
tt-group-count =
    { $count ->
        [zero] لا مجموعات
        [one] مجموعة واحدة
        [two] مجموعتان
        [few] { $count } مجموعات
        [many] { $count } مجموعة
       *[other] { $count } مجموعة
    }
tt-since = معمول به منذ { $date }
tt-reference-week = معاينة أيام هذا الأسبوع، وليست حصصًا مؤرخة.

## Demo school (feature 010): the entrance, the demo bar and the demo's refusals

demo-title = مدرسة تجريبية
demo-entrance-title = جرّب مدرسة منبتنا
demo-entrance-intro = هذه مدرسة تجريبية متخيَّلة. اختر دورًا لتعمل فيها كما لو كنت من أهلها، ولكل زائر نسخته الخاصة التي لا يراها غيره.
demo-entrance-warning = لا تُدخل بيانات شخصية حقيقية. كل ما هنا من نسج الخيال، وتُمحى نسختك بعد 7 أيام من عدم الاستعمال.
demo-entrance-pick = اختر دورًا
demo-entrance-continue = لديك نسخة من المدرسة. اختر دورًا لتتابع من حيث توقفت.
demo-entrance-ended = انتهت نسختك من المدرسة التجريبية. اختر دورًا لتبدأ نسخة جديدة.
demo-entrance-busy = المدرسة التجريبية مزدحمة الآن. حاول مرة أخرى بعد قليل.
demo-entrance-limited = بدأت نسخًا كثيرة في ساعة واحدة. حاول مرة أخرى بعد قليل.
demo-entrance-unknown = هذا الدور غير متاح. اختر دورًا من القائمة.
demo-entrance-language = اللغة
demo-entrance-roles = الأدوار
demo-persona-director = المديرة
demo-persona-administrator = الإداري
demo-persona-finance_officer = مسؤولة المالية
demo-persona-teacher = المعلّمة
demo-persona-guardian = ولية الأمر
demo-persona-student = التلميذ
demo-persona-adult_learner = المتعلّم البالغ
demo-persona-director-line = تدير المدرسة: التقويم والموظفون والمجموعات والجدول وصلاحيات الجميع.
demo-persona-administrator-line = تسجّل التلاميذ وتستورد القوائم وتنظّم المجموعات وتتابع الأسر.
demo-persona-finance_officer-line = ترى دليل الطلاب بالقدر المسموح لدورها المالي.
demo-persona-teacher-line = ترى مجموعاتها الثلاث وجدولها وتلاميذها فقط.
demo-persona-guardian-line = ترى طفليها: جدولهما وسجلاتهما، ولا ترى غيرهما.
demo-persona-student-line = يرى جدوله ومجموعاته وسجلّه الخاص فقط.
demo-persona-adult_learner-line = متعلّم بالغ هو وليّ أمر نفسه: يرى جدوله وسجلّه.
demo-bar-label = مدرسة تجريبية
demo-bar-warning = لا تُدخل بيانات حقيقية
demo-bar-role = تغيير الدور
demo-bar-role-go = انتقل
demo-bar-menu = قائمة المدرسة التجريبية
demo-bar-start-over = ابدأ من جديد
demo-start-over-title = البدء من جديد؟
demo-start-over-body = تُمحى نسختك الحالية بكل تغييراتها، وتُنشأ نسخة جديدة من المدرسة بدورك نفسه.
demo-start-over-confirm = ابدأ من جديد
demo-invitation-notice = قبول الدعوات غير متاح في المدرسة التجريبية. اختر دورًا من الصفحة الرئيسية للتجربة.
demo-invitation-home = العودة إلى المدرسة التجريبية

## المدرسة التجريبية: صندوق الرسائل التجريبي وما يمكن تجربته واستيراد النماذج (الميزة 010، US4 إلى US6)
demo-bar-mailbox = صندوق الرسائل التجريبي
demo-mailbox-title = صندوق الرسائل التجريبي
demo-mailbox-intro = تظهر هنا الرسائل التي كانت المدرسة سترسلها، الأحدث أولًا. لا يُرسَل شيء أبدًا من المدرسة التجريبية.
demo-mailbox-empty = لا توجد رسائل بعد.
demo-mailbox-empty-detail = ادعُ شخصًا إلى دور، وستظهر دعوته هنا.
demo-mailbox-message = الرسالة
demo-mailbox-to = إلى
demo-mailbox-kind = النوع
demo-mailbox-time = الوقت
demo-mailbox-time-unavailable = الوقت غير متاح
demo-mailbox-kind-invitation = دعوة
demo-mailbox-kind-sign-in-code = رمز الدخول
demo-try-title = ما يمكن تجربته
demo-try-intro = اختر دورًا أعلاه، ثم افتح «ما يمكن تجربته» في شريط التجربة للانتقال مباشرة إلى هذه الصفحات.
demo-try-bar = ما يمكن تجربته
demo-try-today = اطّلع على حصص اليوم وما يحتاج إلى انتباه
demo-try-enrol = سجّل تلميذًا مع وليّين
demo-try-import = استورد قائمة من ملف نموذجي
demo-try-duplicates = راجع التلاميذ المحتمل تكرارهم
demo-try-groups = افتح مجموعة وانقل تلميذًا إلى مجموعة أخرى
demo-try-timetable = افتح جدول الأسبوع
demo-try-invite = ادعُ معلّمًا، ثم اقرأ الدعوة في صندوق الرسائل التجريبي
demo-try-audit = اقرأ سجل ما جرى
demo-try-tuition = افتح قسم الرسوم الدراسية
demo-try-students = تصفّح دليل التلاميذ
demo-try-my-week = اطّلع على أسبوعي
demo-try-my-groups = افتح مجموعاتي
demo-try-my-record = افتح ملفي الوظيفي
demo-try-home-children = اطّلع على أبنائي
demo-try-profile = افتح ملفي الشخصي
demo-import-title = قوائم نموذجية
demo-import-intro = تستورد المدرسة التجريبية قوائمها النموذجية فقط: اختر واحدة لاستيرادها إلى نسختك. تُرفَض ملفاتك الخاصة، فلا تدخل أي بيانات حقيقية.
demo-import-sample-csv = استورد القائمة النموذجية (CSV)
demo-import-sample-xlsx = استورد القائمة النموذجية (جدول بيانات)
demo-import-sample-semicolon = القائمة النموذجية (CSV بفاصلة منقوطة)
demo-import-sample-windows = القائمة النموذجية (CSV بترميز Windows-1256)
demo-import-only-samples = تستورد المدرسة التجريبية قوائمها النموذجية فقط. اختر أحد الملفات النموذجية.
ops-demo-title = المدرسة التجريبية
ops-demo-live = النسخ الحية: { $count }
ops-demo-col-created = النسخ المنشأة
ops-demo-col-erased = النسخ المحذوفة
ops-demo-col-busy = المرفوضة: التجربة ممتلئة
ops-demo-col-limited = المرفوضة: حد العنوان
ops-demo-none = لم تُنشأ أي نسخة بعد.
## Teacher absence, cover and student attendance: shared strings (feature 004)
problem-scan-id-reused = أُرسل هذا المسح من قبل بمحتوى مختلف.
problem-batch-id-reused = أُرسلت هذه الدفعة من قبل بمحتوى مختلف. أعد المحاولة بدفعة جديدة.
problem-session-cancelled = أُلغيت هذه الحصة، فلا يُسجَّل لها حضور.
problem-session-in-future = لم تبدأ هذه الحصة بعد، فلا يمكن تسجيل حضورها.
problem-no-register-for-session = لا يوجد سجل حضور لهذه الحصة. السجل اليومي مرتبط بأول حصة للمجموعة في اليوم.
problem-register-submitted = أُرسل سجل الحضور هذا من قبل ولا يمكن تعديله. سجّل تصحيحًا مع ذكر السبب.
problem-register-not-submitted = لم يُرسل سجل الحضور بعد، ولا تُسجَّل التصحيحات قبل إرساله.
problem-roster-incomplete = في قائمة الطلاب طلاب بلا علامة حضور. أكمل العلامات ثم أرسل السجل.
problem-correction-window-closed = انتهت مهلة تصحيح هذا السجل. اطلب من الإدارة تصحيحه.
problem-cover-access-ended = انتهى تكليفك بهذه الحصة ولم يعد بإمكانك فتح قائمة طلابها.
problem-mark-changed = تغيّرت علامة هذا الطالب بعد أن رأيتها. راجع العلامة الحالية ثم أعد المحاولة.
register-excuse-refused = لا يمكنك تحويل «{ $absent }» إلى «{ $excused }». اطلب ذلك من الإدارة.
problem-absence-overlaps = توجد غيبة أخرى لهذا المعلّم تتداخل مع الفترة المُدخلة.
problem-absence-status-invalid = لا تسمح حالة الغيبة الحالية بهذا الإجراء.
problem-late-reason-required = أُدخلت الغيبة بعد أن بدأت. اكتب سبب التأخر في إدخالها.
problem-reason-required = اكتب سببًا للمتابعة.
problem-cover-conflict = اتخذ شخص آخر قرارًا في هذه الحصة قبلك. راجع القرار الحالي ثم أعد المحاولة.
problem-substitute-unavailable = لا يمكن تكليف هذا المعلّم بالحصة لأنه غائب أو غير نشط في هذا التاريخ أو هو صاحب الغيبة نفسه.
problem-override-reason-required = هذا المعلّم مشغول أو خارج أوقاته المعلنة. اكتب سببًا لتكليفه.
problem-guardian-link-ended = لم تعد لوليّ الأمر هذا صلة حالية بالطالب، فلا يمكن الاتصال به.
problem-outcome-already-recorded = سُجّلت نتيجة هذا الاتصال من قبل. سجّل اتصالًا جديدًا إن كان ما سُجّل خطأً.
mark-present = حاضر
mark-absent = غائب
mark-late = متأخر
mark-excused = غائب بعذر
mark-excused-short = بعذر
mark-unmarked = لم يُسجَّل
register-status-untouched = لم يبدأ
register-not-started = لم يبدأ التسجيل
register-status-in-progress = قيد التسجيل
register-status-submitted = أُرسل
sync-saved-local = محفوظ على هذا الهاتف ولم يصل إلى المدرسة بعد
sync-sending = جارٍ الإرسال…
sync-sent = وصل إلى المدرسة في { $time }
sync-failed = تعذّر الإرسال. تبقى العلامات محفوظة على هذا الهاتف.
sync-submitted-local = أُرسل السجل من هذا الهاتف ولم تستلمه المدرسة بعد
sync-retry = إعادة المحاولة
offline-issue-title = تعذّر الوصول إلى المدرسة
offline-issue-offline = هذا الهاتف غير متصل بالإنترنت. تحقّق من الاتصال ثم أعد المحاولة.
offline-issue-timeout = لم تُجب المدرسة في الوقت المعتاد. أعد المحاولة بعد قليل.
offline-issue-server = خدمة المدرسة غير متاحة الآن. أعد المحاولة بعد قليل.
offline-issue-unrecognized = وصل رد غير متوقع. إن طلبت شبكة الواي فاي تسجيل الدخول فافتحها أولًا، ثم أعد المحاولة.
offline-banner = لا اتصال بالمدرسة: تعرض الشاشة ما حُفظ على هذا الهاتف، وتبقى العلامات الجديدة محفوظة عليه حتى تصل.
offline-signout-title = علامات لم تصل إلى المدرسة
offline-signout-all-unconfirmed = لم تؤكّد المدرسة تسجيل الخروج من جميع الأجهزة. أعد المحاولة عند عودة الاتصال، أو سجّل الخروج من هذا الهاتف فقط.
offline-signout-unknown = تعذّر التحقّق من وصول كل علامات الحضور إلى المدرسة. سيحذف تسجيل الخروج أي علامات محفوظة على هذا الهاتف وحده. يمكنك الإلغاء للاحتفاظ بها ومراجعة السجل أولًا.
offline-signout-body =
    { $count ->
        [zero] لا توجد علامات محفوظة على هذا الهاتف وحده.
        [one] علامة واحدة محفوظة على هذا الهاتف وحده ولم تصل إلى المدرسة. تسجيل الخروج يحذفها من الهاتف.
        [two] علامتان محفوظتان على هذا الهاتف وحده ولم تصلا إلى المدرسة. تسجيل الخروج يحذفهما من الهاتف.
        [few] { $n } علامات محفوظة على هذا الهاتف وحده ولم تصل إلى المدرسة. تسجيل الخروج يحذفها من الهاتف.
        [many] { $n } علامةً محفوظة على هذا الهاتف وحده ولم تصل إلى المدرسة. تسجيل الخروج يحذفها من الهاتف.
       *[other] { $n } علامة محفوظة على هذا الهاتف وحده ولم تصل إلى المدرسة. تسجيل الخروج يحذفها من الهاتف.
    }
offline-signout-confirm = حذفها وتسجيل الخروج
offline-ended-role-body = علامات { $group } ليوم { $date } لم تصل إلى المدرسة قبل انتهاء هذا الدور. سلّمها إلى مكتب المدرسة، ثم احذفها من هذا الهاتف.
offline-ended-role-discard = حذفها من هذا الهاتف
attendance-labels-error-key = يمكن تغيير تسمية العلامات الأربع فقط: حاضر وغائب ومتأخر وغائب بعذر.
attendance-labels-error-length = التسمية أطول من الحدّ المسموح (٢٤ حرفًا).
attendance-settings-error-window = مهلة التصحيح من { $min } إلى { $max } أيام تدريس.
attendance-settings-error-grace = مهلة التسجيل بعد نهاية الحصة من { $min } إلى { $max } دقيقة.
attendance-settings-error-cutoff = أدخل الوقت، مثل 10:00.
attendance-settings-check-in-title = الحضور ببطاقات الطلاب
attendance-settings-self-check-in = يسجّل المعلّمون والإداريون الحضور بمسح بطاقات الطلاب
attendance-settings-arrival-notifications = إشعار الأولياء عند تسجيل الوصول
attendance-settings-check-in-lead = يُقبل المسح قبل بداية الحصة بعدد الدقائق
attendance-settings-error-check-in-lead = المهلة من { $min } إلى { $max } دقيقة.
attendance-settings-error-excuse-roles = يمكن أن يكون الإداري والمعلّم فقط ممن يحوّلون الغياب إلى غياب بعذر.

## Feature 004 US1: absences and attendance settings
absence-view-upcoming = القادمة
register-view-todo = للإنجاز
register-view-sent = المرسلة
register-view-upcoming = القادمة
register-view-closed = أُغلقت
register-closed-note = انتهت مهلة تسجيل هذا السجل. تسجّله الإدارة.
register-closed-short = انتهت المهلة، تسجّله الإدارة
absence-my-title = غياباتي
absence-office-title = غيابات المعلّمين
absence-new-title = الإبلاغ عن غياب
absence-on-behalf-title = تسجيل غياب بالنيابة عن معلّم
absence-detail-title = تفاصيل الغياب
absence-status-reported = مُبلَّغ
absence-status-confirmed = مؤكَّد
absence-status-withdrawn = مسحوب
absence-field-teacher = المعلّم
absence-field-starts = بداية الغياب
absence-field-ends = نهاية الغياب
absence-field-reason = السبب (اختياري)
absence-reason-hint = لا تكتب تفاصيل صحية أو طبية.
absence-field-late-reason = سبب الإدخال المتأخر
absence-field-change-reason = سبب التعديل
absence-field-withdraw-reason = سبب السحب
absence-action-report = إرسال البلاغ
absence-action-save = حفظ التعديل
absence-action-confirm = تأكيد الغياب
absence-action-withdraw = سحب الغياب
absence-action-amend = تعديل الغياب المؤكَّد
absence-action-decide = قرار
absence-on-behalf-note = أُدخل بالنيابة بواسطة { $by }
absence-entered-late-note = أُدخل بعد بداية الغياب
absence-reported-by = أبلغ به { $by }
absence-whole-day = { $day } · اليوم كله
absence-range = من { $from } إلى { $to }
absence-field-period = فترة الغياب
absence-record = تسجيل غياب
absence-day-all = اليوم كله
absence-day-tomorrow = غدًا
absence-teacher-required = اختر المعلّم.
absence-late-reason-hint = مطلوب إذا بدأت حصة متأثرة بهذا الغياب.
absence-confirmed-by = أكّده { $by }
absence-affected-title = الحصص المتأثرة
absence-affected-empty = لا توجد حصص متأثرة بهذه الفترة.
absence-affected-none-open = كل الحصص المتأثرة تم القرار بشأنها.
absence-affected-none-decided = لم يُتّخذ قرار لأي حصة متأثرة بعد.
absence-empty = لا توجد غيابات مسجّلة.
absence-saved-toast = تم تسجيل الغياب.
absence-confirmed-toast = تم تأكيد الغياب.
absence-withdrawn-toast = تم سحب الغياب.
absence-amended-toast = تم تعديل الغياب المؤكَّد.
desk-state-pending_confirmation = بانتظار التأكيد
desk-state-pending = بلا قرار
desk-state-assigned = مغطّاة
desk-state-cancelled = ملغاة
desk-state-uncovered = غير مغطّاة · تم القرار
home-uncovered-count = جلسات بلا قرار: { $count }
home-pending-confirmation-count = غيابات بانتظار التأكيد: { $count }
home-open-cover-desk = فتح مكتب التعويض
home-open-inbox = فتح صندوق الرسائل
home-open-outstanding = فتح السجلات الناقصة
home-marks-details = تفاصيل الحضور
attendance-settings-title = إعدادات الحضور والتعويض
attendance-settings-saved = تم حفظ إعدادات الحضور.
attendance-settings-mode-label = نظام تسجيل الحضور
attendance-settings-mode-daily = سجل يومي واحد لكل مجموعة
attendance-settings-mode-per-session = سجل لكل حصة
attendance-settings-mode-note = يُغيَّر النظام من إعدادات المدرسة ويسري من اليوم الدراسي التالي دون تعديل الماضي.
attendance-settings-mode-link = فتح إعدادات المدرسة
attendance-settings-release-label = إتاحة الحضور للأسر
attendance-settings-release-on-submission = فور إرسال السجل
attendance-settings-release-office-review = بعد مراجعة الإدارة
attendance-settings-window-label = مهلة تصحيح المعلّم (أيام تدريس)
attendance-settings-cutoff-label = موعد تسليم السجل اليومي
attendance-settings-grace-label = مهلة التسجيل بعد نهاية الحصة (بالدقائق)
attendance-settings-excuse-label = من يحوّل الغياب إلى غياب بعذر (المدير مخوّل دائمًا)
attendance-settings-labels-title = تسميات علامات الحضور (اختياري)
attendance-settings-coordinator-title = منسّق التعويض
attendance-settings-coordinator-current = المنسّق الحالي: { $name }
attendance-settings-coordinator-none = لا يوجد منسّق محدّد (تصل البلاغات للإداريين والمدير)
attendance-settings-coordinator-select = اختيار منسّق التعويض
attendance-settings-coordinator-reason = سبب تغيير أو إنهاء التكليف
attendance-settings-save = حفظ الإعدادات
## Feature 004 US2: cover desk, options, decisions and history
cover-desk-title = مكتب التعويض
cover-desk-empty = لا توجد حصص تحتاج قرار تعويض في هذا التاريخ.
cover-options-title = خيارات التعويض
cover-options-free = معلّمون متاحون
cover-options-override = آخرون (يتطلب سبب تجاوز)
cover-options-blocked = غير متاحين
cover-options-no-account = بلا حساب
cover-options-invite-email = بريد إلكتروني لدعوة البديل لفترة التعويض
cover-options-allow-announcements = السماح بإرسال إعلانات لهذه المجموعة
cover-options-override-reason = سبب التجاوز
cover-options-change-reason = سبب تغيير القرار
cover-options-late-reason = سبب القرار المتأخر
cover-options-unconfirmed = هذا الغياب لم يُؤكَّد بعد.
cover-options-uncovered-note = ملاحظة ترك الحصة غير مغطّاة
cover-action-assign = تكليف بديل
cover-action-cancel = إلغاء الحصة لغياب المعلّم
cover-action-uncovered = تركها غير مغطّاة · تم القرار
cover-action-history = سجل القرارات
cover-notify-families = إشعار أولياء أمور المجموعة
cover-history-title = سجل قرارات التعويض
cover-history-empty = لم يُتّخذ أي قرار لهذه الحصة بعد.
cover-badge = تعويض
cover-needs-absent-uncovered = معلّم غائب بلا تعويض
cover-decided-toast = تم حفظ قرار التعويض.
cover-flag-busy = لديه حصة متداخلة
cover-flag-outside_availability = خارج أوقات التوفّر
cover-blocked-absent_themselves = صاحب الغياب
cover-blocked-confirmed_absence = غائب بغياب مؤكَّد
cover-blocked-not_active = غير نشط في هذا التاريخ
## Feature 004 US3–US7: registers, outstanding, release, family, contact & modes
register-my-title = سجلاتي
register-empty = لا توجد سجلات مستحقة في هذه الفترة.
android-register-date-unavailable = تاريخ السجل غير متاح
register-scope-day = سجل اليوم
register-scope-session = سجل الحصة
register-mark-remaining = الباقون حاضرون
register-over = سجل الحضور · { $date }
register-pupils = التلاميذ: { $count }
register-progress-of = من { $total } سُجّلوا
register-progress-rest = بقي { $count }
register-progress-done = سُجّل الجميع
register-progress-marked = { $marked } من { $total } سُجّلوا
register-unmarked-title = لم يُسجَّلوا بعد
register-marked-title = تم تسجيلهم
register-marked-hint = الغياب والتأخر أولًا
register-empty-roster = لا تلاميذ مسجّلين في هذه المجموعة بعد، لذلك لا شيء لتسجيله. أضف التلاميذ إلى المجموعة أولًا.
register-undo = تراجع
register-submit = إرسال السجل
register-submitted-toast = أُرسل السجل.
register-conflict-banner = تغيّرت بعض العلامات على الخادم. راجع العلامات الحالية أو سجّل تصحيحًا.
register-conflict-names = أبقت المدرسة علامة مختلفة لهؤلاء: { $names }. راجعها ثم أرسل السجل من جديد.
register-already-matching = السجل أُرسل من قبل وعلاماتك مطابقة.
register-differs = { $name }: في سجل المدرسة «{ $school }»، وعلى هذا الهاتف «{ $phone }».
offline-signout-differ = أُرسل السجل من قبل، وبقيت على هذا الهاتف علامات تختلف عن سجل المدرسة. سيحذفها تسجيل الخروج.
register-submitted-elsewhere-banner = أُرسل هذا السجل من جهاز آخر. يمكنك اقتراح تصحيحات مع ذكر السبب.
register-correct-action = تصحيح
register-correct-reason = سبب التصحيح
register-correct-save = حفظ التصحيح
register-draft-received = وصلت العلامات إلى المدرسة. السجل ما زال مفتوحًا.
register-draft-received-at = وصلت العلامات إلى المدرسة الساعة { $time }. السجل ما زال مفتوحًا.
register-final-received-at = استلمت المدرسة السجل النهائي الساعة { $time }.
register-sync-auth = انتهت جلسة الدخول. سجّل الدخول بالحساب نفسه ثم أعد المحاولة. بقيت العلامات على هذا الهاتف.
register-sync-unconfirmed = لم نتأكد من وصول العلامات إلى المدرسة. أعد المحاولة عند عودة الاتصال.
register-sync-storage = تعذّر الحفظ على هذا الهاتف. أبقِ الصفحة مفتوحة وأعد المحاولة.
register-legacy-help = احتفظ هذا المتصفح ببيانات من النسخة السابقة. لم نتمكن من التحقق من الحساب الذي حفظها، لذلك لم نعرضها أو نرسلها. إن كنت تنتظر علامات قديمة، فتحقّق من سجل المدرسة واتصل بالإدارة قبل مسح بيانات المتصفح.
android-register-legacy-help = احتفظ هذا الهاتف ببيانات سجلات من النسخة السابقة من التطبيق. لم نتمكن من التحقق من الحساب الذي حفظها، لذلك لم نعرضها أو نرسلها. إن كنت تنتظر علامات قديمة، فتحقّق من سجل المدرسة واتصل بالإدارة قبل مسح بيانات التطبيق أو حذفه.
register-sync-not-on-roster = بقيت على هذا الهاتف علامات لتلاميذ لم يعودوا في قائمة السجل.
register-sync-review-roster = تحديث قائمة التلاميذ
register-discard-pending = حذف العلامات غير المرسلة
register-discard-confirm = هل تريد حذف العلامات غير المرسلة لهذا السجل من هذا الهاتف؟
register-proposed-mark = العلامة غير المرسلة:
register-proposed-ask-office = أُرسل السجل بالفعل. بقيت علامات لم تُرسل على هذا الهاتف. راجع الإدارة لتصحيحها.
register-correct-current = العلامة الحالية
register-correct-replacement = العلامة الجديدة
register-correct-choose = اختر العلامة الجديدة
register-correct-unchanged = اختر علامة تختلف عن العلامة الحالية.
register-correct-success = تم حفظ التصحيح.
register-corrected-flag = عُدِّل
register-history-title = سجل التصحيحات
register-history-empty = لا توجد تصحيحات على هذا السجل.
register-stale-unsent = توجد علامات غير مرسلة منذ أكثر من ٧٢ ساعة. أرسلها الآن أو احذفها يدويًا.
outstanding-title = سجلات الحضور المتأخرة
outstanding-empty = أُرسلت جميع السجلات المتوقعة.
outstanding-overdue = متأخر
outstanding-remind = تذكير
outstanding-reminded-toast = تم إرسال التذكير للمعلّم.
outstanding-totals = أُرسل في الموعد: { $on_time } من { $expected }
release-queue-title = سجلات بانتظار الإتاحة للأسر
release-queue-empty = لا توجد سجلات بانتظار الإتاحة.
release-action = إتاحة للأسر
release-done-toast = أُتيح السجل للأسر.
family-attendance-title = الحضور
family-attendance-empty = لا توجد سجلات حضور متاحة بعد.
contact-absent-title = الطلاب الغائبون اليوم
contact-absent-empty = لا يوجد طلاب غائبون أو متأخرون اليوم.
contact-not-called = لم يُتَّصل
contact-called = اتُّصل
contact-call-sheet-title = الاتصال بوليّ الأمر
contact-call-action = اتصال
contact-log-action = سجّل اتصالًا
contact-unverified = رقم غير موثّق
contact-outcome-reached = تم الرد
contact-outcome-no_answer = لا رد
contact-outcome-wrong_number = رقم خاطئ
contact-outcome-left_message = تُركت رسالة
contact-outcome-save = حفظ النتيجة
contact-attempts-title = محاولات الاتصال السابقة
contact-attempts-empty = لا توجد محاولات اتصال مسجّلة.
pupil-attendance-title = سجل حضور الطالب

## 013 readable records
records-not-started = لم يبدأ السجل
records-in-progress = السجل قيد التسجيل
records-sent = تم إرسال السجل
records-sent-by = أرسله
records-submitter-unknown = اسم المرسل غير متاح
records-not-sent-note = لم يُرسل السجل بعد.
records-teacher = المعلّم المسؤول
records-room = القاعة
records-pupil = الطالب
records-pupils = عدد الطلاب
records-counts = الأعداد حسب الحالة
records-counts-provisional = أعداد مؤقتة، لم يُرسل السجل بعد
records-recorded-at = وقت التسجيل
records-time-unrecorded = غير مسجّل
records-late-duration-unrecorded = مدة التأخر غير مسجّلة
records-correction-note = ملاحظة التصحيح
records-no-note = لا توجد ملاحظة
records-no-pupils = لا يوجد طلاب في هذه الحصة.
records-before-after = قبل التصحيح ثم بعده
records-corrected-by = صحّحه
records-corrected-at = وقت التصحيح
records-changed-to = تغيّر إلى
records-correction-preserves-history = التصحيح سجل جديد يحفظ العلامة الأصلية واسم المصحّح والوقت والسبب.
records-session = الحصة
records-decision = القرار
records-substitute = المعلّم البديل
records-person = الشخص
records-relationship = العلاقة
records-when = الوقت
records-reason = السبب
records-original-mark = العلامة الأصلية
records-notice = الإشعار
records-roster-title = طلاب السجل
records-recorded-not-arrival = وقت التسجيل ليس وقت الوصول
records-cover-end-replaced = استُبدل بقرار جديد
records-cover-end-absence_withdrawn = انتهى بسحب الغياب
records-cover-end-absence_amended = انتهى بتعديل الغياب

# Feature 005
inbox-title = رسائل المدرسة
inbox-office = إدارة المدرسة
inbox-received = الوارد
inbox-sent = المرسل
inbox-drafts = المسودات
inbox-view-unread = غير مقروء
inbox-thread-open = مفتوحة
inbox-archive = الأرشيف
inbox-unread = غير مقروءة: { $count }
inbox-no-notices = لا توجد إعلانات هنا
inbox-no-drafts = لا توجد مسودات
inbox-empty-draft = مسودة فارغة
inbox-more = عرض المزيد
inbox-new-draft = مسودة جديدة
inbox-compose = كتابة إعلان
inbox-body = نص الإعلان
inbox-audience = المستلمون
inbox-staff-scope = من العاملين؟
inbox-search-groups = ابحث عن مجموعة لإضافتها
inbox-search-staff = ابحث عن أحد العاملين لإضافته
inbox-search-empty = لا توجد نتائج مطابقة
inbox-groups = المجموعات
inbox-group-recipients = مستلمو الإعلان في المجموعات
inbox-guardians = الأولياء
inbox-students = التلاميذ
inbox-both = الأولياء والتلاميذ
inbox-all-staff = كل العاملين
inbox-teachers-only = المعلمون فقط
inbox-selected-staff = عاملون محددون
inbox-all-guardians = كل الأولياء المخوّلين
inbox-display-options = خيارات الإعلان
inbox-important = مهم
inbox-pinned = مثبّت
inbox-request-ack = اطلب تأكيد الاطّلاع
inbox-pin-until = التثبيت حتى تاريخ
inbox-preview = مراجعة قبل الإرسال
inbox-preview-count = عدد المستلمين: { $count }
inbox-preview-unavailable = أكمل نص الإعلان واختر مستلمين ضمن صلاحيتك.
inbox-publish = تأكيد الإرسال
inbox-save = حفظ كمسودة
inbox-saved = حُفظت المسودة
inbox-pending = بانتظار الحفظ
inbox-notice = إعلان المدرسة
problem-inbox-revision = تغيّرت المسودة. راجعها قبل الحفظ أو النشر.
problem-inbox-audience = تغيّر المستلمون. اعرض المعاينة من جديد.
problem-inbox-key-reused = سبق استعمال هذا الطلب مع بيانات مختلفة.
demo-mailbox-kind-inbox-push = إشعار دفع
demo-mailbox-kind-inbox-email = بريد صندوق الرسائل
inbox-filter-child = التصفية حسب الطفل
inbox-all-children = كل الأطفال
inbox-filter = تصفية
inbox-mark-opened = تسجيل فتح الإعلان
inbox-acknowledge = أؤكّد الاطّلاع
inbox-acknowledged = تم تأكيد الاطّلاع
problem-inbox-acknowledgement-unavailable = لا يمكن تأكيد الاطّلاع على هذا الإعلان الآن.
inbox-threads = المحادثات الخاصة
inbox-thread = محادثة خاصة
inbox-no-threads = لا توجد محادثات خاصة
inbox-office-enquiry = استفسار خاص إلى الإدارة
inbox-post = الرسالة
inbox-send = إرسال
inbox-private-reply = ردّ خاص
inbox-thread-reviewed = اطّلاع إداري
inbox-thread-resolved = تمت المعالجة
inbox-thread-assigned = أُسندت المحادثة
inbox-thread-opened = فُتحت المحادثة
inbox-review-reason = سبب الاطّلاع على المحادثة
inbox-review = سجّل السبب وافتح المحادثة
inbox-assignee = المكلّف بالمتابعة
inbox-assign = إسناد المحادثة
inbox-resolve = تمت المعالجة
inbox-recipient-status = حالة المستلمين
inbox-not-opened = لم يُفتح
inbox-opened = تم فتحه
inbox-no-recipients = لا توجد أسماء ضمن نطاق صلاحيتك
inbox-history = سجلّ الإعلان
inbox-minor-correction = تصحيح بسيط
inbox-significant-correction = تصحيح مهم
inbox-archived = أُرشف الإعلان
inbox-published = نُشر الإعلان
inbox-correct = تصحيح الإعلان
inbox-change-reason = السبب
inbox-fresh-ack = اطلب تأكيداً جديداً للتصحيح المهم
inbox-archive-notice = أرشفة الإعلان
inbox-settings = إعدادات صندوق الرسائل
inbox-office-primary = المكلّف باستفسارات الإدارة
inbox-office-backup = بديل متابعة الاستفسارات
inbox-urgent-primary = المكلّف بالمتابعة العاجلة
inbox-urgent-backup = بديل المتابعة العاجلة
inbox-default-assignment = التكليف الافتراضي
inbox-student-ages = الأعمار المسموح لها بإرسال الأسئلة
inbox-student-ages-hint = أدخل كل نطاق بشرطة وافصل النطاقات بفاصلة. اترك الحقل فارغاً لإيقاف الأسئلة.
inbox-author-corrections = السماح للمرسلين بتصحيح إعلاناتهم

inbox-alert-prompt = لديك تنبيه جديد في بريد المدرسة.
notification-school-alert = لديك تنبيه جديد من المدرسة.
inbox-att-absence-reported = أُبلغ عن غياب معلّم يوم { $date }. افتح مكتب التعويض لمعالجته.
inbox-att-absence-confirmed = أكّدت الإدارة غيابك يوم { $date }.
inbox-att-absence-withdrawn = سُحب الغياب المسجَّل يوم { $date }. راجع جدولك.
inbox-att-cover-decided = تغيّر التعويض لحصة { $group } يوم { $date } الساعة { $time }. راجع جدولك.
inbox-att-register-reminder = لم يُرسَل سجل حضور { $group } ليوم { $date } بعد.
inbox-att-visible = تحديث الحضور لـ{ $child }: { $mark }، { $group }، يوم { $date }.
inbox-att-arrived = سُجّل حضور { $child }: { $group }، يوم { $date } على الساعة { $time }.
inbox-alert-open = فتح بريد المدرسة
inbox-remind = تذكير من لم يؤكّد الاطّلاع بعد
inbox-reminded = أُرسل تذكير

inbox-alert-preferences = تفضيلات التنبيهات
inbox-email-enable = تفعيل التنبيه الاحتياطي بالبريد الإلكتروني
inbox-email-disable = إيقاف التنبيه الاحتياطي بالبريد الإلكتروني
inbox-push-enable = تفعيل الإشعارات الفورية
inbox-first-login-explanation = تصلك تنبيهات عن أخبار المدرسة المهمة. يمكنك تغيير التنبيهات الاختيارية لاحقًا من تفضيلات حسابك.
inbox-push-disable = إيقاف الإشعارات الفورية
inbox-push-unavailable = الإشعارات الفورية غير متاحة على هذا الجهاز.
inbox-push-still-in-inbox = لن تصلك إشعارات فورية، لكن إعلانات المدرسة تبقى متاحة في صندوق رسائل المدرسة.
inbox-no-longer-available = هذا الإعلان لم يعد متاحًا لك.

inbox-office-queue = طلبات الإدارة المسندة
inbox-handover = استلام المهام
inbox-claim-thread = استلام هذا الطلب
inbox-link-account = افتح هذا التنبيه بالحساب والدور المدرسي اللذين تلقّياه.
inbox-install = تثبيت تطبيق المدرسة
inbox-install-browser = من قائمة المتصفّح، اختر تثبيت التطبيق أو الإضافة إلى الشاشة الرئيسية. اقبل الدعوة هنا لفتح مساحة مدرستك.
inbox-contact-guardian = إرسال رسالة خاصة إلى وليّ أمر
inbox-family = الطالب ووليّ الأمر

inbox-request-failed = تعذّر إكمال الطلب في صندوق المدرسة.
inbox-corrected = إشعار مصحّح
inbox-reload-draft = تحميل أحدث نسخة والاحتفاظ بتعديلاتي
inbox-settings-enquiries = استفسارات العائلات
inbox-settings-enquiries-help = من يقرأ الاستفسارات الخاصة الموجّهة إلى الإدارة ويردّ عليها.
inbox-settings-urgent = الإعلانات العاجلة
inbox-settings-urgent-help = من يتصل بالعائلات التي لم تطّلع بعدُ على إعلان عاجل.
inbox-settings-in-charge = المسؤول
inbox-settings-backup = البديل
inbox-settings-default-admin = تلقائيًا: مسؤول الإدارة
inbox-settings-default-director = تلقائيًا: المدير
inbox-settings-questions = أسئلة الطلاب
inbox-settings-questions-help = الطلاب في هذه الأعمار يمكنهم إرسال سؤال خاص إلى الطاقم.
inbox-settings-questions-off = لا يمكن لأي طالب إرسال سؤال.
inbox-settings-age-band = من { $from } إلى { $to } سنة
inbox-settings-add-ages = إضافة فئة عمرية
inbox-settings-age-from = من سن
inbox-settings-age-to = إلى سن
inbox-settings-remove-ages = حذف الفئة العمرية
inbox-settings-corrections = تصحيح الإعلانات
inbox-settings-corrections-help = يمكن لمن أرسل إعلانًا أن يصحّحه بعد إرساله، ويرى المستلمون أنه صُحّح.
inbox-settings-saved = حُفظت إعدادات صندوق المدرسة
inbox-thread-active = محادثة مفتوحة
inbox-thread-unassigned = غير مسندة
inbox-log-call = سجّل محاولة التواصل وافتح لوحة الاتصال
inbox-dialer-unavailable = لوحة الاتصال غير متاحة على هذا الجهاز.
inbox-review-reference = مراجعة محادثة خاصة باستخدام معرّفها
inbox-thread-reference = معرّف المحادثة

# 011 — UI/UX cohesion, tabular workspaces and localized audit actions
ui-empty-cell = –
ui-col-name = الاسم
ui-col-id = الرقم المدرسي
ui-col-details = التفاصيل
ui-col-status = الحالة
ui-col-session = الحصص
ui-col-actions = الإجراءات
ui-col-date = التاريخ
ui-col-time = الوقت
ui-col-group = المجموعة
ui-col-programme = البرنامج
ui-col-term = الفصل
ui-col-room = القاعة
ui-col-teacher = المعلّم
ui-col-capacity = المسجّلون / السعة
ui-col-role = الصفة والعقد
ui-col-roles = أدوار النظام
ui-col-email = البريد الإلكتروني
ui-col-phone = التوثيق
ui-col-children = الأبناء المرتبطون
ui-col-since = منذ
ui-col-period = الفترة

daily-ops-nav-label = العمليات اليومية
ops-tab-today = اليوم
ops-tab-sessions = الحصص
ops-tab-cover = مكتب التعويض
ops-tab-outstanding = السجلات المتأخرة
ops-tab-absent = غياب التلاميذ
ops-tab-absences = غياب الموظفين
ops-tab-release = إصدار الحضور
ops-tab-settings = إعدادات الحضور

inbox-new-notice = كتابة إعلان
enrol-guardian-2-toggle = إضافة وليّ أمر ثانٍ (اختياري)
enrol-guardian-3-toggle = إضافة وليّ أمر ثالث (اختياري)
roster-ended-toggle = العضويات السابقة المنتهية

audit-action-student-created = تسجيل طالب
audit-action-student-updated = تعديل بيانات طالب
audit-action-student-status-changed = تغيير حالة طالب
audit-action-guardian-created = إضافة وليّ أمر
audit-action-guardian-updated = تعديل بيانات وليّ أمر
audit-action-guardian-verified = توثيق هوية وليّ أمر
audit-action-guardian-link-created = ربط وليّ أمر بطالب
audit-action-guardian-link-changed = تعديل صلة وليّ أمر
audit-action-guardian-link-ended = إنهاء صلة وليّ أمر
audit-action-guardian-link-reordered = إعادة ترتيب أولوية الاتصال
audit-action-contact-number-added = إضافة رقم هاتف
audit-action-contact-number-changed = تعديل رقم هاتف
audit-action-duplicate-resolved = البتّ في اشتباه تكرار
audit-action-group-created = إنشاء مجموعة
audit-action-group-updated = تعديل مجموعة
audit-action-group-archived = أرشفة مجموعة
audit-action-teaching-assignment-created = إسناد تدريس مجموعة
audit-action-teaching-assignment-ended = إنهاء إسناد تدريس
audit-action-group-enrolment-created = تسجيل طالب في مجموعة
audit-action-group-enrolment-ended = إنهاء عضوية طالب في مجموعة
audit-action-group-enrolment-transferred = نقل طالب بين مجموعتين
audit-action-group-enrolment-capacity-overridden = تجاوز سعة مجموعة بسبب مبرّر
audit-action-staff-created = إضافة موظف
audit-action-staff-updated = تعديل بيانات موظف
audit-action-staff-ended = إنهاء فترة عمل موظف
audit-action-staff-availability-replaced = تحديث أوقات التفرّغ
audit-action-academic-year-created = إنشاء سنة دراسية
audit-action-academic-year-updated = تعديل سنة دراسية
audit-action-term-created = إنشاء فصل دراسي
audit-action-term-updated = تعديل فصل دراسي
audit-action-programme-created = إنشاء برنامج تعليمي
audit-action-programme-updated = تعديل برنامج تعليمي
audit-action-room-created = إضافة قاعة
audit-action-room-updated = تعديل قاعة
audit-action-room-archived = أرشفة قاعة
audit-action-calendar-exception-drafted = إعداد استثناء في التقويم
audit-action-calendar-exception-updated = تعديل استثناء في التقويم
audit-action-calendar-exception-discarded = إلغاء مسودة استثناء
audit-action-calendar-exception-published = نشر استثناء في التقويم
audit-action-calendar-exception-withdrawn = سحب استثناء من التقويم
audit-action-timetable-cloned = نسخ جدول أسبوعي
audit-action-timetable-discarded = حذف مسودة جدول أسبوعي
audit-action-timetable-published = نشر جدول أسبوعي
audit-action-timetable-withdrawn = سحب جدول أسبوعي
audit-action-timetable-materialised = توليد حصص الجدول
audit-action-session-change-published = تعديل حصة دراسية
audit-action-session-cancelled = إلغاء حصة دراسية
audit-action-session-reinstated = إعادة تفعيل حصة دراسية
audit-action-timetable-change-applied = تغيّر في الجدول
audit-action-timetable-change-undone = تراجع عن تغيير في الجدول
audit-field-timetable-change = التغيير
audit-field-timetable-scope = المدى
audit-timetable-change-move = نقل
audit-timetable-change-teacher = أستاذ
audit-timetable-change-room = قاعة
audit-timetable-change-swap = تبادل
audit-timetable-change-cancel = إلغاء
audit-timetable-change-add = إضافة
audit-timetable-change-undo = تراجع
audit-timetable-scope-once = هذه المرة فقط
audit-timetable-scope-weekly = كل أسبوع
audit-action-absence-reported = الإبلاغ عن غياب موظف
audit-action-absence-updated = تعديل بلاغ غياب
audit-action-absence-confirmed = تأكيد غياب موظف
audit-action-absence-withdrawn = سحب بلاغ غياب
audit-action-absence-amended = تعديل فترة غياب مؤكّدة
audit-action-register-submitted = إرسال سجل الحضور
audit-action-register-submitted-late = إرسال متأخر لسجل الحضور
audit-action-register-released = إصدار الحضور للأسر
audit-action-register-reminded = إرسال تذكير بسجل الحضور
audit-action-attendance-corrected = تصحيح علامة حضور
audit-action-cover-decided = اتخاذ قرار تعويض حصة
audit-action-cover-changed = تعديل قرار تعويض حصة
audit-action-attendance-settings-updated = تعديل إعدادات الحضور
audit-action-cover-coordinator-designated = تعيين منسّق التعويض
audit-action-cover-coordinator-ended = إنهاء تكليف منسّق التعويض
audit-action-contact-attempted = تسجيل محاولة تواصل مع أسرة
audit-action-notice-published = نشر إشعار مدرسي
audit-action-notice-corrected = تصحيح إشعار مدرسي
audit-action-notice-archived = أرشفة إشعار مدرسي
audit-action-notice-reminded = تذكير بتأكيد الاطّلاع
audit-action-thread-opened = فتح محادثة خاصة
audit-action-thread-reviewed = مراجعة محادثة خاصة
audit-action-inbox-settings-updated = تعديل إعدادات صندوق الرسائل
audit-action-student-enrolled = قيد طالب في المدرسة
audit-action-student-withdrawn = انسحاب طالب من المدرسة
audit-action-school-provisioned = تهيئة فضاء المدرسة

## Homes in the Waha layout (012 FR-021 to FR-027)

home-greeting-morning = صباح الخير، { $name }
home-greeting-evening = مساء الخير، { $name }
home-now = الآن { $time }
home-action-enrol = تسجيل طالب
home-action-new-notice = كتابة إعلان
home-decisions-title = ما يحتاج متابعتك
home-decisions-calm = لا شيء يحتاجك الآن، كل شيء على ما يرام.
home-decision-registers = سجلات حضور لم تُرسل هذا الأسبوع
home-decision-registers-oldest = أقدمها { $group } · { $date } · { $time }
home-decision-registers-action = مراجعة السجلات
home-remind = تذكير المعلّم
home-remind-submitted = أُرسل هذا السجل قبل قليل.
home-decision-absent = تلاميذ غائبون لم يُتَّصل بأسرهم
home-decision-absent-action = مراجعة
home-decision-enrolment = طلبات تسجيل بانتظار موافقتك
home-decision-enrolment-unverified = طلبات لم يُؤكَّد فيها رقم وليّ الأمر أو صلته: { $count }
home-decision-enrolment-action = مراجعة الطلبات
home-decision-uncovered = حصص غير مغطاة
home-decision-uncovered-none = لكل حصص اليوم معلّم، لا شيء يحتاج تعويضًا.
home-decision-uncovered-some = بعض حصص اليوم تحتاج معلّمًا بديلًا.
home-decision-uncovered-action = مكتب التعويض
home-decision-notice = عائلات لم تقرأ آخر إعلان
home-decision-notice-action = متابعة القراءة
home-decision-contracts = عقود تنتهي خلال 120 يومًا
home-decision-contracts-action = الموظفون
home-marks-title = حضور اليوم
home-marks-of = حاضرًا من { $expected } متوقعًا
home-marks-unexcused = غيابات بلا عذر: { $count }
home-marks-absent-list = قائمة الغائبين
home-marks-empty = لم يُرسل أي سجل اليوم بعد.
home-marks-expected = متوقَّعًا اليوم
home-and-more-people = وغيرهم: { $count }
home-and-more-groups = وغيرها: { $count }
home-info-contract = { $name }، ينتهي { $date }
home-open-groups = كل المجموعات
home-timeline-title = حصص اليوم
home-timeline-done = حصص انتهت اليوم: { $count }
home-timeline-empty = لا حصص متبقية اليوم.
home-groups-count = عدد المجموعات: { $count }
home-groups-full = ممتلئة
home-groups-seats = المقاعد المشغولة { $seats } · مجموعات ممتلئة: { $full }
home-notice-title = آخر إعلان
home-notice-read = قرأته { $opened } من { $families } عائلة
home-finance-empty = متابعة الرسوم والأجور غير متاحة في هذا الإصدار.
home-details = التفاصيل
home-decision-uncovered-first = أولها { $group } · { $time }
home-marks-hint = المتوقَّعون: طلاب حصص اليوم التي بدأت حتى الآن.
home-open-today = كل حصص اليوم
home-open-notice = فتح الإعلان

## Family homes (012 FR-023, FR-024)

family-today-title = اليوم، { $date }
family-today-word = اليوم
family-today-present =
    { $gender ->
        [female] وصلت في الموعد إلى { $group }.
       *[male] وصل في الموعد إلى { $group }.
    }
family-today-late =
    { $gender ->
        [female] وصلت متأخرة إلى { $group }.
       *[male] وصل متأخرًا إلى { $group }.
    }
family-today-absent =
    { $gender ->
        [female] غابت عن { $group }.
       *[male] غاب عن { $group }.
    }
family-today-excused =
    { $gender ->
        [female] غابت بعذر عن { $group }.
       *[male] غاب بعذر عن { $group }.
    }
family-today-none = لم يُسجَّل حضور اليوم بعد.
family-week-title = هذا الأسبوع
family-next-title = اليوم الدراسي القادم
family-next-none = لا حصص مقرّرة في الأيام القادمة.
family-call = اتصال بالمدرسة
family-message = مراسلة المدرسة

## List summaries (012 FR-031)

students-stat-enrolled = مسجّلون
students-stat-applicants = بانتظار التسجيل
students-stat-attention = يحتاجون متابعة
staff-stat-active = موظفون حاليون
staff-stat-limited = عرضيون وخارجيون
staff-stat-ending = عقود تنتهي خلال 120 يومًا
staff-stat-starting = يبدؤون قريبًا
groups-stat-open = مجموعات مفتوحة
groups-stat-seats = المقاعد المشغولة
groups-stat-full = مجموعات ممتلئة
people-stat-persons = أشخاص مسجّلون
people-stat-active = لهم دور فعّال
people-stat-invited = دعوات بانتظار الرد

# 012 android: register, family and teacher homes, bottom bar (feature 012 US2, US3, US6)
register-overline = سجل الحضور · { $date }
register-marked-of-total = { $done } من { $total } سُجّلوا
register-remaining = بقي { $n }
register-all-marked = سُجّل الجميع
register-section-unmarked = لم يُسجَّلوا بعد
register-section-marked = تم تسجيلهم
register-section-marked-hint = الغياب والتأخر أولًا
nav-registers = السجلات
nav-week = الأسبوع
nav-attendance = الحضور
nav-messages = الرسائل
greeting-morning = صباح الخير، { $name }
greeting-evening = مساء الخير، { $name }
list-pair = { $who } و{ $name }
family-today-overline = اليوم، { $date }
family-today-detail = حصة { $group } · { $time }
family-today-not-published = لم يُنشر حضور اليوم بعد
family-today-no-class = لا توجد حصص اليوم.
family-not-published-short = لم يُنشر
family-this-week = هذا الأسبوع
family-today-short = اليوم
family-action-call = اتصال بالمدرسة
family-action-message = مراسلة المدرسة

## 015 Android: dates, failures, family, absences and timetables (native presentation)
android-selected = محدد
android-unread-count = { $count } غير مقروءة
android-failure-session = انتهت جلستك. سجّل الدخول من جديد.
android-failure-denied = لا يتيح لك دورك الحالي فتح هذه الصفحة.
android-home-unreadable = تعذّر عرض بعض العناصر في هذا الإصدار.
android-family-unavailable = تعذّر تحميل بيانات اليوم. أعد المحاولة.
android-family-no-class-short = لا حصة
android-absence-span-label = المدة
android-absence-all-day = يوم كامل
android-absence-hours = ساعات محددة
android-absence-start-date = تاريخ البداية
android-absence-end-date = تاريخ النهاية
android-absence-start-time = وقت البداية
android-absence-end-time = وقت النهاية
android-absence-zone-note = التوقيت حسب توقيت المدرسة: { $zone }
android-absence-error-order = يجب أن تكون النهاية بعد البداية.
android-absence-error-late-reason = اكتب سبب تسجيل الغياب بعد بدايته.
## end 015 Android native presentation, part 1

## 015 Android: inbox, enquiry, register and account (native presentation)
android-enquiry-unavailable = لا يمكنك مراسلة المدرسة من هذا الحساب. اتّصل بالمدرسة.
android-enquiry-about = بخصوص أي من الأبناء؟
android-enquiry-about-one = بخصوص: { $name }
android-notification-settings = فتح إعدادات الإشعارات
android-register-missing = ما زال يلزم تسجيل: { $names }
android-register-needs-mark = يحتاج إلى تسجيل
android-register-role-ended = لم يعد بإمكانك إرسال هذا السجل. سلّم العلامات إلى مكتب المدرسة، ثم احذفها من هذا الهاتف.
android-correction-reason-required = اكتب سببًا من ثلاثة أحرف على الأقل.
## end 015 Android native presentation, part 2

## 015 Android: unavailable data and failures (native presentation)
android-schedule-unavailable = تعذّر تحميل الجدول.
android-failure-other = حدث خطأ ما. حاول مرة أخرى بعد قليل.
android-invite-start-date = تاريخ البدء
## end 015 Android native presentation, part 3
family-notice-title = إعلان من المدرسة
family-notice-new = إعلان جديد من المدرسة
family-notice-open = قراءة
family-next-sessions-title = الحصص القادمة · { $date }
family-no-next-sessions = لا حصص في الأيام القادمة
family-all-attendance = كل الحضور
family-guardian-of =
    { $gender ->
        [female] وليّة أمر { $who }
       *[male] وليّ أمر { $who }
    }
register-pupil-count =
    { $count ->
        [zero] لا تلاميذ
        [one] تلميذ واحد
        [two] تلميذان
        [few] { $n } تلاميذ
        [many] { $n } تلميذًا
       *[other] { $n } تلميذ
    }

# 015 T006: office daily work, cover choices, calls and notices (FR-013, FR-026 to FR-029)
home-action-report-absence = الإبلاغ عن غيابي
cover-action-decide = قرار التعويض
cover-options-intro = اختر ما يحدث لهذه الحصة أثناء غياب معلّمها: تكليف بديل، أو تركها بلا تغطية مع ملاحظة، أو إلغاؤها.
cover-options-current = القرار الحالي: { $status }
cover-options-none-free = لا يوجد معلّم متاح دون استثناء.
cover-section-assign = تكليف بديل
cover-section-uncovered = تركها بلا تغطية
cover-section-uncovered-hint = تبقى الحصة في مكتب التعويض على أنها تحتاج إلى تغطية. الملاحظة مطلوبة.
cover-section-cancel = إلغاء الحصة
cover-section-cancel-hint = استخدم هذا الخيار إذا لن تُعقد الحصة. سيُطلب منك التأكيد في الخطوة التالية.
cover-cancel-confirm-title = تأكيد إلغاء الحصة
cover-cancel-confirm-what = هل تريد إلغاء حصة { $group } يوم { $date } ({ $time })؟
cover-cancel-confirm-note = يُسجَّل قرار الإلغاء باسمك وبوقته ويبقى في سجل القرارات. لا يتغيّر شيء قبل التأكيد.
cover-cancel-confirm-action = تأكيد إلغاء الحصة
cover-cancel-keep = إبقاء الحصة
problem-absence-confirm-refused = لم يعد من الممكن تأكيد هذا الغياب. حالته الحالية معروضة في هذه الصفحة.
attendance-settings-mode-ask = اطلب من المدير تغييره.
guardians-invitation-ask = يستطيع المدير دعوة هذا الشخص وإدارة حسابه.
contact-outcome-label = نتيجة الاتصال
contact-outcome-choose = اختر نتيجة الاتصال
contact-record-outcome = تسجيل نتيجة الاتصال
contact-pending-outcome = اتُّصل في { $time } · لم تُسجَّل النتيجة بعد
contact-col-guardian = وليّ الأمر
contact-saved-toast = تم حفظ الاتصال.

ops-setup-title = إنشاء مدرسة
ops-setup-intro = أنشئ المدرسة وادع مديرها الأول. تصبح المدرسة نشطة عندما يقبل المدير الدعوة.
ops-setup-name-ar = اسم المدرسة بالعربية
ops-setup-name-latin = اسم المدرسة بالحروف اللاتينية (اختياري)
ops-setup-slug = عنوان المدرسة
ops-setup-slug-help = يصبح هذا المعرّف عنوان المدرسة على manbitna.com.
ops-setup-slug-invalid = استخدم من ٣ إلى ٤٠ حرفًا لاتينيًا صغيرًا أو رقمًا أو شرطة. ابدأ وانتهِ بحرف أو رقم؛ العناوين المحجوزة والبادئة xn-- غير مسموحة.
ops-setup-slug-taken = عنوان المدرسة مستخدم بالفعل. اختر عنوانًا آخر.
ops-setup-timezone = المنطقة الزمنية
ops-setup-currency = العملة
ops-setup-currency-help = أدخل رمز العملة من ثلاثة أحرف كبيرة. يُحدَّد عدد الخانات العشرية تلقائيًا.
ops-setup-director = المدير الأول
ops-setup-director-name-ar = اسم المدير بالعربية
ops-setup-director-name-latin = اسم المدير بالحروف اللاتينية (اختياري)
ops-setup-director-email = البريد الإلكتروني للمدير
ops-setup-submit = إنشاء المدرسة وإرسال الدعوة
ops-setup-working = جارٍ إنشاء المدرسة ووضع الدعوة في قائمة الإرسال…
ops-first-title = دعوة المدير الأول
ops-first-email = البريد الإلكتروني للدعوة
ops-first-state = حالة الدعوة
ops-first-queued = في قائمة الإرسال
ops-first-sent = أُرسلت
ops-first-none = لا توجد دعوة للمدير الأول لهذه المدرسة.
ops-first-resend = إرسال رابط جديد
ops-first-resend-help = يحل الرابط الجديد محل السابق. اترك حقل البريد فارغًا لاستخدام العنوان الحالي.
ops-first-corrected-email = البريد الإلكتروني المصحح (اختياري)
ops-first-working = جارٍ وضع الدعوة الجديدة في قائمة الإرسال…
ops-first-send-failed = تعذّر وضع الدعوة في قائمة الإرسال. حُفظت المدرسة؛ أرسل رابطًا جديدًا أدناه.

# 018 — School directories
teachers-directory-title = المعلّمون
employees-directory-title = الموظفون
teachers-directory-add = إضافة معلّم
directory-print-action = طباعة القائمة
directory-print-empty = لا توجد نتائج للطباعة
directory-print-next = الدفعة التالية للطباعة
audit-action-directory-printed = تجهيز قائمة للطباعة
directory-more = عرض المزيد

## 046 phone data view (DataView.kt, DataView.swift)
mobile-data-view-select = تحديد
mobile-data-view-selected = حُدّد { $n }
mobile-data-view-select-all = تحديد الكل ({ $n })
mobile-data-view-unselect = إلغاء التحديد
mobile-data-view-print-selected = طباعة المحدّد
mobile-data-view-sheet = تصفية وترتيب
mobile-data-view-results = عرض النتائج ({ $n })
mobile-data-view-results-plain = عرض النتائج
mobile-data-view-clear = مسح
mobile-data-view-sort = الترتيب
mobile-data-view-sort-default = الترتيب المعتاد
mobile-data-view-none = لا نتائج بهذه التصفية
mobile-data-view-none-hint = جرّب كلمة أخرى أو امسح التصفية.
mobile-data-view-failed = تعذّر تحميل القائمة.
mobile-data-view-more = إجراءات أخرى · { $name }
mobile-data-view-count = { $shown } من { $total }
mobile-data-view-remove = إزالة { $name }
mobile-data-view-views = العرض

# 006 family tuition
finance-nav-label = أقسام المالية
tuition-followup-title = متابعة الرسوم
tuition-payer-title = حساب وليّ الأمر
tuition-charge-title = المستحَق
tuition-new-charge-title = مستحَق جديد
tuition-schedules-title = جداول الرسوم
tuition-generate-title = توليد رسوم الشهر
tuition-reconciliation-title = المطابقة اليومية
tuition-statement-title = كشف الحساب
tuition-settings-title = إعدادات الرسوم
tuition-status-due = مستحق
tuition-status-overdue = متأخر
tuition-status-paid = مدفوع
tuition-status-waived = مُعفى
tuition-status-partly-paid = مدفوع جزئيًا
tuition-kind-tuition = رسوم دراسية
tuition-kind-opening-balance = رصيد افتتاحي
tuition-kind-other = رسوم أخرى
tuition-adjustment-discount = تخفيض
tuition-adjustment-waiver = إعفاء
tuition-adjustment-cancellation = إلغاء
tuition-adjustment-correction = تصحيح
tuition-payment-kind-payment = دفعة
tuition-payment-kind-reversal = إلغاء دفعة
tuition-payment-kind-refund = استرجاع
tuition-method-cash = نقدًا
tuition-method-transfer = تحويل
tuition-filter-status = الحالة
tuition-filter-group = المجموعة
tuition-filter-month = الشهر
tuition-months = الأشهر
tuition-filter-search = بحث بالاسم
tuition-filter-apply = تطبيق
tuition-summary-charged = المطلوب
tuition-summary-collected = المحصَّل
tuition-summary-overdue = المتأخر
tuition-preview-new = سيُضاف
tuition-preview-already-charged = مُضاف سابقًا
tuition-preview-no-payer = بلا وليّ أمر دافع
problem-amount-invalid = أدخل مبلغًا صحيحًا أكبر من الصفر.
problem-allocation-exceeds-payment = التوزيع يتجاوز مبلغ الدفعة.
problem-allocation-exceeds-outstanding = التوزيع يتجاوز المتبقي على المستحَق.
problem-allocation-wrong-payer = هذا المستحَق على وليّ أمر آخر.
problem-refund-exceeds-credit = المبلغ المسترجَع يتجاوز رصيد وليّ الأمر.
problem-already-reversed = أُلغيت هذه العملية من قبل.
problem-above-approval-limit = المبلغ فوق حدّ الموافقة: يلزم قرار المدير.
problem-adjustment-below-paid = لا يمكن أن ينزل المستحَق تحت ما دُفع.
problem-instalments-mismatch = مجموع الأقساط لا يساوي المبلغ.
problem-preview-changed = تغيّرت القائمة منذ المعاينة. راجعها ثم أعد التأكيد.
problem-no-payer = لا وليّ أمر دافع لهذا التلميذ.
nav-tuition = الرسوم
section-recent-payments = آخر الدفعات
empty-recent-payments = لا دفعات مسجَّلة بعد.
currency-DZD = د.ج
audit-action-tuition-charges-posted = توليد رسوم الشهر
audit-action-tuition-charge-added = إضافة مستحَق
audit-action-tuition-charge-adjusted = تعديل مستحَق
audit-action-tuition-payment-recorded = تسجيل دفعة
audit-action-tuition-payment-allocated = توزيع دفعة
audit-action-tuition-payment-reversed = إلغاء دفعة
audit-action-tuition-refund-recorded = تسجيل استرجاع
audit-action-tuition-schedule-created = إنشاء جدول رسوم
audit-action-tuition-schedule-archived = أرشفة جدول رسوم
audit-action-tuition-settings-updated = تعديل إعدادات الرسوم
tuition-adjust = تعديل المستحَق
tuition-adjust-amount-help = مبلغ التخفيض. للتصحيح اكتب الفرق، وابدأه بـ - للإنقاص.
tuition-adjusted-amount = المبلغ بعد التعديل
tuition-adjustment = نوع التعديل
tuition-adjustments = التعديلات
tuition-adjustments-empty = لا تعديلات على هذا المستحَق.
tuition-allocations = الدفعات المخصومة
tuition-allocations-empty = لم يُدفع شيء على هذا المستحَق بعد.
tuition-amount = المبلغ
tuition-approval-limit = حدّ الموافقة
tuition-approval-limit-help = فوق هذا المبلغ لا يسجّل التعديلَ إلا المدير. صفر يعني أن كل تعديل يحتاج المدير.
tuition-approval-limit-note = حدّ الموافقة { $limit }. فوقه لا يسجّل التعديلَ إلا المدير.
tuition-approved-by = وافق عليه
tuition-date = التاريخ
tuition-description = الوصف
tuition-due-day = يوم { $day } من الشهر
tuition-due-day-help = من 1 إلى 28.
tuition-due-day-label = يوم الاستحقاق
tuition-due-on = تاريخ الاستحقاق
tuition-due-on-help = مثال: 2026-10-05. اتركه فارغًا إن قسّمت المبلغ أقساطًا.
tuition-error-description = اكتب وصفًا من 120 حرفًا على الأكثر.
tuition-error-due-day = اختر يومًا من 1 إلى 28.
tuition-error-due-on = أدخل تاريخ الاستحقاق أو الأقساط.
tuition-error-instalment-line = أكمل كل قسط بمبلغ وتاريخ.
tuition-error-month = اختر الشهر.
tuition-error-name = اكتب اسمًا من 80 حرفًا على الأكثر.
tuition-error-payer = اختر وليّ الأمر الدافع.
tuition-error-source = الرصيد الافتتاحي يحتاج مرجعه في السجلات السابقة.
tuition-error-target = اختر برنامجًا أو مجموعة.
tuition-instalment = القسط
tuition-instalments = الأقساط
tuition-instalments-help = اختياري. يجب أن يساوي مجموع الأقساط المبلغ.
tuition-kind = النوع
tuition-month-help = مثال: 2026-10.
tuition-notice-adjusted = سُجّل التعديل.
tuition-notice-charge-added = أُضيف المستحَق.
tuition-notice-posted = أُضيفت رسوم الشهر: { $count } بمجموع { $amount }.
tuition-notice-schedule-archived = أُرشف جدول الرسوم.
tuition-notice-schedule-saved = أُضيف جدول الرسوم.
tuition-outstanding = المتبقي
tuition-paid-amount = المدفوع
tuition-payer = وليّ الأمر الدافع
tuition-preview = المعاينة
tuition-preview-empty = لا تلاميذ مسجَّلون في أول يوم من هذا الشهر.
tuition-reason = السبب
tuition-schedule-add = إضافة جدول رسوم
tuition-schedule-archive = أرشفة
tuition-schedule-archive-effect = لن يُستعمل في توليد الرسوم. تبقى المستحقات السابقة كما هي.
tuition-schedule-name = جدول الرسوم
tuition-schedule-pick = اختر جدول الرسوم
tuition-schedule-target = البرنامج أو المجموعة
tuition-schedule-target-group = مجموعة
tuition-schedule-target-pick = اختر
tuition-schedule-target-programme = برنامج
tuition-schedules-empty = لا جداول رسوم بعد.
tuition-source-reference = المرجع في السجلات السابقة
tuition-source-reference-help = للرصيد الافتتاحي فقط.
tuition-student = التلميذ
tuition-student-none = لم نجد تلميذًا بهذا الاسم.
tuition-student-search-help = اكتب اسم التلميذ أو رقمه المدرسي.
tuition-generate-confirm =
    { $count ->
        [zero] لا رسوم جديدة
        [one] إضافة مستحَق واحد
        [two] إضافة مستحَقَّين
        [few] إضافة { $count } مستحَقات
        [many] إضافة { $count } مستحَقًّا
       *[other] إضافة { $count } مستحَق
    }
tuition-children = الأبناء
tuition-credit = رصيد دائن
tuition-allocated = المخصَّص
tuition-method = طريقة الدفع
tuition-reference = المرجع
tuition-received-on = تاريخ الاستلام
tuition-date-help = مثال: 2026-10-05
tuition-record-payment = تسجيل دفعة
tuition-record-and-receipt = تسجيل الدفعة وعرض الوصل
tuition-pay-action = دفع
tuition-refund = إرجاع مبلغ
tuition-refund-title = إرجاع مبلغ من الرصيد
tuition-allocate-credit = تخصيص الرصيد
tuition-charges = المستحقات
tuition-charges-empty = لا مستحقات على هذا الدافع.
tuition-payments = الدفعات
tuition-payments-empty = لا دفعات بعد.
tuition-open-charges-empty = لا مستحقات مفتوحة؛ يبقى المبلغ كله رصيدًا.
tuition-fill = توزيع المبلغ
tuition-remainder-credit = يبقى رصيدًا
tuition-billed-to-other = باسم دافع آخر
tuition-reverse = إلغاء بقيد عكسي
tuition-reverse-title = إلغاء دفعة
tuition-reverse-and-replace = إلغاء وتسجيل الدفعة الصحيحة
tuition-reversed = مُلغاة
tuition-replaced-by = استُبدلت بـ
tuition-open-account = حساب الدافع
tuition-notice-payment = سُجّلت الدفعة.
tuition-notice-allocated = خُصّص الرصيد.
tuition-notice-reversed = أُلغيت الدفعة، وبقيت ظاهرة.
tuition-notice-refund = سُجّل الإرجاع.
tuition-unallocated-confirm = لم يُوزَّع كل المبلغ على المستحقات المفتوحة. راجع التوزيع ثم سجّل من جديد.
tuition-keep-credit = أبقِ الباقي رصيدًا
tuition-payment-repeated = هذه الدفعة مسجَّلة من قبل. لم تُسجَّل دفعة جديدة.
tuition-open-total = مجموع المستحقات المفتوحة
tuition-pay-all = دفع كل المستحق
tuition-record-only = تسجيل دون عرض الوصل
tuition-received-net = المقبوض
tuition-refunded-total = المُرجَع
tuition-reversed-total = الملغى
tuition-net-total = الصافي
tuition-range-today = اليوم
tuition-range-month = هذا الشهر
tuition-view-family = حسب العائلة
tuition-write-payer = مراسلة وليّ الأمر
tuition-reminder-draft = نذكّركم بمبلغ { $amount } المتأخر عن { $months }.
tuition-nothing-due = لا شيء مستحق على هذا التلميذ.
tuition-generate-sum = { $count } سيُضاف بمجموع { $amount }
tuition-generate-skipped = { $count } بلا وليّ أمر دافع
tuition-above-limit = المبلغ فوق حدّ الموافقة ({ $limit }): يلزم قرار المدير.
tuition-write-director = مراسلة المدير
tuition-limit-draft = أطلب قراركم في { $kind } بمبلغ { $amount } على «{ $charge }» للتلميذ { $student }. السبب: { $reason }
tuition-charge-add = إضافة المستحَق
tuition-payer-search = اسم الدافع أو التلميذ أو الرقم المدرسي
tuition-payer-search-contact = اسم الدافع أو التلميذ أو الرقم المدرسي أو الهاتف
receipt-two-copies = تُطبع نسختان: للوليّ وللمدرسة
tuition-error-allocation-empty = أدخل مبلغًا لمستحق واحد على الأقل.
tuition-error-date = أدخل تاريخًا مثل 2026-10-05.
tuition-error-reference = المرجع طويل جدًا (80 حرفًا على الأكثر).
tuition-filter-any = الكل
tuition-filter-programme = البرنامج
tuition-view = العرض
tuition-view-charge = حسب المستحَق
tuition-view-student = حسب التلميذ
tuition-found = النتائج
tuition-followup-empty = لا مستحقات تطابق هذا الاختيار.
tuition-next-page = الصفحة التالية
tuition-pick-payer = اختيار الدافع
tuition-payers-empty = لا دافع بهذا الاسم.
tuition-from = من
tuition-to = إلى
tuition-home-title = الرسوم
tuition-home-overdue = متأخرات
tuition-home-recent = آخر الدفعات
tuition-home-open = فتح المتابعة

# 020: the teacher's check-in code

# 020: the student's scan
check-in-scan = امسح بطاقة طالب
check-in-again = امسح البطاقة التالية
check-in-sending = جارٍ تسجيل الحضور…
check-in-unavailable = الكاميرا غير متاحة. يمكنك تسجيل الحضور يدويًا.
check-in-outcome-accepted = سُجّل الحضور.
check-in-outcome-already-recorded = الحضور مسجّل من قبل.
check-in-outcome-already-taken = سبق تسجيل حضور هذا الطالب.
check-in-outcome-not-on-roster = هذا الطالب ليس في قائمة الحضور هذه.
check-in-outcome-invalid = هذا الرمز لا يطابق بطاقة حضور من مدرستك.
check-in-outcome-closed = المسح مغلق لسجل الحضور هذا.
check-in-outcome-disabled = أوقفت المدرسة تسجيل الحضور بالبطاقات.

## 021: school inventory
inventory-title = الجرد
inventory-add = إضافة عناصر
inventory-number = الرقم
inventory-number-help = اتركه فارغًا ليأخذ الرقم التالي: { $next }
inventory-quantity = العدد
inventory-quantity-help = للعناصر المتماثلة، من { $min } إلى { $max }، بأرقام متتالية
inventory-type = النوع
inventory-room = القاعة
inventory-no-room = بلا قاعة
inventory-condition = الحالة
inventory-condition-good = سليم
inventory-condition-repair = يحتاج إصلاحًا
inventory-note = ملاحظة
inventory-count = عدد العناصر: { $count }
inventory-empty = لا توجد عناصر
inventory-filter-all-rooms = كل القاعات
inventory-filter-all-types = كل الأنواع
inventory-state-service = كل ما هو في الخدمة
inventory-state-retired = المسحوبة من الخدمة
inventory-notice-added = تمت الإضافة
inventory-notice-saved = تم الحفظ
inventory-notice-retired = سُحب العنصر من الخدمة
inventory-notice-restored = أُعيد العنصر إلى الخدمة
inventory-bulk-move = نقل إلى قاعة
inventory-bulk-condition = تغيير الحالة
inventory-bulk-retire = سحب من الخدمة
inventory-notice-changed = عدد العناصر المعدَّلة: { $count }
inventory-save = حفظ
inventory-retire = سحب من الخدمة
inventory-retire-effect = للعنصر المكسور أو المفقود أو المُهدى. يبقى رقمه وسجلّه.
inventory-restore = إعادة إلى الخدمة
inventory-reason = السبب
inventory-retired-note = هذا العنصر مسحوب من الخدمة
inventory-history = السجل
inventory-error-number = أدخل رقمًا صحيحًا من { $min } إلى { $max }
inventory-error-taken = هذا الرقم مستعمل
inventory-error-quantity = أدخل عددًا من { $min } إلى { $max }
inventory-error-type = اكتب النوع، { $max } حرفًا على الأكثر
inventory-error-note = الملاحظة { $max } حرف على الأكثر
inventory-error-contact = لا تكتب بريدًا إلكترونيًا أو رقم هاتف هنا
inventory-error-room = اختر قاعة من القائمة
inventory-error-condition = اختر «سليم» أو «يحتاج إصلاحًا»
inventory-error-reason = اكتب سببًا من ٣ إلى ٢٠٠ حرف
audit-action-inventory-item-created = إضافة عنصر إلى الجرد
audit-action-inventory-item-updated = تعديل عنصر في الجرد
audit-action-inventory-item-retired = سحب عنصر من الخدمة
audit-action-inventory-item-restored = إعادة عنصر إلى الخدمة
audit-field-item-number = الرقم
audit-field-type = النوع
audit-field-room = القاعة
audit-field-needs-repair = يحتاج إصلاحًا
audit-field-note = ملاحظة
audit-value-yes = نعم
audit-value-no = لا


# 022 FR-014: the empty right pane of a list and detail layout on a tablet.
master-detail-choose = اختر عنصرًا من القائمة لعرض تفاصيله.
# 017 iPhone: UX audit of 2026-12-12
tuition-payment-uncertain = لم نتأكد من تسجيل الدفعة. افتح الحساب وتحقق قبل تسجيلها مرة أخرى.
tuition-payment-check = تحقق من الحساب
tuition-statement-empty = لا كشف حساب لك: لا رسوم ولا دفعات باسمك.
register-scope-daily = سجل يومي
check-in-explain = وجّه الكاميرا إلى رمز بطاقة الطالب.
check-in-when = يلزم اتصال بالإنترنت لمسح البطاقات. يمكنك تسجيل الحضور يدويًا أيضًا.
family-today-group = حصة { $group }

## 023 — Desktop installation
email-invitation-google-play = تطبيق منبتنا لهواتف أندرويد متاح على Google Play.
email-invitation-app-store = تطبيق منبتنا لآيفون متاح على App Store.
email-invitation-both-stores = تطبيق منبتنا للهواتف متاح على Google Play وApp Store.
school-native-title = تطبيق منبتنا لهاتفك
school-native-preview = سيتاح التطبيق قريبًا. يمكنك متابعة العمل في المتصفّح الآن.
school-native-android-soon = قريبًا على Google Play
school-native-iphone-soon = قريبًا على App Store
school-native-intro = بعد تثبيت التطبيق، سجّل الدخول بالبريد الإلكتروني نفسه للوصول إلى مدرستك.
school-native-android = تنزيل من Google Play
school-native-iphone = تنزيل من App Store

email-invitation-install = بعد تفعيل حسابك، يمكنك تثبيت تطبيق المدرسة على حاسوبك لفتحها من الأيقونة دون الحاجة إلى تذكّر عنوان الموقع.
school-install-title = افتح مدرستك بضغطة واحدة
school-install-intro = ثبّت مدرستك على هذا الحاسوب وافتحها بضغطة واحدة.
school-install-safari-hint = في سفاري: من قائمة «ملف» اختر «إضافة إلى Dock».
school-install-action = تثبيت التطبيق
school-install-later = لاحقًا
attendance-cards-print = طباعة بطاقات الطلاب
attendance-card-qr = رمز بطاقة الطالب
attendance-cards-unavailable = طباعة بطاقات الحضور غير متاحة حاليًا.
register-scanned-flag = سُجّل بالمسح

attendance-card-my = بطاقة حضوري
attendance-card-show-hint = اعرض هذا الرمز على معلّمك أو إدارة المدرسة.
attendance-card-not-available = بطاقة حضورك غير متاحة حاليًا.

groups-field-year = السنة الدراسية
groups-filter-all-years = كل السنوات الدراسية
groups-field-active-from = أول يوم لنشاط المجموعة (اختياري)
groups-field-active-until = أول يوم بعد انتهاء نشاط المجموعة (اختياري)
groups-error-activity-period = اختر فترة ضمن السنة الدراسية يكون تاريخ بدايتها قبل تاريخ انتهائها.
calendar-error-year-excludes-groups = ستقع بعض المجموعات خارج التواريخ الجديدة للسنة الدراسية.
profile-photo-optional = الصورة الشخصية (اختيارية)
profile-photo-change = تغيير الصورة
profile-photo-save = حفظ الصورة
profile-photo-remove = إزالة الصورة
profile-photo-invalid = تعذّر استخدام هذه الصورة. اختر صورة ثابتة أخرى.
profile-photo-unavailable = تعذّر حفظ الصورة أو عرضها الآن. حاول مرة أخرى.

attendance-card-label = بطاقة التلميذ
attendance-card-provider = منبتنا

# Office rail and return destinations (feature 027)
nav-section-office = المكتب
nav-section-daily = المتابعة اليومية
nav-section-planning = التخطيط
# 033: the School tab, its sections and its favourites row.
nav-school = المدرسة
nav-section-attendance = الحضور
nav-section-finance = المالية
school-search-services = ابحث في الخدمات
school-search-people = البحث عن شخص
school-search-people-detail = الطلاب والأسر والموظفون
school-search-none = لا توجد نتائج
school-favourites = المفضّلة
nav-section-comms = التواصل والإدارة
nav-sessions-search = البحث في الحصص
nav-sessions-short = الحصص
nav-late-short = المتأخرة
nav-group-week = جدول المجموعة
nav-group-week-short = جدول مجموعة
return-home = العودة إلى الرئيسية
return-late-registers = العودة إلى سجلات الحضور المتأخرة
return-today = العودة إلى حصص اليوم
return-sessions = العودة إلى اليوم
return-timetables = العودة إلى الجدول الأسبوعي
return-group-week = العودة إلى جدول المجموعة

# Group week picker (feature 027)
groups-pick-week = اختر مجموعة لعرض جدولها الأسبوعي.

# Office home (feature 027)
home-quick-title = مهام سريعة
home-quick-group = فتح مجموعة
home-quick-week = جدول الأسبوع

# Office session rows (feature 027)
office-register-upcoming = لم تبدأ بعد
office-open-session = فتح الحصة
office-col-register = السجل

# Office today (feature 027)
today-overdue = { $count } سجلات حضور متأخرة تحتاج إلى مراجعة.
today-overdue-none = لا توجد سجلات حضور متأخرة. أُرسلت كل السجلات المستحقة.
today-search-other-day = البحث في يوم آخر
today-summary = ملخص اليوم
today-recent-entrances = آخر عمليات الدخول
today-recent-entrances-empty = لم تُسجَّل أي عملية دخول بعد.

# Late registers (feature 027)
outstanding-range-label = الفترة
outstanding-range-today = اليوم
outstanding-range-week = آخر { $days } أيام
outstanding-range-custom = تحديد فترة
outstanding-range-day = الفترة: { $date }
outstanding-range = الفترة: من { $from } إلى { $to }
outstanding-range-invalid = الفترة غير صحيحة. اختر بداية قبل النهاية في مدة لا تتجاوز { $max } يومًا. عُرضت آخر { $days } أيام.
outstanding-total = سجلات متأخرة: { $count }
outstanding-reminded-total = تم تذكير المعلّمين: { $count }
outstanding-reminded = تم التذكير
outstanding-reminded-at = { $when }
outstanding-empty-period = لا توجد سجلات حضور متأخرة في هذه الفترة. كل السجلات المستحقة أُرسلت.
outstanding-col-progress = التقدّم
outstanding-review-title = مراجعة التذكير
outstanding-review-to = المعلّم الذي سيصله التذكير
outstanding-review-message = نص الرسالة
outstanding-review-note = التذكير لا يسجّل الحضور ولا يرسل السجل.
outstanding-review-send = إرسال التذكير

# Session search (feature 027)
sessions-search-label = المجموعة أو المعلّم
sessions-search-more = بحث حسب القاعة أو الحالة
sessions-reset = إعادة ضبط البحث
sessions-result-count = عدد الحصص: { $count }
sessions-no-results = لا توجد حصص تطابق هذا البحث.
sessions-no-results-detail = غيّر التاريخ أو الكلمة، أو أعد ضبط البحث لعرض حصص اليوم.

# office home as in the mockup (feature 027)
home-quick-enrol-hint = فتح ملف جديد
home-quick-group-hint = القائمة والجدول
home-quick-week-hint = مواعيد كل المجموعات
home-open-details = عرض التفاصيل
home-day-hint = اختر اسم المجموعة لفتح الحصة وسجل الحضور.
home-fees-clear = لا توجد رسوم متأخرة.

# office pages as in the mockup (feature 027)
outstanding-sub = تظهر هنا الحصص التي انتهت ولم يرسل المعلّم سجلّها.
outstanding-col-reminder = التذكير
outstanding-foot = يصل التذكير إلى المعلّم وحده. يبقى السجل هنا حتى يرسله.
today-hint = اختر «فتح الحصة» لعرض قائمة الطلاب وتسجيل الحضور.
sessions-sub = اختر الفترة أو اكتب اسم المجموعة أو المعلّم.

# today panel title (feature 027)
today-panel-title = حصص اليوم ({ $count })

# Office home fees panel (feature 027) (feature 027)
home-fees-title = الرسوم الدراسية
home-fees-collected-month = المحصَّل هذا الشهر
home-receipts-today = مقبوضات اليوم
home-receipts-none = لا توجد مقبوضات اليوم.

# 027: card scanners (entrance and class)
scan-entrance-title = مسح البطاقات عند المدخل
scan-entrance-auto = تحديد الحصة تلقائيًا
scan-class-title = مسح بطاقات مجموعة
scan-open-action = مسح بطاقات الطلاب
scan-start = بدء المسح
scan-stop = إيقاف المسح
scan-frame-hint = ضع البطاقة داخل الإطار
scan-camera-label = الكاميرا
scan-sound = الصوت
scan-online = متصل بالإنترنت
scan-offline = لا يوجد اتصال. لن يُسجَّل أي مسح حتى يعود الاتصال.
scan-pending = لم يتأكد التسجيل بعد. جارٍ التحقق دون تسجيل مرتين.
scan-denied = الكاميرا غير مسموح بها. فعّل إذن الكاميرا من إعدادات المتصفح ثم اضغط بدء المسح.
scan-unsupported = هذا الجهاز أو المتصفح لا يدعم المسح بالكاميرا. استخدم جهازًا آخر أو أكمل السجل يدويًا إن كان ذلك مسموحًا لك.
scan-busy = الكاميرا مستخدمة في تطبيق آخر أو غير متاحة.
scan-ready = الكاميرا جاهزة
scan-stopped = توقف المسح
scan-retry = إعادة المحاولة
scan-result-accepted = تم تسجيل حضور
scan-result-invalid = بطاقة غير معروفة
scan-result-not-on-roster = البطاقة خارج قائمة الحصة
scan-result-no-session = لا توجد حصة متاحة لهذه البطاقة
scan-result-closed = الحصة ملغاة أو سبق إرسال سجل الحضور
scan-result-recorded = سبق تسجيل البطاقة أو الحالة
scan-result-choose = أيّ حصة يحضرها الطالب؟
scan-result-stale = تغيّرت الحصص المتاحة. اختر من جديد.
scan-result-disabled = المسح بالبطاقات متوقف في هذه المدرسة
scan-result-not-authorised = لم يعد لديك إذن بمسح البطاقات
scan-choice-dismiss = إلغاء دون تسجيل
scan-class-closed = انتهى المسح عند { $time }. يمكنك إكمال السجل يدويًا.
scan-class-not-open = يبدأ المسح عند { $time }.
scan-class-cancelled = الحصة ملغاة. لا يمكن المسح.
scan-class-submitted = سبق إرسال سجل الحضور. لا يمكن المسح.
scan-manual-fallback = إكمال السجل يدويًا
scan-recent-title = آخر عمليات الدخول
scan-recent-count = عدد البطاقات: { $count }
scan-recent-empty = لا توجد عمليات مسح بعد
scan-recent-open = فتح الحصة

# Office session page and register (feature 027 view 10) (feature 027)
session-title = حصة { $group }
session-manage = إدارة الحصة
session-roster-title = قائمة الطلاب
session-upcoming-note = لم تبدأ الحصة بعد. القائمة للاطلاع، ويُفتح التسجيل عند موعد الحصة.
session-cancelled-title = الحصة ملغاة
session-cancelled-text = لا يُسجَّل حضور في هذه الحصة ولا يُنسب إليها غياب.
session-cancel-reason-office = أُلغيت من المكتب.
session-cancel-reason-teacher_absence = أُلغيت بسبب غياب المعلّم.
session-scan-opens = يفتح مسح البطاقات عند { $time }.
session-scan-closed = انتهى المسح عند { $time }. يمكنك إكمال السجل يدويًا.
register-review-open = مراجعة وإرسال
register-review-title = مراجعة السجل قبل الإرسال
register-review-exceptions = الاستثناءات
register-review-none = لا استثناءات: الجميع حاضرون.
register-review-unmarked = لم يُسجَّل بعد: { $count }. سجّلهم قبل الإرسال.
register-review-confirm = تأكيد الإرسال
register-review-back = العودة إلى التعديل
register-origin-entrance = بطاقة عند الدخول
register-origin-session = بطاقة في الحصة
register-origin-manual = يدوي
register-origin-title = كيف سُجّل

# Office register facts (feature 027) (feature 027)
records-scope = نوع السجل

# weekly overview (feature 027)
tt-overview-count =
    { $count ->
        [zero] لا حصص
        [one] حصة واحدة
        [two] حصتان
        [few] { $count } حصص
        [many] { $count } حصة
       *[other] { $count } حصة
    }
tt-overview-details = عرض الأسماء
tt-overview-hint = اختر أي موعد لرؤية الحصص المتزامنة.
tt-overview-hint-open = اختر حصة لفتحها.
tt-overview-hint-empty = لا توجد حصص هذا الأسبوع.
tt-overview-pick-title = حصص { $day }
tt-overview-cancelled = ملغاة
tt-overview-group-week = جدول المجموعة
tt-overview-groups = عرض جدول مجموعة
tt-overview-today = اليوم
tt-overview-title = { $count } في { $groups }
tt-overview-more = المسودات والجداول القادمة
tt-overview-past = الجداول السابقة وسجل النشر
scan-offline-state = دون اتصال
scan-sound-on = الصوت مفعّل
scan-sound-off = الصوت متوقف
scan-recent-title-class = آخر البطاقات الممسوحة
scan-class-progress = سُجّل الحضور لـ { $marked } من { $total }
scan-next-ready = جاهز للبطاقة التالية
scan-choose-body = لم يُسجّل الحضور بعد. اختر حصة واحدة.

# session dialog (feature 027)
session-stale = تغيّرت الحصة منذ فتح هذه الصفحة. راجع حالتها الحالية ثم أعد المحاولة.
session-apply-note = يُطبَّق التغيير على هذه الحصة وحدها ولا يمس الجدول المتكرر، ويبقى سجله مع السبب.
session-apply-confirm = تأكيد التغيير
session-changed-notice = تم تطبيق التغيير على الحصة.

# group week (feature 027)
subject-week-no-class-today = لا توجد حصة اليوم لهذه المجموعة. اختر حصة من الأسبوع لفتح تفاصيلها وسجل الحضور.

# session state (feature 027)
session-upcoming-title = الحصة لم تبدأ بعد
session-no-teacher = بلا معلّم
session-no-room = بلا قاعة

# school messages (US4) (feature 027)
inbox-empty-received = لا توجد رسائل واردة
inbox-empty-received-hint = ستظهر هنا الإعلانات الموجّهة إليك. للاطّلاع على ما أرسلته للأسر، افتح المرسل.
inbox-empty-sent = لم يُرسل أي إعلان بعد
inbox-empty-sent-hint = تظهر هنا الإعلانات التي أرسلتها مع حالة اطّلاع المستلمين. ابدأ بمسودة جديدة.
inbox-empty-archived = الأرشيف فارغ
inbox-empty-archived-hint = تنتقل الإعلانات التي أرشفتها إلى هنا وتبقى متاحة للقراءة.
inbox-empty-drafts-hint = تُحفظ هنا الإعلانات التي لم ترسلها بعد، فتعود إليها وتكمل كتابتها.
inbox-open-sent = فتح المرسل
inbox-open-received = فتح الوارد
inbox-open-drafts = فتح المسودات
inbox-settings-below = إعدادات الرسائل والتنبيهات
inbox-review-title = مراجعة قبل الإرسال
inbox-school = المدرسة
inbox-edit-notice = تعديل الإعلان

# group page (US4) (feature 027)
groups-info-title = معلومات المجموعة
groups-current-teacher = المعلّم المسؤول
groups-no-teacher = لا يوجد معلّم مكلّف حاليًا.
groups-manage = إدارة المجموعة
groups-manage-hint = تعديل الاسم والسعة وتكليف المعلّم وأرشفة المجموعة. يبقى عمل القائمة اليومي في الأعلى.
groups-choose-other = اختيار مجموعة أخرى
groups-days-none = لا حصص مجدولة قريبًا
groups-roster-search = البحث باسم الطالب

# calendar (US4) (feature 027)
calendar-year-edit = تعديل السنة
calendar-state-current = حالي
calendar-state-upcoming = قادم
calendar-state-past = منتهٍ

# group week (US4) (feature 027)
groups-back-to-group = العودة إلى المجموعة

# threads empty (US4) (feature 027)
inbox-empty-threads-hint = تظهر هنا المحادثات الخاصة مع الأسر والعاملين. تبدأ المحادثة من ملف الطالب أو من رد على إعلان.

# group week view 7 (feature 027)
schedule-week-prev-label = الأسبوع السابق
schedule-week-this-label = هذا الأسبوع
schedule-week-next-label = الأسبوع التالي

# membership review (US4) (feature 027)
groups-review-title = مراجعة قبل التأكيد
groups-review-pupil = الطالب
groups-review-group = المجموعة
groups-review-back = رجوع
groups-review-confirm-transfer = تأكيد النقل
groups-review-confirm-end = تأكيد إنهاء العضوية
groups-review-transfer-effect = تنتهي عضويته في { $from } وتبدأ في { $to } في التاريخ { $date }. تبقى بقية مجموعاته كما هي ويُحفظ السجل السابق.
groups-review-end-effect = تنتهي عضوية الطالب في { $group } في التاريخ { $date }. يبقى سجله السابق محفوظًا.

# compose title (US4) (feature 027)
item-title-label = العنوان (اختياري)
item-title-hint = يظهر العنوان على شاشة القفل وفي البريد. لا تكتبوا فيه معلومات خاصة.
inbox-title-hint = السطر الأول من النص هو عنوان الإعلان في المراجعة.

# Receipts (006, receipts milestone). Arabic is the source; the layout is the one approved on 2026-12-15.
receipt-number = رقم الوصل
receipt-pupil = اسم التلميذ ولقبه
receipt-group = المجموعة
receipt-received-from = استلمنا من
receipt-tuition-month = حقوق التمدرس لشهر { $month } { $year }
receipt-tuition-month-label = حقوق التمدرس لشهر
receipt-charge-label = البيان
receipt-amount-paid = المبلغ المدفوع
receipt-amount-words = المبلغ بالحروف
receipt-words-phrase = { $words }
receipt-payment-date = تاريخ الدفع
receipt-payment-method = طريقة الدفع
receipt-reference = المرجع
receipt-signature = الإمضاء والختم
receipt-copy-mark = نسخة
receipt-reversed-mark = ملغى
receipt-reversed-on = ملغى بتاريخ { $date }
receipt-replaced-by = حلّ محلّه الوصل رقم { $number }
receipt-credit = رصيد غير مخصّص
receipt-total-received = المبلغ المستلم
receipt-col-pupil = التلميذ
receipt-col-charge = البند
receipt-col-amount = المبلغ
receipt-caption = بنود الوصل
receipt-phone = الهاتف
receipt-email = البريد
receipt-title = وصل رقم { $number }
receipt-print = طباعة الوصل
receipt-view = عرض الوصل
receipt-endorsement = صدر عن منبتنا
receipt-continued = يتبع
receipt-print-original-hint = أول طباعة من المكتب هي الأصل، وكل طباعة بعدها نسخة.
tuition-receipt-number = رقم الوصل
tuition-receipt-none = بلا وصل
tuition-legal-identifiers = بيانات تظهر على الوصل
tuition-legal-label = العنوان
tuition-legal-value = القيمة
tuition-legal-hint = مثل الرقم الجبائي أو رقم السجل التجاري. خمسة بنود على الأكثر، وتظهر كما هي على كل وصل جديد.
tuition-legal-saved = حُفظت بيانات الوصل.
tuition-legal-error = أدخل العنوان والقيمة معًا، بخمسة بنود على الأكثر.

# Feature 029: student progress.
progress-open = متابعة الحفظ
progress-month = { $month } { $year }
progress-absence = الغياب
progress-open-report = فتح التقرير
progress-deducted = الخصم
progress-deducted-help = يُخصم عن أيام الغياب دون عذر فقط. الغياب بعذر لا يخصم أي نقاط، ولا يتأثر الحفظ أو التكرار.
progress-absent-days = أيام الغياب
progress-absence-value = { $unexcused } دون عذر · { $excused } بعذر
progress-memorization = الحفظ
progress-mark-value = { $mark } من { $max }
progress-no-mark = دون تقييم
progress-repetition = التكرار
progress-repeat-value = { $done } من { $target }
progress-unassigned = غير مكلّف
progress-lessons = سجلّ التسميع
progress-empty = لم يُسجَّل أي تسميع بعد.
progress-add = تسجيل التسميع
progress-save = حفظ
progress-date = التاريخ
progress-kind = النوع
progress-kind-new = الحفظ الجديد
progress-kind-recent = المراجعة القريبة
progress-kind-distant = المراجعة البعيدة
progress-passage = المقطع
progress-page = الصفحة
progress-page-help = صفحة من مصحف ورش، أو اختر السورة والآيات أسفله.
progress-surah = السورة
progress-surah-none = دون اختيار
progress-from = من الآية
progress-to = إلى الآية
progress-verse-one = { $surah } { $from }
progress-verse-range = { $surah } { $from } – { $to }
progress-verse-across = { $surah } { $from } – { $other } { $to }
progress-passage-page = صفحة { $page } · { $range }
progress-mark = علامة الحفظ من { $max }
progress-mark-short = العلامة
progress-mark-help = اتركها فارغة إذا لم تقيّم المقطع.
progress-slips = الأخطاء والتلقين
progress-slips-value = { $errors } أخطاء · { $prompts } تلقين
progress-errors = أخطاء
progress-prompts = مرّات التلقين
progress-target = التكرار المطلوب
progress-target-help = ضع صفرًا إذا لم تُكلّف التلميذ بالتكرار.
progress-count = عدد التكرارات
progress-count-help = للإنقاص اكتب عددًا سالبًا مع السبب.
progress-add-practice = تسجيل التكرار
progress-corrected = مصحّح
progress-correct = تصحيح التسميع
progress-reason = السبب
progress-void = إلغاء التسميع
progress-void-effect = لن يُحتسب في أي نتيجة، ويبقى في السجلّ.
progress-notice-recorded = سُجّل التسميع.
progress-term-of-year = { $label } · { $year }
progress-period-label = الفترة
progress-period-month = الشهر
progress-period-term = الفصل
progress-period-year = السنة
progress-period-earlier = الفترة السابقة
progress-period-later = الفترة التالية
progress-period-before = السابق: { $period }
progress-no-period = لا يوجد في المدرسة فصل أو سنة دراسية لهذا التاريخ.
progress-absence-deducted = { $days } · النقاط المخصومة: { $shown }
progress-note = ملاحظة المعلّم
progress-feedback = التقييم
progress-home-activity = نشاط مقترح في البيت
progress-note-empty = لا توجد ملاحظة لهذه الفترة.
progress-note-write = كتابة ملاحظة الفصل
progress-notice-noted = حُفظت الملاحظة.
progress-error-note-long = لا تتجاوز { $max } حرفًا.
progress-error-note-empty = اكتب تقييمًا أو نشاطًا.
progress-print-action = طباعة
progress-print = التقرير للطباعة
progress-print-more = و{ $shown } أخرى.
progress-result = النتيجة
progress-this-period = هذه الفترة
progress-pupil = التلميذ
progress-roster = متابعة المجموعة
progress-roster-empty = لا يوجد تلميذ مطابق.
progress-filter-label = عرض
progress-filter-all = كل التلاميذ
progress-filter-incomplete = تكرار ناقص
progress-filter-absent = غياب مرّتين فأكثر
progress-goals = الأهداف
progress-goals-empty = لا هدف لهذا النوع من الفترات.
progress-goals-set = تحديد الأهداف
progress-goal-new = مقاطع الحفظ الجديد
progress-goal-revision = مقاطع المراجعة
progress-goal-line = {$label}: {$done} من {$target}
progress-awards = التكريم
progress-awards-empty = لا تكريم في هذه الفترة بعد.
progress-award-attendance = نجم المواظبة
progress-award-juz = حافظ الجزء
progress-award-revision = بطل المراجعة
progress-award-flawless = إتقان بلا أخطاء
progress-award-progress = تقدّم ملحوظ
progress-certificate = شهادة تقدير
progress-certificate-to = تُمنح إلى
progress-notice-goals = تم حفظ الأهداف.
progress-filter-homework = تمارين غير مسلَّمة
progress-view-attention = يحتاج إلى متابعة
progress-view-repetition = تكرار ناقص
progress-homework = الواجبات المنزلية
progress-homework-empty = لا واجبات في هذه الفترة.
progress-outstanding = لم تُسلَّم
progress-subject-count = {$subject}: سُلِّم {$done} من {$all}
progress-exercises = التمارين
progress-exercises-empty = لا تمارين بعد.
progress-exercise = التمرين
progress-exercise-add = تمرين جديد
progress-subject = المادة
progress-due = موعد التسليم
progress-handed-in = سلَّموا
progress-not-handed-in = لم يسلِّموا
progress-all-handed-in = سلَّم الجميع.
progress-none-handed-in = لم يسلِّم أحد بعد.
progress-record-handins = تسجيل التسليم
progress-undo-handin = إلغاء التسليم
progress-withdraw = سحب التمرين
progress-withdraw-effect = يختفي من كل الحصائل، ويبقى سجلّه محفوظًا.
progress-notice-homework = تم الحفظ.
recitation-title = تسميع المجموعة
recitation-save = حفظ والتالي
recitation-recorded = سُجّل
recitation-errors = الأخطاء
recitation-prompts = التلقين
recitation-previous = المقطع السابق
recitation-next = المقطع التالي
recitation-no-passage = لم يُحدَّد المقطع
recitation-again = تسجيل مقطع آخر
recitation-show-date = عرض التاريخ
recitation-reused = سبق تسجيل هذا التسميع بقيم أخرى. راجع المسجَّل، ثم صحّحه من صفحة التلميذ.
# The apps, when a write did not reach the school (FR-036).
recitation-not-saved = لم يُحفظ. تحقّق من الاتصال ثم أعد الإرسال.
recitation-resend = إعادة الإرسال
progress-absence-days = { $count ->
    [zero] لا غياب
    [one] يوم واحد
    [two] يومان
    [few] { $shown } أيام
    [many] { $shown } يومًا
   *[other] { $shown } يوم
}
progress-absence-detail = الخصم: { $shown }
progress-goal-reached = { $label } · تحقّق الهدف
progress-error-exercise-title = أدخل عنوانًا لا يتجاوز ١٢٠ حرفًا.
progress-error-subject = أدخل مادة لا تتجاوز ٦٠ حرفًا.
progress-error-due = اختر موعد التسليم.
progress-settings = خصم الغياب
progress-deduction = النقاط عن كل يوم بلا عذر
progress-deduction-help = من 0 إلى { $max }. الأيام المبرّرة لا يُخصم منها شيء.
progress-error-deduction = أدخل عددًا صحيحًا من 0 إلى { $max }.
progress-notice-settings = حُفظ الخصم.
progress-notice-corrected = حُفظ التصحيح.
progress-notice-voided = أُلغي التسميع.
progress-notice-practised = سُجّل التكرار.
progress-error-passage = اختر صفحة صحيحة، أو سورة وآيات صحيحة، لا الاثنين.
progress-error-date = تاريخ غير صالح أو في المستقبل.
progress-error-absent = التلميذ مسجَّل غائبًا في هذا اليوم.
progress-error-kind = اختر النوع.
progress-error-mark = علامة من { $min } إلى { $max }.
progress-error-slips = عدد من { $min } إلى { $max }.
progress-error-target = عدد من { $min } إلى { $max }.
progress-error-count = لا يتجاوز المجموع التكرار المطلوب ولا يقلّ عن صفر.
progress-error-reason = اكتب سببًا من { $min } إلى { $max } حرف.
progress-destinations = المتابعة
progress-report = الحصيلة
progress-map-memorization = الحفظ
progress-map-repetition = التكرار
progress-unit = وحدة التعلّم
progress-units-small = السور والآيات والصفحات
progress-unit-scope = يسري الاختيار على الحفظ والتكرار لهذا التلميذ. تبقى التكليفات السابقة بحدودها الأصلية.
progress-unit-view-only = هذا التغيير للعرض فقط. يحدّد المعلّم أو الإدارة وحدة التعلّم.
progress-unit-example = مثال من الخريطة
progress-unit-jump = البدء من قصار السور · الحزب 60
progress-unit-current = وحدة التعلّم: { $unit }
progress-unit-change = تغيير وحدة التعلّم
progress-unit-size = عدد الآيات في المقطع
progress-unit-size-help = يُستعمل عند تقسيم السورة إلى مقاطع. ينتهي المقطع الأخير عند آخر السورة.
progress-unit-preview = عرض مثال
progress-unit-apply = اعتماد الوحدة لهذا التلميذ
progress-unit-missing = وحدة التعلّم غير محدّدة
progress-unit-missing-map = وحدة التعلّم غير محدّدة · الخريطة بالصفحات
progress-start = سورة البداية
progress-start-verse = آية البداية
progress-group-missing = تلاميذ بلا وحدة تعلّم: { $shown }
progress-group-apply = اعتماد الوحدة لمن لا وحدة له
progress-notice-group-unit = اعتُمدت الوحدة للتلاميذ الذين لم تكن لهم وحدة.
progress-unit-surah = سورة كاملة
progress-unit-verses = مقطع من سورة · عدد الآيات { $shown }
progress-unit-page = صفحة
progress-unit-eighth = ثُمن حزب
progress-unit-quarter = رُبع حزب
progress-unit-half = نصف حزب
progress-unit-hizb = حزب كامل
progress-unit-choice-surah = سورة كاملة
progress-unit-choice-verses = مقطع من سورة
progress-unit-choice-page = صفحة
progress-unit-choice-eighth = ثُمن حزب
progress-unit-choice-quarter = رُبع حزب
progress-unit-choice-half = نصف حزب
progress-unit-choice-hizb = حزب كامل
progress-short-surahs = قصار سور الحزب { $hizb }
progress-view-change = تغيير وحدة العرض
progress-preview = معاينة
progress-example = مثال
progress-preview-only = هذه المعاينة لا تغيّر شيئًا لدى غيرك.
progress-preview-back = العودة إلى اختيار المعلّم
progress-juz-label = الأجزاء الثلاثون
progress-division = تقسيم الحزب
progress-division-help = كلّ خانة تمثّل ثُمنًا. اختر مجموعة لعرض حدود المقطع.
progress-log-mark = الحفظ { $mark } من { $max }
progress-log-repeat = التكرار { $done } من { $target }
progress-log = سجلّ التسميع
progress-log-all = جميع المقاطع ({ $count })
progress-done-actual = المنجز الفعلي
progress-done-counted = التكرار المحتسب
progress-counting-rule = يُحتسب التكرار حتى هدف كل مقطع. لا يعوّض تكرار مقطع عن آخر.
progress-map-help = اختر رقم الجزء لاستعراض المقاطع · رواية ورش
progress-juz-previous = الجزء السابق
progress-juz-next = الجزء التالي
progress-juz-choose = اختر الجزء
progress-title-juz = الجزء { $number }
progress-juz-name = الجزء { $number }: { $state }
progress-hizb-label = حزبا الجزء
progress-title-surah = سورة { $surah }
progress-title-page = صفحة { $page }
progress-title-eighth = الثُّمن { $number } · الحزب { $hizb }
progress-title-quarter = الرُّبع { $number } · الحزب { $hizb }
progress-title-half = النصف { $number } · الحزب { $hizb }
progress-title-hizb = الحزب { $hizb }
progress-state-untouched = لم يبدأ
progress-state-learning = قيد الحفظ
progress-state-revision = يحتاج مراجعة
progress-state-memorized = محفوظ
progress-state-mastered = متقن
progress-repeats-unassigned = غير مكلّف
progress-repeats-pending = لم يبدأ التكرار
progress-repeats-partial = جزئي
progress-repeats-complete = مكتمل
progress-memorized-total = المحفوظ
progress-period-total = حصيلة الفترة
progress-total-line = حصيلة الفترة: { $value }
progress-hizb-memorized = هذا الحزب: المحفوظ { $done } من { $total }
progress-hizb-repeated = هذا الحزب: { $value }
progress-next = المقطع التالي غير المكتمل
progress-plan = خطة التسميع
progress-revise = مراجعة مقترحة
progress-days-since = { $count ->
    [zero] سُمّع اليوم
    [one] يوم واحد منذ آخر تسميع
    [two] يومان منذ آخر تسميع
    [few] { $shown } أيام منذ آخر تسميع
    [many] { $shown } يومًا منذ آخر تسميع
   *[other] { $shown } يوم منذ آخر تسميع
}
progress-verse-rest = بقية { $verse }
progress-verse-start = أول { $verse }
progress-passage-other = اختيار مقطع آخر
progress-notice-unit = غُيّرت وحدة التعلّم.
progress-no-absence = لا غياب هذا الشهر.
progress-excused = غياب بعذر
progress-unexcused = غياب بدون عذر
progress-sources = التقسيم والرخص
progress-scheme = أثمان تبدأ داخل آية
progress-scheme-help = التقسيم على رواية ورش. تشترك هذه الأثمان في آية مع الثمن السابق، ويبدأ كل منها ببقيتها.
progress-starts-inside = { $surah }، داخل الآية { $verse }
progress-licences = الرخص
progress-credit-eighths = حدود الأثمان: نور الدين الأحمدي، ma-mushaf-muhammadi-data الإصدار 1.0.0 (2026)، برخصة CC BY 4.0، وحُوّلت هنا إلى أرقام آيات ومواضع.
progress-credit-pages = الصفحات والأحزاب والسور: quran-meta الإصدار 7.1.0 من Quran-Center، برخصة MIT.
audit-action-progress-lesson-corrected = تصحيح تسميع
audit-action-progress-lesson-voided = إلغاء تسميع
audit-action-progress-practice-reversed = إنقاص تكرار مسجَّل
audit-action-progress-unit-changed = تغيير وحدة التعلّم
audit-action-progress-settings-changed = تغيير خصم الغياب
audit-action-progress-exercise-withdrawn = سحب تمرين
audit-action-progress-handin-reversed = إلغاء تسليم
audit-action-progress-goals-changed = تغيير الأهداف
audit-field-learning-unit = وحدة التعلّم
audit-field-verse-group-size = عدد الآيات في المقطع
audit-field-absence-deduction = النقاط عن كل يوم بلا عذر
audit-field-lesson-passage = المقطع
audit-field-lesson-date = التاريخ
audit-field-lesson-kind = النوع
audit-field-memorization-mark = العلامة
audit-field-lesson-errors = الأخطاء
audit-field-lesson-prompts = التلقين
audit-field-repetitions = التكرار

# Suggestion box (030). Arabic is the source.
suggestions-title = صندوق الاقتراحات
suggestions-col-sender = المرسِل
suggestions-one = اقتراح
suggestions-prompt = { $gender ->
    [female] ما الذي تقترحين تحسينه؟
   *[male] ما الذي تقترح تحسينه؟
}
suggestions-field = اقتراحك
suggestions-privacy = يرى مديرو المدرسة اسمك واقتراحك، ويمكن لدعم منبتنا رؤيتهما عند مساعدة المدرسة.
suggestions-warning = تجنّب ذكر أسماء التلاميذ أو أي معلومات شخصية. للأمور العاجلة، تواصل مع الإدارة مباشرة.
suggestions-send = إرسال الاقتراح
suggestions-sent = وصل اقتراحك إلى الإدارة
suggestions-mine = اقتراحاتي
suggestions-empty = لا توجد اقتراحات هنا
suggestions-more = المزيد
suggestions-unseen = ردّ جديد
suggestions-state-received = تم الاستلام
suggestions-state-review = قيد الدراسة
suggestions-state-adopted = تم الاعتماد
suggestions-state-deferred = مؤجّل
suggestions-open = بانتظار القرار
suggestions-answered = تم الرد
suggestions-reply = ردّ الإدارة
suggestions-start-review = بدء الدراسة
suggestions-decide = القرار
suggestions-correct = تصحيح القرار
suggestions-decision = القرار
suggestions-explanation = ما الذي سيتغيّر؟ أو ما سبب التأجيل؟
suggestions-correction-reason = سبب التصحيح
suggestions-save = إرسال القرار
suggestions-decision-saved = أُرسل القرار إلى صاحب الاقتراح
suggestions-stale = تغيّر هذا الاقتراح منذ فتحته. راجع حالته الحالية ثم أعد المحاولة.
suggestions-who = من يمكنه إرسال اقتراح
suggestions-who-teachers = المعلّمون المكلّفون بالتدريس أو بالتعويض يمكنهم دائمًا.
suggestions-who-staff = موظفو الإدارة
suggestions-who-guardians = أولياء الأمور
suggestions-who-save = حفظ
suggestions-who-saved = حُفظ الاختيار
suggestions-reason = سبب التغيير
suggestions-error-text = اكتب نصًا من 1 إلى 1000 حرف.
suggestions-error-explanation = اكتب توضيحًا من 1 إلى 1000 حرف.
suggestions-error-reason = اكتب السبب.
audit-action-suggestion-participation-changed = تغيير من يمكنه إرسال اقتراح

## 028 mobile redesign
nav-timetable = الجدول
more-search-hint = ابحث في الخدمات
more-no-results = لا توجد نتائج
more-clear-search = مسح البحث
today-sessions-title = حصص اليوم
fees-follow-up-title = متابعة الرسوم
week-schedule-title = الجدول الأسبوعي
school-messages-title = رسائل المدرسة
absent-today-title = الغائبون اليوم
home-running-title = تجري الآن
home-running-tag = الآن
home-running-until = حتى { $time }
home-registers-done = سجلات مكتملة
home-registers-done-count = { $done } من { $expected }
home-running-count =
    { $count ->
        [zero] لا حصص الآن
        [one] حصة واحدة الآن
        [two] حصتان الآن
        [few] { $count } حصص الآن
        [many] { $count } حصة الآن
       *[other] { $count } حصة الآن
    }

# 028: office attendance screens on the phones.
home-overdue-ended = انتهت الحصص عند { $time }
home-review = مراجعة
today-all-covered = لكل حصة معلّم
today-earlier = حصص سابقة
session-upcoming = قادمة
outstanding-open = فتح السجل
outstanding-late-count = متأخرة: { $number }
outstanding-remind-send = إرسال التذكير
week-today = اليوم
week-published = منشور
week-no-sessions = لا حصص في هذا اليوم
week-back-to-today = العودة إلى اليوم
week-warnings = تنبيهات التخطيط
week-warnings-count = عدد التنبيهات: { $number }
week-warnings-note = يمكن حفظ الجدول ونشره مع هذه التنبيهات.
week-year-published = العام الدراسي { $year } · منشور منذ { $date }
more-people-search = البحث عن شخص
more-people-search-detail = الطلاب والأسر والموظفون
register-not-open-yet = لم يبدأ وقت تسجيل الحضور بعد.
register-roster-title = قائمة الطلاب
home-overdue-count =
    { $count ->
        [zero] لا سجلات تحتاج إلى إكمال
        [one] سجل واحد يحتاج إلى إكمال
        [two] سجلان يحتاجان إلى إكمال
        [few] { $count } سجلات تحتاج إلى إكمال
        [many] { $count } سجلًا يحتاج إلى إكمال
        *[other] { $count } سجل يحتاج إلى إكمال
    }
sessions-count =
    { $count ->
        [zero] لا حصص
        [one] حصة واحدة
        [two] حصّتان
        [few] { $count } حصص
        [many] { $count } حصة
        *[other] { $count } حصة
    }
register-pupils-count =
    { $count ->
        [zero] لا طلاب
        [one] طالب واحد
        [two] طالبان
        [few] { $count } طلاب
        [many] { $count } طالبًا
        *[other] { $count } طالب
    }
register-title = تسجيل الحضور

# 028: messages, composer and recipient picker.
inbox-options = خيارات
inbox-announcements = الإعلانات
inbox-choose-recipients = اختر المستلمين
inbox-change-recipients = تغيير المستلمين
inbox-confirm-selection = تأكيد الاختيار
inbox-search-recipients = ابحث بالاسم
inbox-back-to-received = العودة إلى الوارد

# 028: messages review action.
inbox-review-action = مراجعة

# 028 (iPhone): composer review, fee statement and groups.
inbox-review-notice-title = مراجعة الإعلان

# 028: fee follow-up.
tuition-no-match = لا توجد رسوم تطابق هذا البحث

# 028: late scan context (FR-027).
scan-late = انتهت الحصة عند { $time }. المسح ما زال يسجّل الحضور في هذا السجل.
scan-late-no-alert = انتهت الحصة عند { $time }. المسح ما زال يسجّل الحضور، لكن لن يُرسل تنبيه الوصول.

# 028: groups list.
groups-totals = عدد المجموعات: { $groups } · المقاعد المشغولة: { $seats }
groups-search-or-teacher = ابحث باسم المجموعة أو المعلّم
suggestions-board-title = اقتراحات المدرسة
suggestions-directors-only = للمديرين فقط
suggestions-oldest-first = الأقدم أولًا
suggestions-newest-first = الأحدث قرارًا أولًا
suggestions-follow-up = متابعة الاقتراح
suggestions-private-reply = يصل الرد إلى صاحب الاقتراح ومديري المدرسة، ويمكن لدعم منبتنا قراءته عند مساعدة المدرسة.
suggestions-action-adopt = اعتماد الاقتراح
suggestions-action-defer = تأجيل
suggestions-adopt-note = الاعتماد التزام بتنفيذ الفكرة. وضّح الخطوة المقبلة.
suggestions-defer-note = وضّح سبب التأجيل لصاحب الاقتراح.

# 028: pupil profile.
students-tab-manage = إدارة
group-next-lessons = الحصص القادمة
students-photo-action = تغيير الصورة
students-attendance-register = سجل الحضور
subject-timetable-action-pupil = جدول الطالب
students-tab-brief = نبذة
students-tab-family = الأسرة
calendar-programmes-title = البرامج الدراسية
calendar-programme-different-days = تحديد أيام مختلفة
calendar-programme-days-required = اختر يومًا واحدًا على الأقل.
calendar-programme-save = حفظ البرنامج
tuition-school-total = إجمالي المتبقي للمدرسة
tuition-summary-overdue-part = منه متأخر
tuition-student-file = ملف الطالب
groups-no-match = لا توجد مجموعة تطابق هذا البحث

inbox-new-announcement = إعلان جديد

# 028: scanner on the phone.
nav-scan = المسح
scan-camera-denied = لا يمكن تشغيل الكاميرا دون إذن. اسمح بها من إعدادات الهاتف، أو أكمل السجل يدويًا.
scan-camera-denied-entrance = لا يمكن تشغيل الكاميرا دون إذن. اسمح بها من إعدادات الهاتف.
scan-open-settings = فتح الإعدادات
scan-open-registers = فتح سجلات اليوم
scan-camera-missing = لا توجد كاميرا في هذا الهاتف. أكمل السجل يدويًا.
scan-camera-failed = تعذّر تشغيل الكاميرا.
scan-camera-switch = تبديل الكاميرا
scan-reconcile = تحقق من النتيجة

## 028 iPhone scanner (wave B)
scan-attendance = مسح الحضور
scan-this-class = مسح بطاقات هذه الحصة
home-start-attendance = بدء الحضور
register-remaining-of = بقي { $remaining } من { $total }

## 028 iPhone wave C
register-mark-rest = تسجيل الباقين حاضرين
scan-late-no-alert-manual = انتهت الحصة. يمكنك المسح دون إرسال إشعار وصول، أو إكمال السجل يدويًا.

# 028: group page.
groups-lessons-title = الحصص القادمة
groups-lessons-empty = لا حصص مجدولة في الأسبوعين القادمين
# Feature 031: school conversations
conversations-title = المحادثات
conversations-nav = المحادثات
conversations-create = إنشاء
conversations-new-group = مجموعة جديدة
conversations-new-notice = إعلان جديد
conversations-filter-private = الخاصة
conversations-filter-button = تصفية
conversations-filter-unread-only = غير المقروءة
conversations-filter-enquiries = استفسارات للإدارة
conversations-filter-handover = تنتظر من يتولّاها
conversations-search-conversations = المحادثات
conversations-search-people = أشخاص يمكنك مراسلتهم
conversations-search-messages = رسائل
conversations-older = عرض الأقدم
conversations-kind-room = مجموعة
conversations-kind-discussion = نقاش رسمي
conversations-kind-thread = محادثة سابقة
conversations-search-placeholder = بحث في المحادثات
conversations-search-empty = لا توجد نتائج
conversations-filter-all = الكل
conversations-filter-notices = النقاشات الرسمية
messages-announcements = الإعلانات
conversations-filter-groups = المجموعات
conversations-empty = لا توجد محادثات هنا بعد
conversations-empty-chat = ابدأ المحادثة
conversations-empty-discussion = كن أوّل من يطرح سؤالًا في النقاش
conversations-tab-discussion = النقاش
conversations-tab-private = ردّ خاص
conversations-private-only = يسمح هذا الإعلان بالردود الخاصة فقط.
conversations-private-to = محادثة خاصة مع
conversations-private-warning = لا يظهر ردّك لباقي المستلمين. يمكن للإدارة مراجعة المحادثة لسبب مسجّل يظهر لك.
conversations-public-warning = يرى ردّك جميع مستلمي الإعلان المؤهّلين. تجنّب ذكر أيّ معلومات شخصية.
conversations-guardian-warning = استخدم الردود العامة للمعلومات المشتركة فقط وتجنّب مشاركة البيانات الشخصية.
conversations-guardian-label = وليّ أمر
conversations-direct-new = رسالة جديدة
conversations-direct-private = محادثة خاصة بينكما. لا تفتحها الإدارة إلا بسبب مسجّل يظهر لكما.
conversations-direct-readonly = لم يعد بالإمكان الإرسال في هذه المحادثة. تبقى الرسائل السابقة ظاهرة.
conversations-direct-not-joined = لم ينضم بعد
conversations-direct-call = اتصال
conversations-write = مراسلة
conversations-write-guardian = مراسلة الوليّ
conversations-profile = الملف
conversations-direct-search = ابحث بالاسم
conversations-direct-staff = طاقم المدرسة
conversations-direct-guardians = أولياء الأمور
conversations-direct-none = لا يوجد من يمكنك مراسلته بهذا الاسم
conversations-direct-more = القائمة أطول. اكتب الاسم للبحث.
conversations-direct-not-joined-error = لم ينضم هذا الشخص بعد، فلا يمكن مراسلته.
conversations-review-notice = اطّلعت الإدارة على هذه المحادثة: { $actor } · { $when } · السبب: { $reason }
conversations-direct-reports = البلاغات على المحادثات الخاصة
conversations-direct-review = الاطلاع على المحادثة
conversations-direct-review-reason = سبب الاطلاع
conversations-direct-review-warning = سيُسجَّل سبب اطّلاعك ويظهر للطرفين.
conversations-direct-report-reviewed = تمت المعالجة
conversations-direct-report-dismissed = رفض البلاغ
conversations-direct-reports-empty = لا توجد بلاغات مفتوحة
conversations-direct-report-closed = أُغلق البلاغ
conversations-direct-review-upto = الرسائل حتى وقت الاطلاع
conversations-official-answer = إجابة رسمية
conversations-useful = مفيد
conversations-like = أعجبني
conversations-reply = ردّ
conversations-quote = اقتباس
conversations-replying-to = ردّ على
conversations-cancel = إلغاء
conversations-send-chat = إرسال
conversations-send-public = نشر في النقاش
conversations-send-private = إرسال خاص
conversations-placeholder-chat = اكتب رسالة للمجموعة…
conversations-placeholder-question = اطرح سؤالًا أو شارك في النقاش…
conversations-placeholder-answer = اكتب ردّك…
conversations-placeholder-private = اكتب رسالة خاصة…
conversations-mute = كتم التنبيهات
conversations-unmute = تشغيل التنبيهات
conversations-muted = مكتومة
conversations-pinned = مثبّت
conversations-pin = تثبيت
conversations-unpin = إلغاء التثبيت
conversations-close = إغلاق النقاش
conversations-reopen = إعادة فتح النقاش
conversations-archive = أرشفة
conversations-closed-banner = أُغلق النقاش. يمكنك الردّ على الخاص.
conversations-paused-banner = توقّفت المشاركات مؤقتًا إلى حين تعيين مشرف نشط من الطاقم.
conversations-archived-banner = هذه المحادثة مؤرشفة للقراءة فقط.
conversations-disabled-banner = أوقفت إدارة المدرسة المشاركات الجديدة هنا مع الاحتفاظ بالسجل المصرّح به.
conversations-report = إبلاغ
conversations-report-reason = سبب الإبلاغ
conversations-report-sent = أُرسل البلاغ إلى المشرفين
conversations-reports-title = البلاغات المفتوحة
conversations-hide = إخفاء المشاركة
conversations-hide-reason = سبب الإخفاء
conversations-hidden-placeholder = أُخفيت هذه المشاركة بواسطة المشرف.
conversations-correct = تصحيح
conversations-correction-label = تصحيح لمشاركة سابقة
conversations-correction-reason = سبب التصحيح
conversations-moderator = المشرف
conversations-assign-moderator = تغيير المشرف
conversations-members-count = مشاركًا
conversations-unread = غير مقروء
conversations-poll-create = إنشاء استطلاع
conversations-poll-question = سؤال الاستطلاع
conversations-poll-option = خيار
conversations-poll-votes = الأصوات
conversations-poll-vote-hint = اختر إجابة واحدة (يمكنك تغيير صوتك ما دامت المحادثة مفتوحة)
conversations-room-name = اسم المجموعة
conversations-room-purpose = الغرض من المجموعة
conversations-room-segments = اختر فئة واحدة أو أكثر
conversations-seg-all-staff = جميع موظفي المدرسة
conversations-seg-teachers-only = معلّمو المدرسة
conversations-seg-group-teachers = معلّمو المجموعة
conversations-seg-group-guardians = أولياء المجموعة
conversations-seg-committee = أعضاء لجنة محدّدون
conversations-preview-reach = عدد المستلمين دون تكرار
conversations-preview-btn = معاينة المستلمين
conversations-create-btn = إنشاء المجموعة
conversations-new-title = رسالة جديدة
conversations-new-notice-hint = رسالة رسمية من المدرسة إلى من تختارهم، يردّون عليها بخصوصية
conversations-new-discussion-hint = إعلان يناقشه من يصله
conversations-new-discussion-off = النقاشات موقوفة في المدرسة.
conversations-new-group-hint = محادثة جماعية للتنسيق بين أعضائها
conversations-audience-search = ابحث عن مجموعة أو موظف
conversations-audience-school = المدرسة كاملة
conversations-audience-guardians = أولياء أمور المجموعات
conversations-audience-teachers = معلّمو المجموعات
conversations-audience-chosen = المحدّد: { $n }
conversations-audience-of = { $done } من { $total }
conversations-audience-select-all = تحديد الكل
conversations-audience-clear-all = إلغاء الكل
conversations-audience-all-classes = كل المجموعات
conversations-audience-remove = إزالة { $label }
conversations-audience-none = لم تختر أي فئة بعد
conversations-policy-label = سياسة الردود على الإعلان
conversations-policy-private-only = ردود خاصة فقط (الافتراضي)
conversations-policy-discussion = نقاش للمستلمين مع إمكانية الردّ الخاص
conversations-settings-title = إعدادات التواصل
conversations-settings-group-chat = تفعيل محادثات المجموعات
conversations-settings-discussions = تفعيل النقاش على الإعلانات العامة
conversations-settings-reason = سبب التغيير
conversations-settings-saved = حُفظت إعدادات التواصل
conversations-pending = جارٍ الإرسال…
conversations-failed = تعذّر الإرسال
conversations-retry = إعادة المحاولة
conversations-refresh = تحديث
conversations-live-connected = تحديث مباشر
conversations-live-offline = تحديث يدوي
conversations-error-invalid = تحقّق من الحقول المطلوبة وأعد المحاولة.
conversations-error-closed = هذه المحادثة مغلقة أو متوقّفة حاليًا.
conversations-error-conflict = تغيّرت المعاينة أو تعارضت العملية. أعد المحاولة.
conversations-error-denied = لم تعد تملك صلاحية الوصول إلى هذه المحادثة.
conversations-alert-title = نشاط جديد في التواصل
conversations-alert-body = توجد مشاركة جديدة في محادثة مدرسة مصرح لك بها.
conversations-time-now = الآن
conversations-time-secs = منذ { $n } ث
conversations-time-mins = منذ { $n } د
conversations-time-hours = منذ { $n } س
conversations-time-days = منذ { $n } ي
audit-action-conversation-settings-updated = تحديث إعدادات التواصل
audit-action-conversation-room-created = إنشاء مجموعة تواصل
audit-action-conversation-moderated = إجراء إشراف في التواصل
audit-action-conversation-corrected = تصحيح مشاركة في التواصل


## 034 Google Play store screenshots (captions above each screen)

store-shot-guardian-home = تابعوا حضور أبنائكم وأخبار المدرسة يومًا بيوم
store-shot-register = سجّلوا الحضور بلمسة واحدة لكل طالب
store-shot-scan = امسحوا بطاقة الطالب فيُسجَّل حضوره فورًا
store-shot-school = كل خدمات المدرسة في متناول يدكم
store-shot-office-home = كل ما يحتاج متابعتكم اليوم في صفحة واحدة
store-shot-tuition = حساب رسوم واضح لكل عائلة

## 035 Privacy policy page (/privacy)

privacy-title = سياسة الخصوصية
privacy-version = الإصدار 1، نافذ منذ 19 ديسمبر 2026
privacy-intro = توضح هذه السياسة ما يجمعه منبتنا عندما تستعمله مدرسة، ولماذا، ومن يمكنه الاطلاع عليه. يدير منبتنا مؤسسُه. لأي سؤال، راسلونا على privacy@manbitna.com.
privacy-language = اللغة
privacy-s1-title = من المسؤول
privacy-s1-p1 = يقدّم منبتنا خدمة لإدارة المدارس. كل مدرسة مسؤولة عن بيانات طلابها وأسرهم وموظفيها، وهي التي تقرّر ما يُدخَل. يعالج منبتنا هذه البيانات نيابةً عن المدرسة ولا لغرض آخر.
privacy-s2-title = ما نجمعه
privacy-s2-p1 = بحسب دوركم في المدرسة، يحفظ منبتنا:
privacy-s2-li1 = الهوية وبيانات الاتصال: الأسماء وعناوين البريد الإلكتروني وأرقام الهاتف ودوركم في المدرسة.
privacy-s2-li2 = ملفات الطلاب: التسجيل والمجموعات وأولياء الأمور وصلتهم بالطالب، وصورة شخصية إذا أضافتها المدرسة.
privacy-s2-li3 = الحياة المدرسية: الجداول وتسجيلات الحضور وتصحيحاتها ومسح بطاقات الطلاب والغيابات والتعويض وسجلات متابعة التعلّم.
privacy-s2-li4 = التواصل: الإعلانات ومن اطّلع عليها، والمحادثات والاقتراحات.
privacy-s2-li5 = المال: رسوم الدراسة والدفعات وإلغاؤها، وأجور المعلّمين.
privacy-s2-li6 = سجلات معدّات المدرسة.
privacy-s2-li7 = بيانات الدخول والجهاز: رموز دخول تُستعمل مرة واحدة تُرسَل بالبريد الإلكتروني، وملف تعريف ارتباط يُبقيكم متصلين، واسم الجهاز الذي دخلتم منه، ورمز لإرسال الإشعارات إليكم.
privacy-s2-li8 = تقارير الأعطال والأخطاء في التطبيقات، ولا تتضمن أي بيانات شخصية.
privacy-s2-li9 = الرسائل التي نرسلها إليكم بالبريد الإلكتروني: رموز الدخول والدعوات، والإعلانات إذا اخترتم ذلك.
privacy-s3-title = لماذا نستعملها
privacy-s3-p1 = فقط لتشغيل خدمة المدرسة (الحضور والإعلانات والرسوم والجداول)، ولإدخالكم بأمان، ولإرسال الرسائل التي تطلبونها أنتم أو مدرستكم، وللحفاظ على عمل الخدمة وإصلاح الأعطال.
privacy-s4-title = من يمكنه الاطلاع عليها
privacy-s4-p1 = ما يراه كل شخص يتبع دوره وصلاحياته في مدرسته. لا ترى مدرسة بيانات مدرسة أخرى أبدًا. ولا ترى الأسر بيانات اتصال الأسر الأخرى. ولا يطّلع فريق منبتنا على بيانات مدرسة إلا لتقديم دعم طلبته المدرسة، ويُسجَّل هذا الاطلاع.
privacy-s5-title = ما لا نفعله أبدًا
privacy-s5-p1 = لا نبيع البيانات، ولا نعرض إعلانات تجارية، ولا نستعمل أدوات تتبّع إعلانية أو لقياس الاستعمال، ولا نستعمل البيانات لتصنيف أي شخص.
privacy-s6-title = مزوّدو الخدمات
privacy-s6-p1 = لتشغيل الخدمة نستعين بمزوّدين للاستضافة وقاعدة البيانات، ولإرسال البريد الإلكتروني، وللإشعارات، ولتقارير الأعطال. يعملون فقط لتقديم الخدمة، وبعضهم يعمل خارج بلدكم.
privacy-s7-title = مدة الحفظ
privacy-s7-p1 = تُحفظ البيانات ما دامت المدرسة تستعمل منبتنا ووفق ما يُتّفق عليه معها. لا تمحو التصحيحات التاريخ أبدًا، بل تُضاف سجلات جديدة. وعندما تغادر مدرسة، تُمنح 90 يومًا لتصدير بياناتها، ثم تُحذف.
privacy-s8-title = حقوقكم
privacy-s8-p1 = يمكنكم طلب الاطلاع على البيانات المتعلقة بكم أو بأبنائكم أو تصحيحها أو حذفها. توجّهوا أولًا إلى مدرستكم، أو راسلونا على privacy@manbitna.com: نجيبكم أو ننقل طلبكم إلى المدرسة. ولحذف حسابكم، راسلونا على العنوان نفسه.
privacy-s9-title = الأطفال
privacy-s9-p1 = بيانات الطلاب، وكثير منهم أطفال، تُدخلها مدرستهم. لا ينشئ الأطفال حسابات بأنفسهم. ولا يرى أولياء الأمور إلا أبناءهم.
privacy-s10-title = الأمان
privacy-s10-p1 = البيانات مشفّرة أثناء نقلها. يتم الدخول برموز تُستعمل مرة واحدة تُرسَل بالبريد الإلكتروني، دون كلمات مرور. بيانات كل مدرسة منفصلة، ويُتحقَّق من الصلاحية عند كل طلب. وتُسجَّل العمليات الحساسة.
privacy-s11-title = ملفات تعريف الارتباط
privacy-s11-p1 = نستعمل ملف تعريف ارتباط واحدًا فقط، لإبقائكم متصلين. ولا نستعمل غيره.
privacy-s12-title = التعديلات
privacy-s12-p1 = عند تعديل هذه السياسة، يُنشر الإصدار الجديد هنا مع تاريخه. وتُبلَّغ المدارس بالتعديلات المهمة قبل سريانها.
privacy-s13-title = التواصل
privacy-s13-p1 = لأي سؤال عن بياناتكم، راسلونا على privacy@manbitna.com.
privacy-link = سياسة الخصوصية
privacy-v2-version = الإصدار 2، نافذ منذ 24 ديسمبر 2026
privacy-v2-changes = ما تغيّر في هذا الإصدار: يصف السجلات التقنية للخدمة، وما تحفظه عند رفض طلب، ومن يطّلع عليها، وأننا نستعين بمزوّد لمراقبة السجلات.
privacy-v2-s2-li10 = السجلات التقنية للطلبات الموجَّهة إلى الخدمة، وفيها العنوان المطلوب وعنوان IP والمتصفح أو التطبيق المستعمل. وعندما ترفض الخدمة نموذجًا أو طلبًا لعدم صحته، يحفظ السجل أيضًا ما أُرسل، بما فيه بيانات عن التلاميذ وأولياء أمورهم، والرسالة التي ظهرت ردًا عليه. ولا تُحفظ أبدًا رموز الدخول ولا ملفات تعريف ارتباط الجلسة.
privacy-v2-s4-p1 = ما يراه كل شخص يتبع دوره وصلاحياته في مدرسته. لا ترى مدرسة بيانات مدرسة أخرى أبدًا. ولا ترى الأسر بيانات اتصال الأسر الأخرى. ولا يطّلع فريق منبتنا على ملفات مدرسة إلا لتقديم دعم طلبته المدرسة، ويُسجَّل هذا الاطلاع. كما يطّلع مؤسس منبتنا على السجلات التقنية المذكورة أعلاه لاكتشاف الأعطال وإصلاحها، دون طلب من المدرسة.
privacy-v2-s6-p1 = لتشغيل الخدمة نستعين بمزوّدين للاستضافة وقاعدة البيانات، ولإرسال البريد الإلكتروني، وللإشعارات، ولتقارير الأعطال، ولمراقبة السجلات. يعملون فقط لتقديم الخدمة، وبعضهم يعمل خارج بلدكم.
privacy-v2-s7-p1 = تُحفظ البيانات ما دامت المدرسة تستعمل منبتنا ووفق ما يُتّفق عليه معها. لا تمحو التصحيحات التاريخ أبدًا، بل تُضاف سجلات جديدة. وعندما تغادر مدرسة، تُمنح 90 يومًا لتصدير بياناتها، ثم تُحذف. أما السجلات التقنية فتُحفظ مدة قصيرة ثم تُحذف تلقائيًا.
privacy-v1-link = الإصدار السابق: الإصدار 1
privacy-v1-ended = لم يعد هذا الإصدار نافذًا.
privacy-current-link = اقرأ السياسة الحالية
privacy-v3-version = الإصدار 3، ساري ابتداءً من 25 ديسمبر 2026
privacy-v3-changes = ما تغيّر في هذا الإصدار: أصبحت تقارير الأعطال والأخطاء تبيّن من تأثّر بها.
privacy-v3-s2-li8 = تقارير الأعطال والأخطاء من التطبيقين والموقع. عند تسجيل دخولك تحمل بريدك الإلكتروني ورقمي حسابك وعضويتك ومدرستك ودورك، لنعرف من تأثّر. وتذكر أيضًا آخر الشاشات والإجراءات، والجهاز أو المتصفح. ولا تحتوي أبدًا على ما كتبته ولا على الأسماء أو أرقام الهواتف.
privacy-v4-version = الإصدار 4، ساري ابتداءً من 26 ديسمبر 2026
privacy-v4-changes = ما تغيّر في هذا الإصدار: قد يرسل الخطأ في الموقع تسجيلًا محجوبًا للصفحة.
privacy-v4-s2-li8 = تقارير الأعطال والأخطاء من التطبيقين والموقع. عند تسجيل دخولك تحمل بريدك الإلكتروني ورقمي حسابك وعضويتك ومدرستك ودورك، لنعرف من تأثّر. وتذكر أيضًا آخر الشاشات والإجراءات، والجهاز أو المتصفح. ولا تحتوي أبدًا على ما كتبته ولا على الأسماء أو أرقام الهواتف. وفي الموقع، إذا كنت مسجّل الدخول وتعطّلت صفحة، يُرسَل أيضًا تسجيل لنحو آخر دقيقة منها. تُخفى النصوص وما كتبته والصور على جهازك قبل الإرسال.
privacy-v5-version = الإصدار 5، ساري المفعول ابتداءً من 27 ديسمبر 2026
privacy-v5-changes = ما تغيّر في هذا الإصدار: أصبح بإمكان دعم منبتنا فتح مدرسة دون أن تطلب المدرسة ذلك.
privacy-v5-s4-p1 = ما يراه كل شخص يتبع دوره وصلاحياته في مدرسته. لا ترى مدرسة بيانات مدرسة أخرى أبدًا. ولا ترى الأسر بيانات اتصال الأسر الأخرى. ويمكن لفريق منبتنا فتح مدرسة لتقديم الدعم وإصلاح الأعطال دون أن تطلب المدرسة ذلك. ويمكنه حينئذ رؤية وفعل كل ما يستطيعه أي عضو في المدرسة، بما في ذلك قراءة الرسائل الخاصة والرسوم والأجور وأرقام الهواتف. يُبلَّغ مدير المدرسة والمسؤولون عن إدارتها في كل مرة، ويرون كل وصول ويمكنهم إنهاؤه فورًا، وتُسجَّل كل صفحة تُفتح وكل إجراء يُنفَّذ. كما يطّلع مؤسس منبتنا على السجلات التقنية المذكورة أعلاه لاكتشاف الأعطال وإصلاحها، دون طلب من المدرسة.
privacy-v6-version = الإصدار 6، ساري المفعول من 29 ديسمبر 2026
privacy-v6-changes = ما الذي تغيّر في هذا الإصدار: يذكر ملفات الارتباط التي تحفظ اختيارات العرض على جهازك، والسبب الذي تختاره الأسرة حين تُبلغ عن غياب.
privacy-v6-s2-li3 = الحياة المدرسية: الجداول وتسجيلات الحضور وتصحيحاتها ومسح بطاقات الطلاب والغيابات والتعويض وسجلات متابعة التعلّم. وحين تُبلغ الأسرة عن غياب، نحفظ أيامه وسببًا واحدًا من قائمة قصيرة قد يكون المرض، دون أي تفصيل. لا يرى السبب إلا إدارة المدرسة وأولياء أمر التلميذ الموثّقون، ويُمحى بعد 90 يومًا من آخر يوم غياب.
privacy-v6-s11-p1 = نستخدم ملف ارتباط واحدًا لإبقائك مسجَّل الدخول، وملفات أخرى تحفظ على جهازك اختيارات العرض فقط، مثل أعمدة القائمة وآخر طفل فتحت صفحته. لا نستخدم ملفات ارتباط للتتبّع أو الإعلان.
privacy-v5-link = الإصدار السابق: الإصدار 5
privacy-v5-ended = لم يعد هذا الإصدار ساري المفعول.
privacy-v4-link = الإصدار السابق: الإصدار 4
privacy-v4-ended = لم يعد هذا الإصدار نافذًا.
privacy-v3-link = الإصدار السابق: الإصدار 3
privacy-v3-ended = لم يعد هذا الإصدار نافذًا.
privacy-v2-link = الإصدار السابق: الإصدار 2
privacy-v2-ended = لم يعد هذا الإصدار نافذًا.
privacy-unknown = هذا الإصدار من السياسة غير موجود.

# 037: mobile notification categories
notification-category-essential-notices = الإعلانات الضرورية
notification-category-cover-action = الغياب والتعويض
notification-category-school-notices = إعلانات المدرسة
notification-category-private-messages = الرسائل الخاصة
notification-category-register-reminders = تذكيرات سجل الحضور
notification-category-attendance = الحضور
notification-category-conversations = المحادثات
notification-category-suggestions = الاقتراحات
notification-category-student-progress = تقدم التلميذ
notification-category-required = ضروري

## Foundation 038–040 (2026-12-20)
## 037 FR-015 to FR-022: categories and push wording
notification-category-urgent-presence-requests = طلبات الحضور العاجلة
notification-category-teacher-notes = ملاحظات المعلّمين
notification-category-extra-sessions = الحصص الإضافية
push-urgent-request = طلب عاجل: نرجو حضوركم إلى { $school }
push-urgent-cancelled = أُلغي الطلب العاجل، لا حاجة للحضور.
push-urgent-escalation = طلب حضور عاجل يحتاج متابعتك.
push-neutral = لديك تنبيه جديد من { $school }.
## 037 T051: optional alerts switch
inbox-push-optional-off = إيقاف التنبيهات الاختيارية
inbox-push-optional-off-hint = تبقى التنبيهات الضرورية مفعّلة، ومنها طلبات الحضور العاجلة.
inbox-push-optional-on = تشغيل التنبيهات الاختيارية
## 005 FR-033: child-specific items on Home and the child's page
child-items-title = من المدرسة
child-items-open = فتح
child-items-current = الحالية
child-items-past = السابقة
child-items-urgent = عاجل
## 005 FR-029 and FR-030: per-pupil audience in the web composer
inbox-pupils = أولياء تلاميذ محدَّدين
inbox-search-pupils = ابحث عن تلميذ لإضافته
inbox-pupil-no-recipient = لا يوجد مستلم لهذا التلميذ.
inbox-guardian-excluded = مستبعَد
inbox-guardian-exclude = استبعاد
inbox-guardian-include = إضافة
inbox-confirm-no-recipient = أؤكد النشر رغم وجود تلميذ بلا مستلم
## 005 T075
inbox-audience-pupils-readonly = تلاميذ محدّدون ({ $count })
inbox-audience-pupils-web-hint = يُغيَّر هؤلاء المستلمون من موقع المدرسة.
inbox-publish-pupils-no-recipient = لا يمكن نشر هذا الإعلان من الهاتف: تلميذ واحد على الأقل لا يصل إلى أي ولي أمر. أكمِل من موقع المدرسة.
## 027 FR-028 to FR-033: the office home's needs-attention list
attention-title = يحتاج انتباهك
attention-show-all = عرض الكل ({ $count })
attention-kind-generic = تنبيه
## 039 exceptional session (2026-12-20)
ops-tab-extra-sessions = الحصص الإضافية
extra-mark = حصة إضافية
extra-type-makeup = حصة تعويضية
extra-type-revision = مراجعة إضافية
extra-type-recitation-catchup = استدراك الحفظ والتلاوة
extra-type-activity-assessment = نشاط أو تقييم
extra-type-other = أخرى
extra-add-action = إضافة حصة إضافية
extra-form-lead = حصة لمرة واحدة خارج الجدول الأسبوعي
extra-form-back = رجوع إلى جدولي
extra-form-back-list = رجوع إلى الحصص الإضافية
extra-form-details = تفاصيل الحصة
extra-step-when = الموعد والمكان
extra-step-why = النوع والملاحظة
extra-step-next = متابعة
extra-field-group = المجموعة
extra-field-group-hint = مجموعاتك في هذا التاريخ فقط
extra-field-date = التاريخ
extra-field-date-hint = من اليوم حتى نهاية الفصل
extra-field-start = وقت البداية
extra-field-end = وقت النهاية
extra-field-room = الغرفة (اختيارية)
extra-room-none = بلا غرفة
extra-field-teacher = المعلّم
extra-field-type = نوع الحصة
extra-field-reason = السبب (اختياري)
extra-field-reason-hint = تراه الإدارة ويُحفظ في السجل، ولا يظهر للأسر. لا تكتب تفاصيل صحية ولا أسماء الطلاب.
extra-field-note = ملاحظة للطلاب (اختيارية)
extra-field-note-hint = تظهر مع الحصة في جدول الطالب وفي رسالة الأسر. لا تكتب تفاصيل صحية ولا أسماء الطلاب.
extra-form-footer-teacher = تُضاف الحصة إلى جدول المجموعة لهذا التاريخ وحده، ولا تمسّ الجدول الأسبوعي. تُبلَّغ الإدارة والأسر فورًا.
extra-form-footer-office = تُضاف الحصة لهذا التاريخ وحده ولا تمسّ الجدول الأسبوعي. يُبلَّغ المعلّم والأسر عند النشر.
extra-submit = إضافة الحصة
extra-form-cancel = إلغاء
extra-apply-now = تأكيد التغيير
extra-save-draft = حفظ المسودّة
extra-check-title = التحقق من التوفّر
extra-check-ok = لا تعارض في هذا الموعد.
extra-check-blocked = يوجد تعارض يمنع الحفظ.
extra-check-teacher-busy-self = لديك حصة أخرى في هذا الوقت.
extra-check-teacher-busy = لدى { $teacher } حصة أخرى في هذا الوقت: «{ $group }».
extra-check-group-busy = لدى «{ $group }» حصة أخرى في هذا الوقت.
extra-check-room-taken-self = { $room } محجوزة في هذا الوقت. اختر غرفة أخرى أو «بلا غرفة».
extra-check-room-taken = { $room } محجوزة في هذا الوقت: «{ $group }» مع { $teacher }.
extra-check-holiday = هذا اليوم عطلة أو إغلاق منشور: { $label }.
extra-check-outside-window = اختر موعدًا لم يبدأ بعد، قبل نهاية الفصل وداخل فترة نشاط المجموعة.
extra-check-pupils-self = لدى بعض طلابك حصة أخرى في هذا الوقت: { $names }. يمكنك المتابعة.
extra-check-pupils = لدى هؤلاء الطلاب حصة أخرى في هذا الوقت: { $names } («{ $groups }»). يمكن المتابعة.
extra-check-outside-availability = الموعد خارج أوقات عمل المعلّم المعلنة. يمكن المتابعة.
extra-check-rest-day = هذا اليوم عطلة أسبوعية للمدرسة. يمكن المتابعة.
extra-check-programme-day-off = هذا اليوم ليس من أيام برنامج المجموعة. يمكن المتابعة.
extra-check-no-room = لم تُختر غرفة، فلا يجري التحقق من الغرف.
extra-free-rooms = غرف متاحة في هذا الوقت:
extra-teachers-free = متاحون
extra-teachers-busy = غير متاحين
extra-teacher-why-busy = لديه حصة في هذا الوقت
extra-teacher-why-availability = خارج أوقات عمله
extra-error-not-reachable = لا يمكنك إضافة حصة لهذه المجموعة في هذا التاريخ.
extra-error-not-editable = لا يمكن تعديل هذه الحصة أو إلغاؤها بعد بدايتها أو بعد تسجيل الحضور فيها.
extra-error-type-inactive = هذا النوع لم يعد متاحًا. اختر نوعًا آخر.
extra-error-types-limit = يبقى بين نوع واحد و12 نوعًا مفعّلًا.
extra-error-blocked = تعذّر الحفظ بسبب تعارض. راجع التحقق من التوفّر.
extra-error-note-length = الملاحظة 300 حرف على الأكثر.
extra-error-reason-length = السبب 500 حرف على الأكثر.
extra-error-label-length = اسم النوع من حرف واحد إلى 40 حرفًا.
extra-added-banner = أُضيفت الحصة، وأُبلغت الإدارة.
extra-added-banner-office = أُضيفت الحصة، وأُبلغ المعلّم والأسر.
extra-draft-banner = حُفظت المسودّة. تُنشر من «النسخ والمسوّدات».
extra-updated-banner = عُدّلت الحصة.
extra-cancelled-banner = أُلغيت الحصة.
extra-list-title = الحصص الإضافية
extra-period-week = هذا الأسبوع
extra-period-month = هذا الشهر
extra-period-all = كل الفترة
extra-filter-all = الكل
extra-filter-unseen = لم تُراجَع
extra-filter-teachers = أضافها المعلّمون
extra-filter-office = أضافتها الإدارة
extra-filter-cancelled = ملغاة
extra-summary-count =
    { $count ->
        [zero] لا حصص إضافية
        [one] حصة إضافية واحدة
        [two] حصتان إضافيتان
        [few] { $count } حصص إضافية
        [many] { $count } حصة إضافية
       *[other] { $count } حصة إضافية
    }
extra-summary-teachers = منها { $total } أضافها المعلّمون
extra-summary-time = المجموع { $time }
extra-col-when = الموعد
extra-col-group = المجموعة
extra-col-teacher = المعلّم
extra-col-type = النوع
extra-col-state = الحالة
extra-state-new = جديدة
extra-state-office = من الإدارة
extra-state-scheduled = مقرّرة
extra-state-taught = عُقدت
extra-state-cancelled = ملغاة
extra-state-needs-decision = تحتاج قرارًا
extra-needs-decision-hint = المعلّم لم يعد مُسندًا إلى المجموعة في هذا التاريخ.
extra-added-by = بإضافة { $name }
extra-seen = اطّلعت
extra-seen-all = اطّلعت على الكل
extra-edit = تعديل
extra-cancel-session = إلغاء الحصة
extra-open-session = فتح الحصة
extra-close = إغلاق
extra-empty = لا حصص إضافية في هذه الفترة.
extra-detail-type = النوع
extra-detail-reason = السبب
extra-no-reason = لم يذكر المعلّم سببًا.
extra-detail-note = ملاحظة للطلاب
extra-detail-check = التحقق
extra-detail-history = السجل
extra-event-added = أُضيفت الحصة
extra-event-edited = عُدّلت الحصة
extra-event-cancelled = أُلغيت الحصة
extra-event-seen = اطّلعت الإدارة
extra-event-notice-sent = أُبلغت الأسر
extra-event-update-sent = أُرسل تحديث للأسر
extra-event-cancel-notice-sent = أُبلغت الأسر بالإلغاء
extra-event-flagged = تحتاج قرارًا
extra-channel-web = من الموقع
extra-channel-android = من تطبيق أندرويد
extra-channel-iphone = من تطبيق آيفون
extra-channel-mcp = من المساعد
extra-channel-system = تلقائيًا
extra-cancel-title = إلغاء الحصة الإضافية
extra-cancel-lead = تبقى الحصة في السجل ملغاة، وتُبلَّغ الأسر بالإلغاء.
extra-cancel-keep = تراجع
extra-edit-title = تعديل الحصة الإضافية
extra-edit-submit = حفظ التعديل
extra-edit-families-hint = تغيير التاريخ أو الوقت أو الغرفة يُرسل تحديثًا للأسر.
extra-types-title = أنواع الحصص الإضافية
extra-types-lead = يبقى بين نوع واحد و12 نوعًا مفعّلًا. إخفاء نوع لا يغيّر الحصص التي تستعمله.
extra-types-add = إضافة نوع
extra-types-label = اسم النوع
extra-types-rename = إعادة التسمية
extra-types-hide = إخفاء
extra-types-show = إظهار
extra-types-hidden = مخفي
extra-types-save = حفظ
extra-notice-title = حصة إضافية لـ«{ $group }»
extra-notice-body = تُعقد حصة إضافية ({ $kind }) لمجموعة «{ $group }» يوم { $date } من { $start } إلى { $to } في { $room }، مع { $teacher }.
extra-notice-body-no-room = تُعقد حصة إضافية ({ $kind }) لمجموعة «{ $group }» يوم { $date } من { $start } إلى { $to }، مع { $teacher }.
extra-notice-body-no-teacher = تُعقد حصة إضافية ({ $kind }) لمجموعة «{ $group }» يوم { $date } من { $start } إلى { $to } في { $room }.
extra-notice-body-no-room-teacher = تُعقد حصة إضافية ({ $kind }) لمجموعة «{ $group }» يوم { $date } من { $start } إلى { $to }.
extra-error-teacher-required = اختر المعلّم.
extra-choose-teacher = اختر المعلّم
extra-notice-note = ملاحظة للطلاب: { $note }
extra-notice-week = تظهر الحصة في جدول الأسبوع.
extra-notice-update-title = تغيّر موعد الحصة الإضافية لـ«{ $group }»
extra-notice-update-lead = تغيّر موعد الحصة الإضافية. الموعد الجديد:
extra-notice-cancel-title = أُلغيت الحصة الإضافية لـ«{ $group }»
extra-notice-cancel-body = أُلغيت الحصة الإضافية المقرّرة يوم { $date } من { $start } إلى { $to }.
extra-notice-follows = تتبع هذه الرسالة إشعار «{ $label }».
extra-card-word = حصة إضافية
extra-card-unseen-title =
    { $count ->
        [zero] لا حصص إضافية جديدة
        [one] حصة إضافية جديدة
        [two] حصتان إضافيتان جديدتان
        [few] { $count } حصص إضافية جديدة
        [many] { $count } حصة إضافية جديدة
       *[other] { $count } حصة إضافية جديدة
    }
extra-card-unseen-status = بإضافة { $names }
extra-card-unseen-action = عرض الحصص الإضافية
extra-card-decision-title = حصة إضافية تحتاج قرارًا: «{ $group }»، { $date }
extra-card-decision-status = { $teacher } لم يعد مُسندًا إلى المجموعة في هذا التاريخ.
extra-card-decision-action = مراجعة
extra-picker-title = اختيار المعلّم


## 038 guardian presence request
presence-title-urgent = طلب حضور عاجل
presence-title-meeting = دعوة إلى المدرسة
presence-waiting-place-default = مكتب الإدارة
presence-group-message = { $reason }. نرجو حضوركم لاصطحاب ابنكم. مكان الانتظار: { $place }.
presence-slot = { $when } · { $minutes } د
presence-reason-teacher-absent = غياب الأستاذ وإلغاء الحصة
presence-reason-medical-emergency = حالة صحية طارئة
presence-reason-programme-finished = أنهى التلميذ برنامجه ويجب أن يغادر
presence-reason-removed = حُذف السبب بعد انقضاء مدة الحفظ
presence-answer-coming =
    { $gender ->
        [female] قادمة · خلال { $minutes } د
       *[male] قادم · خلال { $minutes } د
    }
presence-answer-coming-no-eta =
    { $gender ->
        [female] قادمة
       *[male] قادم
    }
presence-answer-someone-else = سيأتي: { $name } ({ $relationship }) · خلال { $minutes } د
presence-answer-call-me = اتصلوا بي
presence-answer-slot = الموعد المختار: { $slot }
presence-answer-propose = موعد مقترح: { $when }
presence-row-call-me = طلب الاتصال
presence-row-no-guardian = بلا وليّ أمر موثّق
presence-row-not-reached = لم يصله إشعار
presence-row-no-answer = لم يردّ بعد
presence-row-coming = في الطريق
presence-row-someone-else = سيأتي شخص آخر
presence-row-answered = ردّ
presence-row-handed-over = سُلِّم
presence-row-cancelled = أُلغي الطلب
presence-row-closed = أُغلق
presence-state-open = جارٍ
presence-state-handed-over = سُلِّم
presence-state-closed = أُغلق
presence-state-cancelled = أُلغي الطلب
presence-replies = ردود الأولياء { $answered }/{ $total }
presence-history-sent = أُرسل الطلب
presence-history-answered = { $who }: { $answer }
presence-history-answered-plain = ردّ وليّ الأمر
presence-history-reminded = أُرسل تذكير ({ $count })
presence-history-escalated = نُبّه { $name } للاتصال
presence-history-called = اتصال بـ{ $guardian }: { $outcome }
presence-history-printed = طُبعت قائمة الاستلام
presence-history-handed-over = سُلِّم إلى { $collector }
presence-history-cancelled = أُلغي الطلب: { $reason }
presence-history-closed = أُغلق الطلب
presence-history-reason-removed = حُذف السبب بعد انقضاء مدة الحفظ
presence-actor-system = النظام
presence-call-no-outcome = بلا نتيجة بعد
presence-button-coming =
    { $gender ->
        [female] أنا قادمة
       *[male] أنا قادم
    }
presence-button-someone-else = سيأتي شخص آخر
presence-button-call-me = اتصلوا بي
presence-waiting-for-you =
    { $gender ->
        [female] ينتظر ردّكِ
       *[male] ينتظر ردّك
    }
presence-card-word-urgent = طلب حضور عاجل
presence-card-word-escalated = يحتاج اتصالًا
presence-card-word-follow-up = طلب حضور للمتابعة
presence-card-call = اتصال
presence-card-replies = ردود الأولياء
presence-card-open = فتح الطلب
presence-card-no-answer-since = بلا ردّ منذ { $duration }
presence-duration-minutes =
    { $count ->
        [zero] أقل من دقيقة
        [one] دقيقة واحدة
        [two] دقيقتين
        [few] { $count } دقائق
        [many] { $count } دقيقة
       *[other] { $count } دقيقة
    }
presence-duration-hours =
    { $count ->
        [zero] أقل من ساعة
        [one] ساعة واحدة
        [two] ساعتين
        [few] { $count } ساعات
        [many] { $count } ساعة
       *[other] { $count } ساعة
    }
presence-duration-days =
    { $count ->
        [zero] أقل من يوم
        [one] يوم واحد
        [two] يومين
        [few] { $count } أيام
        [many] { $count } يومًا
       *[other] { $count } يوم
    }
presence-duration-and = { $first } و{ $second }
presence-card-group = حصة { $group } الملغاة
presence-card-reply-by = آخر أجل للرد: { $date }
presence-excluded-other-session = لديه حصة أخرى لاحقًا اليوم
presence-excluded-adult-learner = متعلّم بالغ
presence-excluded-age-18 = بلغ 18 سنة
presence-problem-not-handler = طلبات الحضور خاصة بالمدير والإداريين.
presence-problem-urgent-open = لهذا التلميذ طلب حضور عاجل جارٍ.
presence-problem-closed = أُغلق هذا الطلب، ولم يعد يقبل ردًّا.
presence-problem-no-recipient = لا يصل هذا الطلب إلى أي وليّ أمر بإشعار. أكّد الإرسال ليُسجَّل الطلب وتتصل المدرسة.
presence-problem-reason-required = اختر سبب الطلب العاجل.
presence-problem-slots-invalid = راجع المواعيد المقترحة وآخر أجل للرد.
presence-problem-answer-invalid = هذا الرد غير متاح لهذا الطلب.

## 038 guardian presence request (apps)
presence-app-title = طلب حضور
presence-app-compose-title = طلب حضور وليّ الأمر
presence-app-tracking-title = ردود الأولياء
presence-app-child-title = طلبات المدرسة
presence-app-urgent = عاجل
presence-app-non-urgent = غير عاجل
presence-app-reason = السبب
presence-app-waiting-place = مكان الانتظار
presence-app-note = ملاحظة (اختيارية)
presence-app-note-hint = لا تكتب تفاصيل صحية أو طبية.
presence-app-eta = وقت الوصول
presence-app-eta-15 = 15 د
presence-app-eta-30 = 30 د
presence-app-eta-60 = ساعة
presence-app-other-name = الاسم الكامل
presence-app-other-relationship = صلة القرابة بالطفل
presence-app-other-id = سيُطلب منه إظهار بطاقة الهوية عند الاستلام.
presence-app-send-answer = إرسال الرد
presence-app-answer-legend = ردّك
presence-app-your-answer = ردّك: { $answer }
presence-app-call-school = اتصال بالمدرسة
presence-app-co-guardians = الأولياء الآخرون
presence-app-no-answer-yet = لم يردّ بعد
presence-app-cancelled-reason = أُلغي الطلب: { $reason }
presence-app-collected = استلمه { $collector } · { $time }
presence-app-slots = المواعيد المقترحة
presence-app-pick-slot = اختيار هذا الموعد
presence-app-propose = اقتراح موعد آخر
presence-app-reply-privately = ردّ خاص على الإدارة
presence-app-reply-by = الرد قبل { $date }
presence-app-date = التاريخ
presence-app-time = الوقت (س:د)
presence-app-recipients = المُرسَل إليهم
presence-app-flag-attendance = يتلقى إشعارات الحضور
presence-app-flag-verified = رقم موثّق
presence-app-flag-app = التطبيق مفعّل
presence-app-flag-no-app = بدون التطبيق
presence-app-escalation-line = إن لم يردّ أحد خلال { $minutes } دقيقة، يُنبَّه المكلَّف بالمتابعة للاتصال.
presence-app-lock-preview = على شاشة القفل
presence-app-no-reachable = لا يمكن تنبيه أي وليّ مختار عبر التطبيق: سيظهر الطلب في قائمة الاتصال.
presence-app-confirm-send = أؤكد الإرسال
presence-app-send = إرسال الطلب
presence-app-sent = أُرسل الطلب.
presence-app-open-urgent = لهذا التلميذ طلب عاجل مفتوح.
presence-app-open-existing = فتح الطلب
presence-app-subject = الموضوع
presence-app-message = الرسالة
presence-app-add-slot = إضافة موعد
presence-app-remove-slot = حذف
presence-app-policy-slots = المواعيد المقترحة فقط
presence-app-policy-slots-or-propose = المواعيد أو يقترح الوليّ موعدًا آخر
presence-app-policy-guardian-proposes = الوليّ يقترح الموعد
presence-app-reply-by-label = آخر أجل للرد
presence-app-remind = تذكير من لم يردّ
presence-app-reminded = أُرسل التذكير إلى { $total }
presence-app-reminded-some = أُرسل التذكير إلى { $total }. { $unreachable } لا يصلهم إشعار: اتصلوا بهم.
presence-app-remind-nobody = لا يمكن تذكير أحد عبر التطبيق. اتصلوا بوليّ الأمر.
presence-app-handover = سُلِّم
presence-app-handover-title = من استلم التلميذ؟
presence-app-collector-guardian = وليّ تلقّى الطلب
presence-app-collector-named = الشخص المذكور في الرد
presence-app-collector-other = شخص آخر
presence-app-collector-name = اسم المستلِم
presence-app-collector-relationship = صلته بالتلميذ
presence-app-cancel = إلغاء الطلب
presence-app-cancel-reason = سبب الإلغاء
presence-app-close = إغلاق الطلب
presence-app-call = اتصال
presence-app-history = السجل
presence-app-outcome-title = ما نتيجة المكالمة؟
presence-app-minutes-ago = { $minutes } د
presence-app-escalated-to = نُبِّه: { $name }
presence-app-group-ask = اطلب من الأولياء الحضور لاستلام أبنائهم
presence-app-group-counts = { $students } تلميذًا · { $guardians } وليًّا · { $total } بدون التطبيق
presence-app-group-without-recipient =
    { $count ->
        [zero] لا تلميذ بلا وليّ أمر موثّق
        [one] تلميذ واحد بلا وليّ أمر موثّق: تواصلوا معه يدويًا
        [two] تلميذان بلا وليّ أمر موثّق: تواصلوا معهما يدويًا
        [few] { $count } تلاميذ بلا وليّ أمر موثّق: تواصلوا معهم يدويًا
        [many] { $count } تلميذًا بلا وليّ أمر موثّق: تواصلوا معهم يدويًا
       *[other] { $count } تلميذ بلا وليّ أمر موثّق: تواصلوا معهم يدويًا
    }
presence-app-group-excluded = مستثنون
presence-app-waiting-place-hint = فارغ: مكتب الإدارة
presence-app-message-preview = ما سيقرؤه الأولياء
presence-app-quick-coming = أنا قادم/ة
presence-app-quick-call-me = اتصلوا بي
presence-app-unavailable = هذا الطلب لم يعد متاحًا.
presence-app-err-eta = اختر وقت الوصول.
presence-app-err-answer = أكمل الاسم وصلة القرابة ووقت الوصول.
presence-app-err-slots = تحقّق من تاريخ ووقت كل موعد (5 على الأكثر).
presence-app-err-reason = اختر سببًا.
presence-app-err-fields = أكمل الموضوع والرسالة وآخر أجل للرد.
presence-app-err-confirm = أكّد الإرسال أولًا.
presence-app-err-note = الملاحظة أطول من 280 حرفًا.
presence-app-err-collector = حدّد من استلم التلميذ.
presence-app-err-cancel = اكتب سبب الإلغاء.
presence-app-count-coming = في الطريق { $total }
presence-app-count-someone-else = شخص آخر { $total }
presence-app-count-call-me = اتصلوا بي { $total }
presence-app-count-no-guardian = بلا وليّ أمر موثّق { $total }
presence-app-count-no-answer = بلا رد { $total }
presence-app-count-not-reached = لم يصله { $total }
presence-app-count-handed-over = سُلِّم { $total }

## 038 guardian presence request (ios)
presence-ios-change-answer = تغيير الرد
presence-ios-answer-sent = أُرسل ردّك.
presence-ios-flag-unverified = رقم غير موثّق
presence-ios-slot-policy = طريقة تحديد الموعد
presence-ios-slot-duration = المدة (د)
presence-ios-cancel-message = سيرى الأولياء أن الطلب أُلغي.
presence-ios-group-title = طلب الحضور الجماعي

## 038 guardian presence request (web)
presence-web-answered =
    { $gender ->
        [female] أرسلتِ ردّكِ
       *[male] أرسلتَ ردّك
    }
presence-web-ask = اطلب الحضور
presence-web-banner-urgent = طلب حضور عاجل جارٍ
presence-web-banner-meeting = دعوة إلى المدرسة جارية
presence-web-child-empty = لا طلبات من المدرسة لهذا الطفل.
presence-web-empty = لا طلبات حضور هنا.
presence-web-list-title = طلبات الحضور
presence-web-opened = فُتح { $time }
presence-web-past = السابقة
presence-web-print = طباعة قائمة الاستلام
presence-web-print-title = قائمة الاستلام
presence-web-sent-by = أرسله { $name } · { $time }

## 040 behaviour notes
## Kinds (FR-005): always shown with their icon.
behaviour-kind-praise = إشادة
behaviour-kind-concern = تنبيه
behaviour-kind-incident = حادثة
## Preset motives (FR-006, FR-007): worded for the pupil's recorded sex.
behaviour-motive-praise-helped-classmate =
    { $gender ->
        [female] ساعدت زميلتها
       *[male] ساعد زميله
    }
behaviour-motive-praise-participated =
    { $gender ->
        [female] شاركت بفاعلية
       *[male] شارك بفاعلية
    }
behaviour-motive-praise-memorised =
    { $gender ->
        [female] أتقنت الحفظ
       *[male] أتقن الحفظ
    }
behaviour-motive-praise-tidy =
    { $gender ->
        [female] رتّبت مكانها
       *[male] رتّب مكانه
    }
behaviour-motive-praise-other = أخرى
behaviour-motive-concern-talking = الكلام أثناء الدرس
behaviour-motive-concern-no-homework =
    { $gender ->
        [female] لم تُحضر الواجب
       *[male] لم يُحضر الواجب
    }
behaviour-motive-concern-no-supplies =
    { $gender ->
        [female] لم تُحضر أدواتها
       *[male] لم يُحضر أدواته
    }
behaviour-motive-concern-distracted = تشتّت الانتباه
behaviour-motive-concern-other = أخرى
behaviour-motive-incident-minor-fight =
    { $gender ->
        [female] شجار بسيط مع زميلة
       *[male] شجار بسيط مع زميل
    }
behaviour-motive-incident-damaged-items = إتلاف أدوات
behaviour-motive-incident-left-without-permission =
    { $gender ->
        [female] خرجت دون إذن
       *[male] خرج دون إذن
    }
behaviour-motive-incident-other = أخرى
## Compose (FR-002, FR-005 to FR-011)
behaviour-note-button = ملاحظة
behaviour-note-button-count = ملاحظة ({ $count })
behaviour-note-action = ملاحظة سلوك
behaviour-note-selected = ملاحظة سلوك للمحدَّدين ({ $count })
behaviour-compose-title = ملاحظة سلوك
behaviour-compose-about = عن: { $name }
behaviour-compose-about-many = عن { $count } تلاميذ
behaviour-compose-kind = النوع
behaviour-compose-motives = الأسباب
behaviour-compose-motives-count = الأسباب ({ $count })
behaviour-compose-text = نص (اختياري)
behaviour-compose-text-required = نص (مطلوب مع «أخرى»)
behaviour-compose-counter = { $count } / 280
behaviour-compose-hint-health = لا تكتب تفاصيل صحية أو طبية.
behaviour-compose-hint-others = لا تذكر أسماء تلاميذ آخرين.
behaviour-compose-hint-wording = يُكتب النص كما هو؛ اختر صياغة لا تحتاج إلى تذكير أو تأنيث.
behaviour-compose-audience = إلى من؟
behaviour-audience-direction = الإدارة فقط
behaviour-audience-guardians = الأولياء فقط
behaviour-audience-both = الإدارة والأولياء
behaviour-compose-audience-required = اختر لمن تُرسل الملاحظة.
behaviour-compose-preview = ما ستقرؤه الأسرة
behaviour-compose-recipients = { $count ->
        [zero] لا يصل إلى أي وليّ أمر
        [one] وليّ أمر واحد
        [two] وليّا أمر
        [few] { $count } أولياء أمور
        [many] { $count } وليّ أمر
       *[other] { $count } وليّ أمر
    }
behaviour-compose-no-recipient = لا يصل هذا التلميذ إلى أي وليّ أمر؛ ستصل الملاحظة إلى الإدارة فقط إن اخترتها.
behaviour-compose-push-line = يصل إلى الأسرة تنبيه عام دون اسم أو نص: «لديك تنبيه جديد من { $school }.»
behaviour-compose-next = التالي
behaviour-compose-back = رجوع
behaviour-compose-send = إرسال
behaviour-compose-sent = أُرسلت الملاحظة.
behaviour-compose-queued = حُفظت الملاحظة وستُرسل مع السجلّ عند عودة الاتصال.
behaviour-compose-refused = لم تُرسل الملاحظة: { $reason }
behaviour-error-motives = اختر سببًا واحدًا على الأقل.
behaviour-error-kind = اختر النوع.
behaviour-error-body = النص مطلوب مع «أخرى»، وبحدّ أقصى 280 حرفًا.
behaviour-error-reach = لم تعد تدرّس هذا التلميذ.
behaviour-error-reason = اكتب السبب (280 حرفًا على الأكثر).
behaviour-error-window = لا يمكن تغيير الملاحظة بعد الاطّلاع عليها.
behaviour-error-stale = تغيّرت الملاحظة؛ أعد فتحها.
behaviour-error-withdrawn = سُحبت هذه الملاحظة.
behaviour-error-too-many = أكثر من 200 ملاحظة؛ ضيّق التصفية.
behaviour-error-purpose = اكتب الغرض من التصدير.
## Family copy (FR-014 to FR-017, FR-028, FR-029)
behaviour-family-title = ملاحظات المعلّمين
behaviour-family-read = قراءة الملاحظة
behaviour-family-read-praise = قراءة الإشادة
behaviour-family-item-body = ملاحظة من المدرسة عن طفلكم
behaviour-family-from =
    { $gender ->
        [female] من المعلّمة { $name }
       *[male] من المعلّم { $name }
    }
behaviour-family-from-director =
    { $gender ->
        [female] من المديرة { $name }
       *[male] من المدير { $name }
    }
behaviour-family-acknowledge = أؤكّد الاطّلاع
behaviour-family-acknowledged = تمّ تأكيد الاطّلاع
behaviour-family-reply = ردّ خاص
behaviour-family-corrected = تصحيح مهم
behaviour-family-history = النسخة الأولى
behaviour-family-withdrawn =
    { $gender ->
        [female] سحبت المعلّمة هذه الملاحظة
       *[male] سحب المعلّم هذه الملاحظة
    }
behaviour-family-withdrawn-director =
    { $gender ->
        [female] سحبت المديرة هذه الملاحظة
       *[male] سحب المدير هذه الملاحظة
    }
behaviour-family-direction-word = كلمة الإدارة
## Direction (FR-019 to FR-023)
behaviour-feed-title = ملاحظات السلوك
behaviour-mine-title = ملاحظاتي
behaviour-feed-empty = لا ملاحظات بعد.
behaviour-feed-summary-total = كل الملاحظات
behaviour-feed-summary-unread = غير مقروءة
behaviour-feed-summary-incidents = حوادث تنتظر الإدارة
behaviour-feed-summary-follow-ups = متابعات مستحقة
behaviour-filter-all = الكل
behaviour-filter-unread = غير مقروءة
behaviour-filter-kind = النوع
behaviour-filter-follow-up = متابعة
behaviour-filter-group = المجموعة
behaviour-filter-teacher = المعلّم
behaviour-col-pupil = التلميذ
behaviour-col-kind = النوع
behaviour-col-motives = الأسباب
behaviour-col-author = الكاتب
behaviour-col-date = التاريخ
behaviour-col-state = الحالة
behaviour-more-motives = +{ $count }
behaviour-state-sent = أُرسلت
behaviour-state-read-direction = قرأتها الإدارة
behaviour-state-acknowledged-direction =
    { $gender ->
        [female] اطّلعت المديرة
       *[male] اطّلع المدير
    }
behaviour-state-forwarded = أُحيلت إلى الأسرة
behaviour-state-opened = فتحتها الأسرة
behaviour-state-acknowledged = أكّدت الأسرة الاطّلاع
behaviour-state-replied = ردّت الأسرة
behaviour-state-corrected = صُحّحت
behaviour-state-withdrawn = سُحبت
behaviour-state-follow-up = متابعة: { $date }
behaviour-unread = جديدة
behaviour-action-acknowledge = اطّلعت
behaviour-action-reply-author = ردّ على الكاتب
behaviour-action-forward = إحالة إلى الأسرة
behaviour-action-call = اتصال بوليّ الأمر
behaviour-action-follow-up = متابعة
behaviour-action-follow-up-done = تمّت المتابعة
behaviour-action-follow-up-change = تغيير التاريخ
behaviour-action-follow-up-clear = إلغاء المتابعة
behaviour-action-correct = تصحيح
behaviour-action-withdraw = سحب
behaviour-action-export = تصدير
behaviour-detail-title = ملاحظة عن { $name }
behaviour-detail-history = السجلّ
behaviour-detail-staff-thread = بين الإدارة والكاتب
behaviour-detail-staff-placeholder = اكتب رسالة
behaviour-detail-send = إرسال
behaviour-notice-follow-up-set = حُفظ تاريخ المتابعة.
behaviour-notice-message-sent = أُرسلت الرسالة.
behaviour-notice-call-saved = سُجّلت المكالمة.
behaviour-event-direction-acknowledged = اطّلعت الإدارة
behaviour-event-forwarded = أُحيلت إلى الأسرة
behaviour-event-called = اتصال: { $outcome }
behaviour-event-follow-up-set = متابعة في { $date }
behaviour-event-follow-up-done = تمّت المتابعة
behaviour-event-follow-up-cleared = أُلغيت المتابعة
behaviour-event-withdrawn = سُحبت: { $reason }
behaviour-event-written = كُتبت
behaviour-event-corrected = صُحّحت: { $reason }
behaviour-forward-title = إحالة إلى الأسرة
behaviour-forward-recipients = من يستلم
behaviour-forward-word = كلمة الإدارة (اختياري)
behaviour-forward-ack = طلب تأكيد الاطّلاع
behaviour-forward-unchanged = يصل نصّ الكاتب كما هو.
behaviour-forward-send = إحالة
behaviour-follow-up-title = تاريخ المتابعة
behaviour-follow-up-hint = تذكير للإدارة فقط؛ لا يُعلَم به أحد.
behaviour-follow-up-clear-warning = تُلغى المتابعة دون تسجيلها منجزة.
behaviour-correct-title = تصحيح الملاحظة
behaviour-correct-original = النسخة الحالية
behaviour-correct-reason = سبب التصحيح
behaviour-correct-warning = تصل الأسرة «تصحيح مهم» ويُطلب منها تأكيد الاطّلاع من جديد.
behaviour-withdraw-title = سحب الملاحظة
behaviour-withdraw-reason = سبب السحب
behaviour-withdraw-warning = لا يُرسل أي تنبيه. إن كانت الأسرة قد فتحتها، يبقى سطر واحد مع السبب.
behaviour-export-title = تصدير الملاحظات
behaviour-export-purpose = الغرض من التصدير
behaviour-export-confidential = سرّي: ملاحظات سلوك عن قُصّر. لا يُشارك إلا مع من وافقت عليه المدرسة.
behaviour-export-file = ملاحظات-السلوك.csv
## Student tab (FR-025)
behaviour-tab = السلوك
behaviour-term-counts = حسب الفصل
behaviour-term-row = { $term }: إشادة { $praise } · تنبيه { $concern } · حادثة { $incident }
## «يحتاج انتباهك» cards (FR-044)
behaviour-card-incident = حادثة للإدارة
behaviour-card-incident-status = { $author } · { $time }
behaviour-card-follow-up = متابعة مستحقة
behaviour-card-follow-up-status = متابعة: { $date }
behaviour-card-open = فتح الملاحظة

creation-invite-guardian = إرسال دعوة للدخول بصفة وليّ أمر
creation-invite-teacher = إرسال دعوة للدخول بصفة أستاذ
creation-invite-staff = إرسال دعوة للدخول إلى التطبيق
students-invite-submitted = سُجّل التلميذ وأُرسلت دعوات أولياء الأمور.
students-invite-held = تم تسجيل التلميذ. تأجّل إرسال بعض الدعوات بسبب الحد اليومي للبريد.
students-invite-unconfirmed = تم تسجيل التلميذ، وتعذّر تأكيد إرسال إحدى الدعوات. راجع الدعوات قبل إعادة الإرسال.
students-invite-replayed = التلميذ مسجّل بالفعل. راجع الدعوات قبل إعادة الإرسال.

# 041 · Browser notifications onboarding
web-push-offer = هل تريد تفعيل إشعارات المدرسة على هذا الجهاز؟
web-push-later = لاحقًا
web-push-install = أضف المدرسة إلى الشاشة الرئيسية من قائمة المشاركة، ثم افتح التطبيق لتفعيل الإشعارات.
web-push-blocked = الإشعارات محظورة. يمكنك السماح بها من إعدادات المتصفح أو الجهاز.
web-push-device = الإشعارات على هذا الجهاز
web-push-categories = فئات الإشعارات
web-push-email = البريد الإلكتروني الاحتياطي
web-push-category-enable = تفعيل
web-push-category-disable = إيقاف

# 041 · Notification center
notification-center-title = الإشعارات
notification-center-all = الكل
notification-center-unread = غير مقروءة
notification-center-follow-up = تحتاج متابعة
notification-center-read-all = تعليم الكل كمقروء
notification-center-empty = لا توجد إشعارات في هذا العرض.
notification-center-urgent = عاجل
notification-center-more = المزيد من الإشعارات
notification-center-presence = طلب حضور عاجل يحتاج متابعة
notification-center-cover = تحديث التغطية
notification-center-behaviour = ملاحظة سلوك واردة
notification-center-suggestion = اقتراح بانتظار المراجعة
notification-center-activity = ردود على نشاط
notification-center-extra-session = تحديث حصة إضافية

## Spotlight (feature 044)

spotlight-title = البحث والإجراءات
spotlight-open = بحث وإجراءات
spotlight-placeholder = ابحث عن اسم أو اكتب إجراءً
spotlight-best = أفضل نتيجة
spotlight-suggested = اقتراحات لك
spotlight-more = نتائج أخرى
spotlight-all = عرض الكل
spotlight-none = لا توجد نتائج
spotlight-none-hint = جرّب جزءًا من الاسم أو إجراءً آخر
spotlight-did-you-mean = هل تقصد
spotlight-failed = تعذّر البحث
spotlight-retry = إعادة المحاولة
spotlight-offline = لا يوجد اتصال. افتح الصفحات من القائمة.
spotlight-browse = إجراءات السجل
spotlight-back = رجوع
spotlight-close = إغلاق
spotlight-clear = مسح البحث
spotlight-move = تنقّل
spotlight-enter = فتح
spotlight-page = صفحة
spotlight-kind-student = تلميذ
spotlight-kind-guardian = ولي
spotlight-kind-staff = موظف
spotlight-kind-group = مجموعة
spotlight-kind-session = حصة
spotlight-kind-receipt = وصل
spotlight-kind-notice = إعلان
spotlight-choose-student = اختيار تلميذ
spotlight-choose-guardian = اختيار ولي
spotlight-choose-staff = اختيار موظف
spotlight-choose-group = اختيار مجموعة
spotlight-choose-session = اختيار حصة
spotlight-task-register = أخذ الحضور
spotlight-alias-register = سجل حضور غياب تسجيل register appel
spotlight-task-attendance = تسجيل غياب
spotlight-alias-attendance = غائب غايب تغيب حضور absence
spotlight-task-note = إضافة ملاحظة
spotlight-alias-note = سلوك مدح كتابة اكتب سجل observation
spotlight-task-pay = تسجيل دفعة
spotlight-alias-pay = دفع تسديد خلاص مبلغ paiement
spotlight-task-receipts = عرض الإيصالات
spotlight-alias-receipts = وصل وصولات ايصال دفع recu
spotlight-task-child-progress = عرض تقدّم الحفظ
spotlight-alias-child-progress = حفظ قرآن متابعة تقدم
spotlight-task-child-attendance = الحضور
spotlight-alias-child-attendance = غياب حضور absence
spotlight-task-child-timetable = جدول الحصص
spotlight-alias-child-timetable = جدول حصص emploi temps
spotlight-task-child-enquiry = مراسلة المدرسة
spotlight-alias-child-enquiry = اتصال رسالة سؤال الإدارة contact message
spotlight-task-statement = كشف الحساب
spotlight-alias-statement = رسوم وصل دفعات ديون relevé paiement
spotlight-task-enrol = تسجيل تلميذ جديد
spotlight-alias-enrol = تسجيل إدراج إضافة تلميذ inscription
spotlight-task-paper-print = طباعة أوراق الأسبوع
spotlight-alias-paper-print = طباعة أوراق المعلمين حضور حفظ ورقية imprimer print
spotlight-task-paper-enter = إدخال ورقة
spotlight-alias-paper-enter = إدخال تسجيل ورقة ورقية سجل معلم saisir enter
spotlight-task-presence = طلب حضور الولي
spotlight-alias-presence = استدعاء ولي convocation
spotlight-task-guardians = الاتصال بالولي
spotlight-alias-guardians = اتصال ولي هاتف مراسلة رسالة appeler
spotlight-task-progress = متابعة الحفظ
spotlight-alias-progress = حفظ قرآن تقدم
spotlight-task-timetable = جدول التلميذ
spotlight-alias-timetable = جدول حصص emploi temps
spotlight-task-guardian-record = ملف الولي
spotlight-alias-guardian-record = اتصال هاتف أبناء رسالة
spotlight-task-staff-record = ملف الموظف
spotlight-alias-staff-record = جدول غياب بديل استخلاف مراسلة
spotlight-task-write-guardian = مراسلة الوليّ
spotlight-alias-write-guardian = مراسلة رسالة خاصة ولي
spotlight-task-write-staff = مراسلة الموظف
spotlight-alias-write-staff = مراسلة رسالة خاصة زميل
spotlight-task-roster = قائمة المجموعة
spotlight-alias-roster = تلاميذ فوج قسم classe
spotlight-task-my-roster = قائمة المجموعة
spotlight-alias-my-roster = تلاميذ فوج قسم classe
spotlight-task-extra-session = إضافة حصة استثنائية
spotlight-alias-extra-session = حصة موعد إضافية seance
spotlight-task-group-presence = طلبات حضور أولياء المجموعة
spotlight-alias-group-presence = استدعاء أولياء رسالة
spotlight-alias-page-inbox = رسالة مراسلة إعلان messages
spotlight-alias-page-profile = ملفي
spotlight-alias-page-today = غيابات اليوم غياب حصص البحث في الحصص
spotlight-alias-page-sessions = بحث حصة
spotlight-alias-page-timetable = جدول emploi temps الجداول الأسبوعية
spotlight-alias-page-groups = فوج أفواج قسم إنشاء جدول المجموعة
spotlight-alias-page-group-week = أسبوع جدول
spotlight-alias-page-notification-center = تنبيهات إشعارات
spotlight-alias-page-conversations = محادثة رسالة
spotlight-alias-page-suggestions = اقتراح
spotlight-alias-page-behaviour-notes = ملاحظات سلوك
spotlight-alias-page-calendar = عطلة تقويم قاعة
spotlight-alias-page-late-registers = سجلات متأخرة حضور
spotlight-alias-page-my-week = جدول حصص emploi temps
spotlight-alias-page-children-timetable = جدول الأبناء emploi temps
spotlight-alias-page-students = تلميذ تلاميذ طالب
spotlight-alias-page-my-groups = فوج أفواجي قسم
spotlight-alias-page-my-behaviour-notes = ملاحظاتي سلوك
spotlight-alias-page-staff = معلم معلمين دعوة
spotlight-alias-page-my-record = ملفي
spotlight-alias-page-people = دعوة مستخدم صلاحيات الأشخاص
spotlight-alias-page-employees = موظف دعوة
spotlight-alias-page-inventory = تجهيزات معدات
spotlight-alias-page-tuition = مالية مدفوعات رسوم دفع
spotlight-alias-page-pay = رواتب أجور
spotlight-alias-page-settings = إعدادات المدرسة الهوية
spotlight-count = عدد النتائج

# Stage 2: typed dates, amounts and audiences (FR-009, FR-013 to FR-017).
# Task titles and the words that find them (FR-006).
spotlight-task-cancel-lesson = إلغاء حصة
spotlight-alias-cancel-lesson = إلغاء الغاء ألغي حصة درس annuler annulation cancel
spotlight-task-add-extra-lesson = إضافة حصة استثنائية
spotlight-alias-add-extra-lesson = حصة إضافية اضافية استثنائية استدراك زيادة موعد rattrapage séance extra lesson
spotlight-task-change-timetable = تغيير الجدول
spotlight-alias-change-timetable = تغيير تعديل جدول الجدول التوقيت استعمال الزمن emploi du temps horaire modifier timetable schedule
spotlight-task-move-lesson = تغيير وقت حصة
spotlight-alias-move-lesson = تأجيل أجل تغيير وقت موعد نقل حصة درس déplacer reporter move
spotlight-task-cover-lesson = تعويض حصة
spotlight-alias-cover-lesson = تعويض بديل استخلاف تغطية حصة remplacement remplacer cover
spotlight-task-teacher-absence = الإبلاغ عن غياب معلّم
spotlight-alias-teacher-absence = غياب غائب معلم أستاذ أستاذة شيخ absence enseignant teacher
spotlight-task-group-notice = إعلان لمجموعة أو مستوى
spotlight-alias-group-notice = إعلان رسالة تبليغ إشعار مستوى فوج أفواج annonce message notice
spotlight-task-pupil-message = رسالة بخصوص تلميذ
spotlight-alias-pupil-message = رسالة مراسلة تبليغ اتصال ولي message parent
# Words the server reads as a date, a currency or recipients. Space-separated.
spotlight-words-yesterday = أمس امس البارح البارحة hier yesterday
spotlight-words-today = اليوم aujourd'hui today
spotlight-words-tomorrow = غدا غداً غد غدوة demain tomorrow
spotlight-words-currency-DZD = دج د.ج دينار دنانير جزائري da dzd dinar dinars
spotlight-words-currency-other = يورو أورو اورو دولار درهم ريال جنيه euro euros eur dollar dollars usd mad tnd
spotlight-words-guardians = أولياء اولياء الأولياء الاولياء ولي الولي آباء الآباء parents responsables guardians
spotlight-words-students = تلاميذ التلاميذ تلميذ طلاب الطلاب élèves eleves students pupils
spotlight-words-lesson = حصة الحصة حصص درس الدرس séance seance cours lesson class
spotlight-words-weekday-1 = الاثنين lundi monday
spotlight-words-weekday-2 = الثلاثاء mardi tuesday
spotlight-words-weekday-3 = الأربعاء mercredi wednesday
spotlight-words-weekday-4 = الخميس jeudi thursday
spotlight-words-weekday-5 = الجمعة vendredi friday
spotlight-words-weekday-6 = السبت samedi saturday
spotlight-words-weekday-7 = الأحد dimanche sunday
# Part labels: the recognised value as a chip.
spotlight-parts = ما فُهم من البحث
spotlight-part-date = { $day } { $date }
spotlight-part-recipients-guardians = إلى الأولياء
spotlight-part-recipients-students = إلى التلاميذ
spotlight-part-recipients-both = إلى التلاميذ والأولياء
spotlight-part-recipients-missing = إلى من؟
spotlight-part-kind-date = التاريخ
spotlight-part-kind-time = الوقت
spotlight-part-kind-amount = المبلغ
spotlight-part-kind-recipients = المستلمون
# Problems: why a value cannot be used as typed.
spotlight-problem-date-invalid = هذا التاريخ غير موجود في التقويم.
spotlight-problem-time-invalid = هذا الوقت غير موجود.
spotlight-problem-time-two = اختر وقتا واحدا.
spotlight-problem-time-unused = لا مهمة تأخذ هذا الوقت.
spotlight-problem-date-two = كتبت تاريخين. اختر واحدًا.
spotlight-problem-date-year = أيّ سنة تقصد؟
spotlight-problem-date-past = لا يمكن تغيير حصة مضى يومها.
spotlight-problem-date-unused = هذا الإجراء لا يأخذ تاريخًا. احذف التاريخ أو اختر إجراءً آخر.
spotlight-problem-amount-zero = المبلغ يجب أن يكون أكبر من صفر.
spotlight-problem-amount-negative = لا يُقبل مبلغ سالب. لإرجاع مال استعمل الاسترداد.
spotlight-problem-amount-precision = المبلغ فيه أرقام بعد الفاصلة أكثر مما تقبله عملة المدرسة.
spotlight-problem-amount-range = المبلغ كبير جدًا.
spotlight-problem-amount-two = كتبت رقمين. اختر المبلغ.
spotlight-problem-amount-currency = هذه ليست عملة المدرسة. لا يُحوَّل المبلغ.
spotlight-problem-amount-separator = لم يتضح هل الفاصلة للآلاف أم للكسور. اختر المبلغ.
spotlight-problem-amount-record = هذا الرقم هو أيضًا رقم تلميذ. هل تقصد مبلغًا؟
spotlight-problem-amount-unused = هذا الإجراء لا يأخذ مبلغًا. احذف المبلغ أو اكتب «دفعة».
spotlight-problem-recipients-missing = اختر من تصله الرسالة.
spotlight-problem-recipients-unused = هذا الإجراء لا يأخذ مستلمين.
# Choices and rows the stage 2 answer adds.
spotlight-choice-record = رقم التلميذ { $value }
spotlight-groups-all = كل المجموعات المطابقة
spotlight-recipients-guardians = أولياء التلاميذ
spotlight-recipients-students = التلاميذ
spotlight-recipients-both = التلاميذ وأولياؤهم
spotlight-lesson-open = السجل مفتوح
spotlight-lesson-submitted = السجل مُرسَل
spotlight-message-announcement = إعلان لأولياء التلميذ
spotlight-message-private = اتصال أو محادثة مع الولي
# Chips in the field (web and apps).
spotlight-chip-edit = تغيير { $label }
spotlight-chip-remove = حذف { $label }
spotlight-chip-choose = اختر
spotlight-chip-problem = يحتاج تصحيحًا
spotlight-stale = تغيّر اليوم منذ البحث. يُعاد البحث.
# The register opened from Spotlight with a pupil and a suggested mark (FR-014).
spotlight-register-suggest = سجّل غياب { $name }؟
spotlight-register-suggest-hint = لم يُسجَّل شيء بعد. اضغط «غائب» للتسجيل.
spotlight-register-already = غياب { $name } مسجّل من قبل.
spotlight-register-submitted = هذا السجل مُرسَل. التصحيح يحتاج سببًا.

# Feature 045: printable documents.
ops-metric-browser-ms = ساعة المتصفح (ملّي ثانية)
ops-metric-pdf-refused = مستندات رُفضت لنفاد الحصة
ops-metric-emails-skipped = رسائل تنبيه أُسقطت لنفاد الحصة
pdf-busy = تعذّر تجهيز المستند الآن. أعد المحاولة بعد قليل.
pdf-footer = وثيقة داخلية · طبعها: { $name } · { $at }
pdf-footer-family = طبعها: { $name } · { $at }
pdf-page = صفحة
pdf-receipt-school-copy = نسخة للمدرسة
pdf-signature = التوقيع
pdf-filtered = المحدد
pdf-truncated = القائمة طويلة: طُبع أول { $count }.
pdf-cards-batch = دفعة البطاقات

# 038 amendment 2026-12-22: cancelling a session from anywhere (FR-047 to FR-062).
presence-reason-session-cancelled = أُلغيت الحصة
session-cancel-reason-teacher = ألغاها المعلّم.
session-cancel-action = إلغاء الحصة
session-cancel-lead = تُلغى هذه الحصة وحدها ولا يتغيّر الجدول الأسبوعي. لا يُحفظ شيء قبل التأكيد.
session-cancel-why = سبب الإلغاء
session-cancel-why-optional = سبب الإلغاء (اختياري)
session-cancel-why-teacher-absence = غياب المعلّم
session-cancel-why-school = ظرف في المدرسة
session-cancel-why-few = عدد التلاميذ غير كافٍ
session-cancel-why-other = سبب آخر
session-cancel-why-text = اكتب السبب
session-cancel-why-hint = لا تكتب تفاصيل صحية أو طبية. تقرؤه الإدارة والمعلّم.
session-cancel-notify = أبلِغ أولياء التلاميذ بالإلغاء
session-cancel-notify-count =
    { $count ->
        [zero] لا يوجد ولي مرتبط بتلاميذ هذه المجموعة.
        [one] يصل الإشعار إلى ولي واحد.
        [two] يصل الإشعار إلى وليّين.
        [few] يصل الإشعار إلى { $count } أولياء.
        [many] يصل الإشعار إلى { $count } وليًّا.
       *[other] يصل الإشعار إلى { $count } ولي.
    }
session-cancel-notify-once = من يصله طلب الحضور لا يصله هذا الإشعار.
session-cancel-extra-note = يصل إشعار الإلغاء تلقائيًا إلى من أُبلغوا بهذه الحصة الإضافية.
session-cancel-ended-note = انتهى وقت الحصة، فلا يُرسل شيء إلى الأولياء.
session-cancel-office-alert = قد يكون بعض التلاميذ في المدرسة الآن. ستُنبَّه الإدارة فورًا لتطلب حضور الأولياء.
session-cancel-office-told = تُبلَّغ الإدارة بالإلغاء.
session-cancel-confirm = تأكيد إلغاء الحصة
session-cancel-open = فتح الحصة
session-cancel-reason-required = اختر سبب الإلغاء.
session-cancel-reason-text = اكتب السبب في 3 إلى 280 حرفًا.
session-cancel-refused-forbidden = لا يمكنك إلغاء هذه الحصة. يلغي المعلّم حصصه هو فقط، وتلغي الإدارة أي حصة.
session-cancel-refused-call = الإدارة وحدها تطلب حضور الأولياء.
session-cancel-refused-cancelled = هذه الحصة ملغاة من قبل.
session-cancel-refused-marks = لا يمكن إلغاء الحصة لأن في سجلها علامات حضور.
session-cancel-refused-started = بدأت الحصة. اتصل بالإدارة.
session-cancel-refused-closed = لا يمكن تغيير هذه الحصة.
session-cancel-refused-changed = تغيّرت هذه الحصة بعد فتح الصفحة. راجع التفاصيل ثم أكّد من جديد.
session-cancel-done = أُلغيت الحصة.
session-cancel-record-absence = تسجيل غياب المعلّم
session-cancel-call = اطلب حضور الأولياء
session-cancel-call-lead = يصل طلب الحضور إلى أولياء التلاميذ القاصرين في هذه المجموعة لاستلام أبنائهم.
session-cancel-call-send = إرسال الطلب
session-cancel-call-none = لا يوجد تلميذ يحتاج إلى طلب حضور.
session-cancel-call-closed = لا يمكن طلب حضور الأولياء لهذه الحصة الآن.
session-restore-action = إعادة الحصة
session-restore-body = تعود الحصة إلى موعدها، ويُبلَّغ المعلّم وكل من وصله إشعار الإلغاء.
session-restore-open-request = طلب حضور الأولياء لا يزال مفتوحًا. ألغِه إن لم يعد لازمًا.
session-restore-done = عادت الحصة إلى موعدها.
session-restore-clash = لا يمكن إعادة الحصة: القاعة أو المعلّم أو المجموعة مشغول في هذا الوقت.
session-cancel-slot-title = إلغاء حصة من الجدول الأسبوعي
session-cancel-slot-lead = اختر تاريخ الحصة التي تُلغى. تبقى الحصة الأسبوعية كما هي في بقية الأسابيع.
session-cancel-slot-none = لا توجد حصة قادمة لهذا الموعد.
session-cancel-slot-continue = متابعة
session-cancel-notice-title = أُلغيت حصة «{ $group }»
session-cancel-notice-body = أُلغيت حصة يوم { $day } { $date } من { $start } إلى { $to }.
session-cancel-notice-week = تجد بقية الحصص في جدول الأسبوع.
session-cancel-notice-restored-title = تُعقد حصة «{ $group }» في موعدها
session-cancel-notice-restored-body = تُعقد حصة يوم { $day } { $date } من { $start } إلى { $to } في موعدها بعد إشعار إلغائها.
session-cancel-card-word = حصة ملغاة
session-cancel-card-status = ألغاها { $teacher } · { $reason }
session-cancel-card-view = عرض الحصة
session-restore-open-request-action = فتح الطلب

## One data view for every list (046)
dv-views = العرض
dv-all = الكل
dv-filter = تصفية
dv-apply = عرض النتائج
dv-clear = مسح التصفية
dv-remove = إزالة
dv-print = طباعة
dv-print-selected = طباعة المحدّد
dv-sort-asc = رتّب تصاعديًا
dv-sort-desc = رتّب تنازليًا
dv-sort-off = عُد إلى الترتيب المعتاد
dv-columns = اختيار الأعمدة
dv-columns-recommended = مقترح
dv-columns-sample = معاينة
dv-columns-save = حفظ
dv-columns-reset = استعادة المقترح
dv-print-title = عنوان المستند
dv-select = تحديد
dv-select-loaded = تحديد كل الصفوف المعروضة
dv-selected = المحدّد:
dv-select-all = تحديد الكل
dv-unselect = إلغاء التحديد
dv-actions = الإجراءات
dv-more-actions = إجراءات أخرى
dv-more = عرض المزيد
dv-count = { $loaded } من { $total }
dv-failed = تعذّر تحميل القائمة.
dv-retry = أعد المحاولة
dv-empty-filter = لا نتائج بهذه التصفية
dv-empty-filter-hint = جرّب كلمة أخرى أو امسح التصفية.
dv-chip-search = بحث: { $q }
dv-chip-order = الترتيب: { $column }
dv-chip-order-desc = الترتيب: { $column } (تنازلي)
dv-chip-count = العدد: { $count }
dv-chip-selected = المحدّد فقط
tuition-instalments-empty = لا أقساط.
tuition-open-charge = فتح المستحق
dv-view-with-balance = برصيد مستحق
dv-view-outstanding = غير المسدَّد
dv-total = المجموع
students-view-archived = مؤرشفون
students-col-group = المجموعة
students-col-guardian = وليّ الأمر
students-col-missing = الناقص
students-filter-guardian-none = بلا وليّ أمر
students-filter-guardian-unverified = وليّ أمر غير متحقق منه
students-action-presence = طلب حضور وليّ الأمر
students-action-message = مراسلة وليّ الأمر
students-action-call = اتصال بوليّ الأمر
outstanding-view-unreminded = لم يُذكَّر معلّموها
outstanding-search = المجموعة أو المعلّم
outstanding-open-register = فتح السجل
outstanding-open-teacher = صفحة المعلّم
outstanding-bulk-reminded = أُرسل التذكير: { $count }
contact-view-to-call = للاتصال
contact-col-followup = المتابعة
contact-absent-search = الطالب أو المجموعة
cover-view-to-decide = تنتظر القرار
cover-view-decided = تم القرار
cover-search = ابحث عن مجموعة أو أستاذ
absence-view-past = السابقة
absence-search = ابحث عن أستاذ
absence-action-open = افتح الغياب
presence-view-no-answer = دون رد
presence-view-answered = تم الرد
presence-view-coming = قادمون
presence-search = ابحث عن تلميذ أو ولي
presence-remind = تذكير
presence-open = افتح الطلب
presence-manage-guardians = إدارة أولياء الأمور
inbox-drafts-col-text = الإعلان
inbox-drafts-search = ابحث في المسودات
inbox-drafts-open = افتح المسودة
inbox-drafts-publish = نشر
inbox-drafts-confirm-title = نشر هذه المسودات؟
inbox-drafts-not-ready = افتح هذه المسودة لإتمامها
inbox-drafts-sent = تم نشر { $sent } من { $total }
inbox-drafts-audience-all-guardians = كل الأولياء
inbox-drafts-audience-all-staff = كل الموظفين
inbox-drafts-audience-teachers-only = المعلمون فقط
inbox-drafts-audience-selected-staff = موظفون محددون
inbox-drafts-audience-groups = لم تُختر مجموعة
inbox-drafts-audience-pupils = تلاميذ محددون
tuition-view-month = مستحقة هذا الشهر
tuition-col-due = تاريخ الاستحقاق
suggestions-search = ابحث في الاقتراحات
suggestions-open-one = افتح الاقتراح
import-filter-ready = جاهزة
dv-nothing-selected = لم يُحدَّد أي سطر، فلم يُنفَّذ شيء.

## 046 directories-school
staff-view-current = الحاليون
staff-view-ending = عقود تنتهي قريبًا
staff-view-ended = انتهت
staff-action-timetable = الجدول الأسبوعي
staff-empty = لا أحد في هذه القائمة
guardians-view-all = الكل
guardians-view-unverified = رقم غير مؤكَّد
guardians-col-children = الأبناء
guardians-col-identity = الهوية
guardians-col-number = الهاتف
guardians-col-phone-verification = تأكيد الرقم
guardians-action-verify = تأكيد الرقم
people-view-all = الجميع
people-view-without-email = بلا بريد
people-view-address-unset = بلا صيغة مخاطبة
people-view-invited = مدعوّون
groups-view-active = النشطة
groups-action-archive = أرشفة المجموعة
inventory-action-edit = تعديل
groups-roster-view-current = الحاليون
groups-roster-view-upcoming = المنتظرون
groups-roster-view-ended = المغادرون
register-view-all = الكل
register-view-absent = الغائبون
register-view-late = المتأخرون

# 046 settings lists
calendar-room-in-use = مستعملة
calendar-room-archive-title = أرشفة القاعة
calendar-room-archive-body = لن تُعرض القاعة للحصص الجديدة، وتحتفظ الحصص السابقة بها.
calendar-room-archive-used = { $count } من الحصص القادمة تُعقد في هذه القاعة وتبقى فيها حتى تُغيَّر. لن تُعرض القاعة للحصص الجديدة.
extra-types-empty = لا توجد أنواع بعد.
grant-reason-role-default = من صلاحيات الدور
grant-col-granted = مُنحت
grant-details = التفاصيل
support-col-from = من
support-col-until = إلى

## 046 day lists
sessions-view-late = سجلها متأخر
sessions-view-no-teacher = بلا معلّم
sessions-view-cancelled = ملغاة
sessions-action-group-week = جدول الأسبوع
sessions-filter-date = التاريخ
sessions-field-to = إلى
extra-view-upcoming = القادمة
extra-view-past = السابقة
extra-filter-by = أضافها

# 047 school activities
activities-title = الأنشطة
activities-new = نشاط جديد
activities-edit = تعديل النشاط
activities-open = فتح النشاط
activities-empty = لا توجد أنشطة هنا.
activities-search = اسم النشاط أو المكان
activities-view-upcoming = القادمة
activities-view-drafts = المسوّدات
activities-view-past = المنتهية
activities-view-all = الكل
activities-col-activity = النشاط
activities-col-students = الطلاب
activities-col-confirmed = أكّدوا الحضور
activities-col-state = الحالة
activities-col-group = المجموعة
activities-col-guardian = وليّ الأمر
activities-col-answer = الردّ
activities-col-departure = الانطلاق
activities-col-return = العودة
activities-col-phones = هاتف وليّ الأمر
activities-col-kind = الصفة
activities-confirmed-of = { $agreed } من { $total }
activities-not-asked = لم يُطلب
activities-state-draft = مسوّدة
activities-state-published = منشور
activities-state-waiting = بانتظار الردود
activities-state-past = منتهٍ
activities-state-cancelled = ملغى
activities-name = اسم النشاط
activities-place = المكان
activities-day = التاريخ
activities-time = الوقت
activities-starts = من
activities-ends = إلى
activities-description = وصف للأسر
activities-bring = ما يحضره الطالب
activities-consent = موافقة أولياء الأمور
activities-consent-required = الحضور يتطلّب موافقة وليّ الأمر
activities-consent-help = يُنصح به عند الخروج من المدرسة. بلا ردّ يعني عدم المشاركة.
activities-reply-by = آخر أجل للردّ
activities-reply-before = مطلوبة، قبل { $day }
activities-section-details = التفاصيل
activities-section-students = الطلاب المدعوون
activities-section-supervisors = المشرفون
activities-section-replies = ردّ أولياء الأمور
activities-classes = المجموعات
activities-single-students = اختيار طلاب بأعيانهم
activities-add-supervisors = اختيار المشرفين
activities-search-students = ابحث عن طالب بالاسم
activities-search-supervisors = ابحث بالاسم
activities-save-draft = حفظ مسوّدة
activities-publish = نشر النشاط
activities-save = حفظ
activities-discard = حذف المسوّدة
activities-discard-effect = تختفي المسوّدة من القوائم ويبقى سجلّها. لم يُرسل شيء لأحد.
activities-draft-banner = هذه مسوّدة. تراها الإدارة، ولم يُبلَّغ أحد بعد.
activities-notice-saved = حُفظت المسوّدة.
activities-notice-published = نُشر النشاط. لم يُرسل شيء للأسر.
activities-notice-discarded = حُذفت المسوّدة.
activities-notice-answered = سُجّل الردّ.
activities-tab-students = الطلاب
activities-tab-supervisors = المشرفون
activities-tab-conversation = المحادثة
activities-next-title = الخطوات التالية
activities-next-invite = دعوة أولياء أمور التلاميذ: { $count }
activities-next-ask = إشعار المشرفين: { $count }
activities-next-without-app = بدون التطبيق: { $count }. تُسجّل الإدارة ردّهم.
activities-next-group-supervisors = إنشاء مجموعة المشرفين
activities-next-group-families = إنشاء مجموعة أسر المشاركين
activities-next-group-families-help = لا يرى وليّ الأمر اسم وليّ أمر آخر.
activities-next-send = إرسال
activities-next-later = لاحقًا
activities-next-nothing = لا توجد خطوة متبقية.
activities-notice-sent = تمّ.
activities-group-supervisors = مجموعة المشرفين
activities-group-families = مجموعة أسر المشاركين
activities-group-supervisors-name = مشرفو: { $name }
activities-group-families-name = أسر: { $name }
activities-group-members = الأعضاء: { $count }
activities-group-open = فتح المحادثة
activities-group-none = لا توجد محادثة لهذا النشاط.
activities-group-chat-off = المحادثات الجماعية متوقفة في هذه المدرسة.
activities-tab-details = التفاصيل
activities-answer-agreed = وافق
activities-answer-declined = اعتذر
activities-answer-none = بلا ردّ
activities-answer-agree = يشارك
activities-answer-decline = لا يشارك
activities-no-students = لا يوجد طلاب.
activities-no-guardian = لا وليّ أمر موثّق
activities-adult = طالب راشد
activities-call = اتصال بـ { $name }
activities-record = تسجيل ردّ
activities-record-agree = سجّل موافقة
activities-record-decline = سجّل رفضًا
activities-current-answer = الردّ الحالي
activities-channel = وصل الردّ عبر
activities-channel-phone = الهاتف
activities-channel-desk = الحضور إلى المدرسة
activities-channel-app = التطبيق
activities-note = ملاحظة
activities-note-help = تراها الإدارة والمشرفون من الموظفين. لا تُطبع.
activities-kind-teacher = معلّم
activities-kind-staff = موظّف
activities-kind-guardian = وليّ أمر
activities-reply-accepted = أكّد
activities-reply-declined = اعتذر
activities-reply-none = لم يؤكّد
activities-clash = لديه حصص في هذا الوقت:
activities-clash-banner = بعض المشرفين لديهم حصص في وقت النشاط. لا يتغيّر شيء في الجدول تلقائيا.
activities-clash-action = تنظيم التعويض
activities-no-supervisors = لم يُعيَّن مشرفون.
activities-print = طباعة القائمة
activities-print-title = قائمة النشاط
activities-print-who = من يظهر في القائمة
activities-print-participants = المشاركون
activities-print-invited = كل المدعوين
activities-print-phones = إضافة أرقام أولياء الأمور
activities-print-supervisors = المشرفون المؤكّدون
activities-error-check = راجع الحقول المشار إليها.
activities-leave-title = هل تريد تجاهل ما كتبته؟
activities-leave-discard = تجاهل
activities-leave-keep = متابعة الكتابة
activities-error-name = اكتب اسما للنشاط، 120 حرفا على الأكثر.
activities-error-place = اكتب المكان، 120 حرفا على الأكثر.
activities-error-description = الوصف أطول من 2000 حرف.
activities-error-bring = هذا النص أطول من 280 حرفا.
activities-error-day = اختر تاريخا من اليوم فصاعدا.
activities-error-time = اكتب وقتا صحيحا.
activities-error-ends = النهاية يجب أن تكون بعد البداية.
activities-error-reply-by = حدّد أجلا للردّ لا يتجاوز يوم النشاط.
activities-error-note = الملاحظة أطول من 280 حرفا.
activities-error-students = اختر طالبا واحدا على الأقل.
activities-error-supervisor = أحد المشرفين لم يعد معلّما ولا موظفا ولا وليّ أمر موثّقا.
activities-error-guardian = اختر وليّ أمر من أولياء أمور هذا الطالب.
activities-error-answer = اختر الردّ.
activities-error-channel = اختر كيف وصل الردّ.
activities-invitation-title = دعوة: { $name }
activities-invitation-place = المكان: { $place }
activities-invitation-bring = يحضر: { $bring }
activities-invitation-reply-before = يرجى الردّ قبل { $day }.
activities-invite = دعوة أولياء الأمور
activities-remind = تذكير من لم يردّ
activities-remind-effect = يُرسل تذكير إلى أولياء من لم يردّ. عدد الطلاب: {$count}.
activities-print-with-phones = طباعة مع أرقام الأولياء
activities-remind-one = تذكير وليّ الأمر
activities-notice-invited = أُرسلت الدعوة. عدد الطلاب: { $count }.
activities-notice-reminded = أُرسل التذكير. عدد الطلاب: { $count }.
activities-family-title = الأنشطة
activities-family-question = هل توافق على مشاركة { $name }؟
activities-family-agree = أوافق على المشاركة
activities-family-decline = لا أوافق
activities-family-agreed = تمّت الموافقة على المشاركة
activities-family-declined = بلا مشاركة
activities-family-waiting = بانتظار ردّكم
activities-family-deadline = الردّ قبل { $day }. يمكنك تغييره حتى ذلك اليوم.
activities-family-open-until = يمكنك تغيير الردّ إلى أن يبدأ النشاط.
activities-family-closed = انتهى أجل الردّ. للتغيير اتصلوا بالمدرسة.
activities-family-information = للعلم فقط، لا يُطلب ردّ.
activities-family-note = ملاحظة للمدرسة (اختياري)
activities-family-change = تغيير الردّ
activities-family-answered = سُجّل ردّك.
activities-family-open = عرض النشاط
activities-family-child = الطالب
activities-ask = إشعار المشرفين
activities-notice-asked = أُشعر المشرفون. العدد: { $count }.
activities-reply-not-asked = لم يُشعَر
activities-reply-record-accept = سجّل التأكيد
activities-reply-record-decline = سجّل الاعتذار
activities-duty-title = إشراف: { $name }
activities-duty-section = الإشراف على الأنشطة
activities-duty-accept = أقبل الإشراف
activities-duty-decline = أعتذر
activities-duty-accepted = أكّدت إشرافك
activities-duty-declined = اعتذرت عن الإشراف
activities-duty-waiting = بانتظار ردّك
activities-duty-replied = حُفظ ردّك.
activities-register-mark = في نشاط
activities-duty-after = تظهر قائمة الطلاب بعد تأكيد إشرافك.
activities-cancel = إلغاء النشاط
activities-cancel-effect = يُبلَّغ كل من دُعي أو طُلب منه الإشراف، ولا يمكن التراجع.
activities-cancel-reason = سبب الإلغاء
activities-cancelled-banner = أُلغي النشاط: { $reason }
activities-error-reason = اكتب سبب الإلغاء (280 حرفا على الأكثر).
activities-save-changes = حفظ التغييرات
activities-edit-published-help = تغيير اليوم أو التوقيت يطلب من الأسر والمشرفين الردّ من جديد.
activities-notice-changed = حُفظت التغييرات.
activities-notice-reasked = حُفظت التغييرات وأُعيدت الدعوة. عدد الطلاب: { $count }.
activities-notice-cancelled = أُلغي النشاط.

## Navigation: places, tabs and administration rows (051)
place-today = اليوم
place-absent = الغائبون
place-cover = الغيابات والتعويض
place-cover-decide = تحتاج قرارًا
place-cover-absences = الغيابات
place-release = الإتاحة للأسر
place-versions = النسخ والمسوّدات
place-settings = الهوية والإعدادات
place-people = الأشخاص والدعوات
place-inbox-settings = إعدادات الرسائل
place-group-year = السنة الدراسية
place-group-accounts = الحسابات والصلاحيات
place-group-rules = قواعد العمل
place-settings-hint = الاسم والشعار والألوان
place-campuses-hint = المباني والعناوين
place-inventory-hint = الأثاث والأجهزة والكتب
place-people-hint = من يدخل إلى المنصّة وبأي دور
place-grants-hint = الأرقام والرسوم والرواتب
place-attendance-hint = المهل والتذكير وأنواع الحصص الإضافية
place-group-roster = الطلاب
place-group-progress = متابعة الحفظ
place-waiting = بانتظارك
spotlight-alias-page-absent = الغائبون غياب التلاميذ
spotlight-alias-page-cover = تعويض غياب المعلمين غياب الموظفين
spotlight-alias-page-release = إصدار الحضور للأسر
spotlight-alias-page-activities = رحلة نشاط
spotlight-alias-page-closures = التقويم والبنية عطلة إغلاق
spotlight-alias-page-changes = مسودات للنشر سجل النشر نسخ
spotlight-alias-page-guardians = ولي أمر أولياء
spotlight-alias-page-presence = طلب حضور الولي
spotlight-alias-page-tuition-reconciliation = صندوق مطابقة
spotlight-alias-page-tuition-schedules = رسوم شهرية
spotlight-alias-page-campuses = فرع
spotlight-alias-page-years = التقويم والبنية السنة الفصل
spotlight-alias-page-programmes = التقويم والبنية برنامج
spotlight-alias-page-rooms = التقويم والبنية قاعة
spotlight-alias-page-grants = صلاحيات
spotlight-alias-page-support = دعم
spotlight-alias-page-audit = تدقيق
spotlight-alias-page-attendance-settings = إعدادات الحضور
spotlight-alias-page-progress-settings = خصم الغياب
spotlight-alias-page-tuition-settings = إعدادات الرسوم
spotlight-alias-page-inbox-settings = إعدادات الرسائل
spotlight-alias-page-registers = سجلاتي
spotlight-alias-page-my-absences = غياباتي
spotlight-alias-page-attendance = الحضور
sessions-filter-from = من
sessions-filter-to = إلى
sessions-empty = لا توجد حصص في هذه الأيام.
## 050: notification lines (specs/050-email-notifications/contracts/content.md)
notify-urgent-request = طلب عاجل: نرجو حضوركم للمدرسة من أجل { $child }
notify-urgent-request-reminded = تذكير عاجل: ما زلنا ننتظر حضوركم من أجل { $child }
notify-urgent-cancelled = أُلغي طلب الحضور الخاص ب{ $child }، لا حاجة للمجيء
notify-urgent-notice = إعلان ضروري: { $name }. يُرجى تأكيد الاطلاع
notify-urgent-notice-corrected = تصحيح إعلان ضروري: { $name }. يُرجى تأكيد الاطلاع من جديد
notify-urgent-notice-reminded = تذكير: لم تؤكّدوا بعد الاطلاع على «{ $name }»
notify-urgent-notice-untitled = إعلان ضروري من الإدارة. يُرجى تأكيد الاطلاع
notify-urgent-notice-corrected-untitled = تصحيح إعلان ضروري من الإدارة. يُرجى تأكيد الاطلاع من جديد
notify-urgent-notice-reminded-untitled = تذكير: لم تؤكّدوا بعد الاطلاع على إعلان ضروري من الإدارة
notify-activity-change-changed = تغيّر موعد «{ $name }» إلى { $date }
notify-activity-change-cancelled = أُلغي نشاط «{ $name }» المقرّر { $date }
notify-notice = إعلان جديد: { $name }
notify-notice-corrected = تصحيح إعلان: { $name }
notify-notice-reminded = تذكير بإعلان: { $name }
notify-notice-untitled = إعلان جديد من الإدارة
notify-notice-corrected-untitled = تصحيح إعلان من الإدارة
notify-notice-reminded-untitled = تذكير بإعلان من الإدارة
notify-request = المدرسة تطلب حضوركم هذا الأسبوع بخصوص { $child }
notify-request-reminded = تذكير: المدرسة تطلب حضوركم بخصوص { $child } قبل { $date }
notify-extra-family = حصة إضافية ل{ $child }: { $date } على { $time }
notify-extra-family-changed = تغيّر موعد الحصة الإضافية ل{ $child }: { $date } على { $time }
notify-extra-family-cancelled = أُلغيت الحصة الإضافية ل{ $child } يوم { $date }
notify-session-family-cancelled = أُلغيت حصة { $child } { $date } على { $time }
notify-session-family-restored = عادت حصة { $child } { $date } على { $time } إلى موعدها
notify-invitation = دعوة ل{ $child }: «{ $name }» { $date }
notify-invitation-reminded = تذكير: بانتظار ردّكم على دعوة «{ $name }»
notify-supervisor = طُلب منكم المرافقة في «{ $name }»
notify-supervisor-changed = تغيّر موعد «{ $name }» الذي ترافقون فيه إلى { $date }
notify-supervisor-cancelled = أُلغي نشاط «{ $name }» الذي كنتم سترافقون فيه
notify-attendance = سُجّل تأخّر { $child } عن حصة اليوم
notify-attendance-absent = سُجّل غياب { $child } عن حصة اليوم
notify-arrival =
    { $gender ->
        [female] وصلت { $child } إلى المدرسة على { $time }
       *[male] وصل { $child } إلى المدرسة على { $time }
    }
notify-progress = تحديث جديد في متابعة { $child }: حفظ ومراجعة
notify-note = ملاحظة جديدة من { $teacher } حول { $child }
notify-note-corrected = تصحيح ملاحظة { $teacher } حول { $child }. يُرجى تأكيد الاطلاع
notify-note-reminded = تذكير: لم تؤكّدوا بعد الاطلاع على ملاحظة حول { $child }
notify-note-answer =
    { $gender ->
        [female] ردّت { $teacher } على رسالتكم حول { $child }
       *[male] ردّ { $teacher } على رسالتكم حول { $child }
    }
notify-thread-office = ردّ جديد من الإدارة على «{ $name }»
notify-thread-guardian = ردّ جديد من وليّ أمر على «{ $name }»
notify-thread-office-untitled = ردّ جديد من الإدارة في الرسائل الخاصة
notify-thread-guardian-untitled = ردّ جديد من وليّ أمر في الرسائل الخاصة
notify-conversation = رسالة جديدة في محادثة «{ $name }»
notify-decision-adopted = صدر قرار بخصوص اقتراحكم: اعتُمد
notify-decision-deferred = صدر قرار بخصوص اقتراحكم: أُجّل
notify-cover = تعويض: حصة { $name } { $date } { $time }
notify-cover-changed = تغيّر التعويض: حصة { $name } { $date } { $time }
notify-cover-cancelled = أُلغي التعويض: حصة { $name } { $date } { $time }
notify-absence = تم تأكيد غيابكم يوم { $date }
notify-absence-withdrawn = سُحب غيابكم المسجّل يوم { $date }
notify-office-session-cancelled = ألغت الإدارة حصتكم مع { $name } { $date } { $time }
notify-office-session-changed = غيّرت الإدارة حصتكم مع { $name } { $date } { $time }
notify-office-session-restored = أعادت الإدارة حصتكم مع { $name } { $date } { $time }
notify-register = تذكير: سجل حضور { $name } لم يُملأ بعد
notify-extra-teacher = أضافت الإدارة حصة إضافية لكم: { $date } { $time }
notify-extra-teacher-changed = غيّرت الإدارة حصتكم الإضافية: { $date } { $time }
notify-extra-teacher-cancelled = ألغت الإدارة حصتكم الإضافية يوم { $date }
notify-note-reply = ردّ وليّ أمر { $child } على ملاحظتكم
notify-note-reply-direction = ردّت الإدارة على ملاحظتكم حول { $child }
notify-urgent-staff-notice = إعلان ضروري للطاقم: { $name }
notify-urgent-staff-notice-untitled = إعلان ضروري للطاقم من الإدارة
notify-staff-notice = إعلان جديد للطاقم: { $name }
notify-staff-notice-untitled = إعلان جديد للطاقم من الإدارة
notify-absence-reported =
    غياب { $teacher } يوم { $date }: { $count ->
        [zero] لا حصص تحتاج تعويضًا
        [one] حصة واحدة تحتاج تعويضًا
        [two] حصتان تحتاجان تعويضًا
        [few] { $count } حصص تحتاج تعويضًا
        [many] { $count } حصة تحتاج تعويضًا
       *[other] { $count } حصة تحتاج تعويضًا
    }
notify-teacher-cancel =
    { $gender ->
        [female] ألغت { $teacher } حصة { $name } { $date } { $time }
       *[male] ألغى { $teacher } حصة { $name } { $date } { $time }
    }
notify-escalation = لا ردّ على طلب الحضور العاجل الخاص ب{ $child }: يلزم الاتصال
notify-escalation-call = وليّ أمر { $child } يطلب الاتصال به بخصوص طلب الحضور العاجل
notify-extra-direction =
    { $gender ->
        [female] أضافت { $teacher } حصة إضافية: { $date } { $time }
       *[male] أضاف { $teacher } حصة إضافية: { $date } { $time }
    }
notify-extra-direction-changed =
    { $gender ->
        [female] غيّرت { $teacher } الحصة الإضافية: { $date } { $time }
       *[male] غيّر { $teacher } الحصة الإضافية: { $date } { $time }
    }
notify-extra-direction-cancelled =
    { $gender ->
        [female] ألغت { $teacher } الحصة الإضافية يوم { $date }
       *[male] ألغى { $teacher } الحصة الإضافية يوم { $date }
    }
notify-note-direction =
    { $gender ->
        [female] أرسلت { $teacher } ملاحظة إلى الإدارة حول { $child }
       *[male] أرسل { $teacher } ملاحظة إلى الإدارة حول { $child }
    }
notify-note-direction-family = ردّ وليّ أمر على ملاحظة حول { $child }
notify-new-suggestion =
    { $count ->
        [zero] لا اقتراحات جديدة بانتظار المراجعة
        [one] اقتراح جديد بانتظار المراجعة
        [two] اقتراحان جديدان بانتظار المراجعة
        [few] { $count } اقتراحات جديدة بانتظار المراجعة
        [many] { $count } اقتراحًا جديدًا بانتظار المراجعة
       *[other] { $count } اقتراح جديد بانتظار المراجعة
    }
notify-enquiry = استفسار جديد من وليّ أمر: «{ $name }»
notify-enquiry-assigned = أُسند إليكم استفسار: «{ $name }»
notify-enquiry-untitled = استفسار جديد من وليّ أمر بانتظار الإسناد
notify-enquiry-assigned-untitled = أُسند إليكم استفسار من وليّ أمر
notify-teacher =
    { $gender ->
        [female] الأستاذة { $name }
       *[male] الأستاذ { $name }
    }
notify-today = اليوم
notify-tomorrow = غدًا
notify-comma = ،{" "}
notify-before = قبل { $date }
notify-sent-at = أُرسل { $time }
notify-session-at = حصة { $time }
notify-sessions =
    { $count ->
        [zero] لا حصص
        [one] حصة واحدة
        [two] حصتان
        [few] { $count } حصص
        [many] { $count } حصة
       *[other] { $count } حصة
    }
notify-office = الإدارة
notify-guardian = وليّ الأمر
notify-a-guardian = وليّ أمر
notify-please-acknowledge = يُرجى تأكيد الاطلاع
notify-status-late =
    { $gender ->
        [female] متأخّرة
       *[male] متأخّر
    }
notify-status-absent =
    { $gender ->
        [female] غائبة
       *[male] غائب
    }
notify-status-confirmed = مؤكَّد
notify-status-withdrawn = مسحوب
notify-label-child = التلميذ
notify-label-time = الوقت
notify-label-place = المكان
notify-label-title = العنوان
notify-label-from = من
notify-label-activity = النشاط
notify-label-was = كان
notify-label-now = صار
notify-label-group = المجموعة
notify-label-date = التاريخ
notify-label-room = القاعة
notify-label-status = الحالة
notify-label-news = الجديد
notify-label-teacher = الأستاذ(ة)
notify-label-required = المطلوب
notify-label-conversation = المحادثة
notify-label-decision = القرار
notify-label-substitute =
    { $gender ->
        [female] المعوِّضة
       *[male] المعوِّض
    }
notify-label-absent = الغائب
notify-label-sessions = الحصص
notify-label-count = العدد
notify-decision-adopted-word = اعتُمد
notify-decision-deferred-word = أُجّل

# 049 insurance status
insurance-col = التأمين
insurance-yes = مؤمَّن
insurance-no = غير مؤمَّن
insurance-mark = تعيين كمؤمَّن
insurance-unmark = إلغاء التأمين
insurance-changed = { $count ->
    [zero] لم تتغيّر أي حالة
    [one] تغيّرت حالة شخص واحد
    [two] تغيّرت حالة شخصين
    [few] تغيّرت حالة { $count } أشخاص
    [many] تغيّرت حالة { $count } شخصًا
   *[other] تغيّرت حالة { $count } شخصًا
}
audit-action-insurance-set = تعديل حالة التأمين
school-line-week = الأسبوع والأنشطة والعطل
school-line-students = أولياء الأمور، السلوك، طلبات الحضور
school-line-students-admin = أولياء الأمور، طلبات الحضور
school-line-groups = القوائم وجدول كل مجموعة
school-line-staff = المجموعات وأوقات الفراغ والعقود
school-line-paper = طباعة أوراق المعلّمين وإدخالها
school-line-employees = الإدارة والخدمات
school-line-tuition = الرسوم والدفعات
school-line-admin = السنة والقاعات والصلاحيات والجرد

# 050 email channel
notification-category-col = الفئة
notification-channel-push = إشعار
notification-channel-email = بريد
notification-email-address = يصل البريد إلى { $email }
notification-email-unavailable = أضف بريدًا إلكترونيًا موثّقًا لحسابك لتصلك الرسائل على البريد.
notify-email-open = فتح في منبتنا
notify-email-reason = وصلك هذا البريد لأنك فعّلت البريد لفئة «{ $category }».
notify-email-preferences = تفضيلات التنبيهات
notify-email-powered = بدعم من منبتنا

# 052 · Voice lessons
voice-title = الحصص الصوتية
voice-start = تشغيل الصوت
voice-open = صوت مباشر
voice-open-lesson = فتح الحصّة
voice-ended = انتهت الحصّة
voice-ended-hint = أُغلق الاتصال للجميع.
voice-empty-group = لا طلاب في هذه المجموعة الآن.
voice-pupils = الطلاب
voice-no-pupils = لا أحد في الحصّة الآن.
voice-audience = من سيحضر الحصّة؟
voice-whole = المجموعة كاملة
voice-selected = طلاب أختارهم
voice-search = ابحث عن طالب
voice-no-match = لا يوجد طالب بهذا الاسم.
voice-invited-count = عدد المدعوّين
voice-audience-hint = يصل التنبيه إلى الطلاب المدعوّين وأولياء أمورهم.
voice-policy-title = إعدادات الحصص الصوتية
voice-policy-hint = عند التفعيل، يمكن للمعلّمين بدء حصص صوتية لمجموعاتهم. يؤدي إيقاف الميزة إلى إنهاء الحصص الجارية.
voice-policy-enabled = تفعيل الحصص الصوتية
voice-demo = محاكاة
voice-demo-hint = تجريبي فقط. لن يُفتح الميكروفون ولن يُرسل صوت.
voice-teacher = المعلّم
voice-child = الطالب
voice-deadline = نهاية الحصّة
voice-join-hint = تدخل للاستماع. يسمع المشاركون صوتك فقط بعد إذن المعلّم وتشغيل الميكروفون.
voice-join = الانضمام للاستماع
voice-live-now = صوت مباشر
voice-takeover-hint = أنت منضمّ من جهاز آخر. المتابعة هنا تغلق الاتصال السابق.
voice-takeover = المتابعة على هذا الجهاز
voice-speaking = يتحدّث الآن
voice-granted = أُتيح لك الكلام
voice-hand-pending = طلب الكلام
voice-muted = الميكروفون مغلق
voice-raise = رفع اليد
voice-lower = خفض اليد
voice-accept = بدء الكلام
voice-stop-speaking = التوقّف عن الكلام
voice-offer = إتاحة الكلام
voice-end-turn = إنهاء الدور
voice-leave = مغادرة
voice-end = إيقاف الحصّة
voice-end-question = إيقاف الحصّة؟
voice-end-hint = سيتوقّف البث الصوتي للجميع. ستبقى الحصّة في الجدول ولن يتغيّر سجلّ الحضور.
voice-refresh = تحديث الحصّة
voice-error-roster = تغيّرت قائمة الطلاب. راجع اختيارك وحاول مجددًا.
voice-error-selection = اختر طالبًا واحدًا على الأقل من المجموعة.
voice-error-limit = بلغت الحدّ المؤقّت لبدء الحصص التجريبية. حاول مجددًا بعد قليل.
voice-error-conflict = تغيّرت الحصّة منذ فتح هذه الصفحة. حدّثها وحاول مجددًا.
voice-error-unavailable = الحصّة غير متاحة الآن.
notification-category-voice-lessons = الحصص الصوتية
notification-category-tuition = الرسوم والمدفوعات
notification-channel-cover = الغياب والجدول
notification-channel-messages = الرسائل والملاحظات
notification-channel-updates = تحديثات المدرسة
notify-presence-answered = أجاب وليّ أمر { $child } على طلب الحضور العاجل
notify-activity-reply =
    { $count ->
        [zero] لا ردود جديدة على نشاط «{ $name }»
        [one] ردّ جديد على نشاط «{ $name }»
        [two] ردّان جديدان على نشاط «{ $name }»
        [few] { $count } ردود جديدة على نشاط «{ $name }»
        [many] { $count } ردًّا جديدًا على نشاط «{ $name }»
       *[other] { $count } ردّ جديد على نشاط «{ $name }»
    }
notify-tuition-payment = سُجّلت دفعة جديدة في حسابكم. يمكنكم الاطلاع على الكشف والوصل.
voice-alert-started = بدأت حصّة { $child } الصوتية مع { $teacher }، في مجموعة { $group }.
voice-alert-open = فتح الدعوة
voice-mute = كتم الميكروفون
voice-unmute = تشغيل الميكروفون
voice-preparing = جارٍ تجهيز الغرفة
voice-web-needs-script = فعّل جافاسكريبت في المتصفّح للانضمام إلى الحصّة الصوتية.
voice-reconnect = إعادة الانضمام
voice-connecting = جارٍ الاتصال بالحصّة…
voice-connected = تمّ الاتصال بالحصّة
voice-interrupted = انقطع الاتصال. أعد الانضمام للمتابعة.
voice-away-warning = عُد إلى الحصّة خلال دقيقتين كي لا تغادرها.
voice-away-expired = غادرت الحصّة بعد غياب طويل. انضمّ مجدداً للمتابعة.
voice-mic-denied = الميكروفون غير متاح. يمكنك مواصلة الاستماع.
voice-play-audio = تشغيل الصوت
voice-pupil-actions = إجراءات الطالب
voice-remove-pupil = إخراج من الحصّة
voice-restart = إعادة تشغيل الصوت
voice-participants = المشاركون · { $count }
voice-requests = طلبات الكلام · { $count }
voice-you = (أنت)
voice-other-pupil = تلميذ آخر
voice-hand-order = رفع اليد · { $order }
voice-waiting-mic = بانتظار فتح الميكروفون
voice-mic-on = الميكروفون مفتوح
voice-absent = لم ينضمّ
voice-cancel-offer = إلغاء الإذن
voice-decline = رفض

## 053 operator access
support-level-read = قراءة فقط
support-level-act = يمكنه التصرّف
support-bar-label = دخول دعم منبتنا
support-bar-as = أنت تتصرّف باسم { $name } · { $level } · منذ { $since }
support-bar-support = أنت داخل بصفة دعم منبتنا · { $level } · منذ { $since }
support-bar-switch = تغيير الشخص
support-bar-end = إنهاء الدخول
ops-access-title = الدخول إلى المدرسة
ops-access-intro = افتح دخولاً لتدخل هذه المدرسة بصفة دعم منبتنا أو باسم أحد أعضائها.
ops-access-open = فتح الدخول
ops-access-is-open = دخولك مفتوح
ops-access-warning = يُبلَّغ مدير المدرسة والمسؤولون عن إدارتها. كل صفحة تفتحها تُسجَّل باسمك. يبقى الدخول مفتوحاً إلى أن تنهيه أنت أو المدرسة.
ops-access-level = ما يمكنك فعله
ops-access-read-hint = الاطلاع على الصفحات دون أي تغيير.
ops-access-act-hint = فعل ما يستطيع الشخص المختار فعله.
ops-access-reason = السبب
ops-access-reason-invalid = اكتب سبباً من 3 إلى 500 حرف.
ops-access-code = الرمز المرسل إلى بريدك
ops-access-code-help = اطلب رمزاً جديداً ثم اكتبه هنا.
ops-access-send-code = أرسل لي رمزاً
ops-access-code-sent = أُرسل الرمز إلى { $email }.
ops-access-code-limit = أُرسلت رموز كثيرة. استعمل أحدثها أو أعد المحاولة بعد 15 دقيقة.
ops-access-code-wrong = الرمز غير صحيح أو انتهت صلاحيته. اطلب رمزاً جديداً.
ops-access-past = دخولات سابقة
ops-access-summary = دخول مفتوح · { $level }
ops-access-as-support = الدخول بصفة دعم منبتنا
ops-access-members = أو الدخول باسم أحد الأعضاء
ops-access-search = البحث بالاسم
ops-access-role = الدور
ops-access-all-roles = كل الأدوار
ops-access-none = لا يوجد عضو مطابق.
ops-access-enter-go = دخول
ops-access-entering = جارٍ فتح المدرسة…
ops-access-member-no-account = بلا حساب
ops-access-member-invited = مدعو ولم ينضم بعد
notification-center-operator-access = دخول دعم منبتنا
email-operator-opened = فتح دعم منبتنا دخولاً إلى { $school }
email-operator-ended = انتهى دخول دعم منبتنا إلى { $school }
email-operator-who = المشغّل
email-operator-level = ما يمكنه فعله
email-operator-reason = السبب
email-operator-when = متى
email-operator-see = عرض الدخولات وإنهاؤها
demo-mailbox-kind-operator-access = دخول الدعم
support-end = إنهاء الدخول
support-end-body = ينقطع المشغّل فوراً.
support-access-ended = انتهى الدخول.
support-status-ended = منتهٍ
support-open-line = { $name } من دعم منبتنا يفتح مدرستكم الآن. السبب: { $reason }
email-operator-address = غيّر دعم منبتنا عنوان دخول في { $school }
email-operator-permissions = غيّر دعم منبتنا صلاحيات أحد المسؤولين في { $school }
email-operator-person = الشخص
problem-support-grants-removed = لم تعد المدارس تمنح دخولاً للدعم
support-col-impersonated = باسم
ops-access-app-empty = لا يوجد وصول مفتوح. افتح وصولاً من لوحة التحكم على الويب.

## 061 paper teachers
paper-title = المتابعة الورقية
paper-none-on-paper = لا يوجد معلّم يعمل على الورق.
paper-print-week = طباعة أوراق الأسبوع
paper-week-of = أسبوع يوم
paper-print = طباعة
paper-sheets = الأوراق المطبوعة
paper-sheets-empty = لم تُطبع ورقة بعد.
paper-number = الرقم
paper-teacher = المعلّم
paper-group = القسم
paper-dates = التواريخ
paper-state = الحالة
paper-state-unprinted = غير مطبوعة
paper-state-with-teacher = عند المعلّم
paper-state-not-returned = لم تُعد
paper-state-returned = أُعيدت
paper-state-entered = أُدخلت
paper-way-of-working = طريقة العمل
paper-on-paper = على الورق
paper-on-app = على التطبيق
paper-use-app = يعمل بالتطبيق
paper-use-paper = يعمل على الورق
paper-sheet = ورقة رقم
paper-sheet-recitation = ورقة الحفظ والتكرار
paper-sheet-start = ورقة البداية
paper-how-recitation = ضع علامة على الدائرة. لا تضع شيئًا لمن لم يسمّع.
paper-how-start = اختر لكل تلميذ مقدار ما يحفظه في كل مرة، ثم اكتب من أين يبدأ.
paper-col-owed = تكرار المرة السابقة
paper-col-asked = المطلوب
paper-col-all = كلّه
paper-col-half = نصفه
paper-col-passage = المقطع
paper-col-review = المراجعة
paper-col-next = يكرّر للمرة القادمة
paper-col-other = مقطع آخر
paper-col-how-much = كم يحفظ في كل مرة؟
paper-col-start = يبدأ من
paper-col-verse = الآية
paper-word-mastered = متقن
paper-word-memorized = محفوظ
paper-word-revision = يحتاج مراجعة
paper-print-memorise = أوراق الحفظ لهذه الأقسام
paper-exact-mark = أو علامة من 20
paper-keep-open = أبقِ الورقة مفتوحة: أسطر لم تعد بعد
paper-save = حفظ
paper-notice-saved = حُفظت الورقة.
paper-error-absent = غائب في ذلك اليوم، فلا تسميع.
paper-error-passage = مقطع غير موجود.
paper-error-done = التكرار أكثر من المطلوب.
paper-error-repeat = التكرار القادم يحتاج إلى مقطع، وعدد من 1 إلى 999.
paper-error-mark = العلامة من 0 إلى 20.
paper-error-unit = اختر وحدة التعلّم، وعدد الآيات إن لزم.
paper-next-pupil = التلميذ التالي
paper-previous-pupil = السابق
paper-pupil-of = التلميذ {$position} من {$total}
paper-done-count = كم كرّر؟
paper-print-slips = قسائم ملاحظة سلوك
paper-print-requests = طلب إلى الإدارة
paper-enter-form = إدخال ورقة بلا رقم
paper-form-slip = ملاحظة سلوك
paper-form-request = طلب إلى الإدارة
paper-form-teacher = المعلّم:
paper-form-date = التاريخ
paper-form-class = القسم
paper-form-what = ماذا حدث؟
paper-form-to = إلى من؟
paper-form-slip-care = لا تكتب تفاصيل صحية، ولا أسماء تلاميذ آخرين. تلميذ واحد في كل قسيمة.
paper-form-away = سأغيب
paper-form-day = يوم
paper-form-hours = الساعة
paper-form-reason = السبب (دون تفاصيل صحية)
paper-form-extra = حصة إضافية
paper-form-cancel = إلغاء حصة
paper-form-message = رسالة إلى أولياء القسم
paper-form-other = اقتراح أو طلب آخر
paper-form-continue = متابعة
paper-sheet-attendance = ورقة الحضور
paper-how-attendance = ضع علامة على الدائرة. لا تضع شيئًا للتلميذ الحاضر. بعد كل حصة، ضع العلامة في آخر سطر.
paper-pupil = التلميذ
paper-taken = سجّلتُ حضور هذه الحصة
paper-return = تُعاد إلى الإدارة في نهاية كل يوم.
paper-signature = توقيع المعلّم
paper-mark-present = حاضر
paper-mark-absent = غائب
paper-mark-late = متأخر
paper-mark-excused = بعذر
paper-review = مراجعة
paper-confirm = تأكيد وإرسال
paper-review-counts = حاضرون: { $present } · غير ذلك: { $others }
paper-review-alerts = سيُخطَر الأولياء بالغيابات.
paper-review-quiet = إدخال متأخر: لن يُخطَر الأولياء.
paper-day-sent = أُرسل حضور هذه الحصة.
paper-notice-sent = سُجّل الحضور باسم المعلّم.
paper-error-nothing = لم تُدخل أي حصة.
paper-error-not-allowed = لا يمكن إدخال هذه الحصة من هذه الورقة.
paper-error-cancelled = أُلغيت هذه الحصة.
paper-error-upcoming = لم يحن يوم هذه الحصة بعد.
paper-error-sent = حضور هذه الحصة مسجّل من قبل.
paper-error-not-taken = ضع علامة «سجّلتُ حضور هذه الحصة» كما في الورقة.
paper-error-roster = أحد التلاميذ ليس في القسم يومها.
paper-error-register = تعذّر تسجيل الحضور.
audit-action-paper-mode-set = طريقة عمل معلّم
audit-action-paper-sheets-printed = طباعة ورقة
audit-action-paper-returned = استلام ورقة
audit-action-paper-entered = إدخال ورقة
audit-action-paper-choices-changed = اختيارات ورقية
audit-field-on-paper = على الورق
audit-field-from-photo = من صورة
audit-field-labels = اختيارات التقرير الفصلي
spotlight-alias-page-sheets = أوراق المعلمين على الورق
paper-receive = استُلمت
paper-receive-selected = استلام المحددة
paper-received-many = استُلمت { $count } أوراق
paper-views-to-enter = للإدخال
paper-slip-open = قسيمة أو طلب
paper-slip-title = قسيمة أو طلب مكتوب باليد
paper-slip-what = ما المطلوب
paper-slip-opens-away = يفتح تسجيل غياب باسم المعلّم
paper-slip-opens-extra = يفتح الحصص الإضافية
paper-slip-opens-cancel = يفتح الجدول
paper-slip-opens-message = يفتح الرسائل
paper-check-in = استلام الأوراق
paper-check-in-field = رقم الورقة أو رابطها
paper-check-in-add = استلام
paper-check-in-undo = تراجع
paper-check-in-expected = لم تُعد بعد
paper-check-in-count = أُعيدت { $returned } من { $expected }
paper-warning-entered = أُدخلت هذه الورقة.
paper-warning-next-week = هذه الورقة لأسبوع قادم.
paper-warning-page-missing = تنقص صفحة من هذه الورقة.
paper-error-unknown = ورقة غير معروفة.
paper-check-in-scan = مسح ورقة
paper-kind-attendance = الحضور
paper-this-week = هذا الأسبوع
paper-next-week = الأسبوع القادم
paper-chip-left = بقي يوم { $day }
paper-chip-to-enter = بانتظار الإدخال
paper-chip-back = عادت
paper-views-waiting = لم تُدخل
paper-views-unprinted = لم تُطبع
paper-search = رقم الورقة أو المعلّم
paper-scan-hint = وجّه الكاميرا إلى بطاقة طالب أو رمز ورقة
paper-enter-day = إدخال حضور { $day }
paper-enter = إدخال
paper-scanned-back = { $name }: عادت
paper-returned-count = عادت { $returned } من { $expected }
paper-undo-last = تراجع عن الأخيرة
paper-done = تمّ
paper-review-send = مراجعة وإرسال
paper-print-title = طباعة أوراق الأسبوع
paper-week = الأسبوع
paper-teachers = المعلّمون
paper-all-teachers = الكل ({ $count })
paper-part-attendance-hint = ورقة لكل مجموعة
paper-print-pages =
    { $count ->
        [zero] طباعة
        [one] طباعة صفحة واحدة
        [two] طباعة صفحتين
        [few] طباعة { $count } صفحات
        [many] طباعة { $count } صفحة
   *[other] طباعة { $count } صفحة
    }

# 171: notices reach people, private threads read as conversations (005 FR-037 to FR-044, 054 FR-017).
inbox-audience-nobody = لا يوجد من يستلم هذا الإعلان.
inbox-excluded-unverified =
    { $count ->
        [zero] كل الأولياء مشمولون.
        [one] وليّ أمر واحد غير مشمول لأن صلته بالتلميذ لم تُوثَّق بعد.
        [two] وليّا أمر غير مشمولين لأن صلتهما بالتلميذ لم تُوثَّق بعد.
        [few] { $count } من الأولياء غير مشمولين لأن صلتهم بالتلميذ لم تُوثَّق بعد.
        [many] { $count } من الأولياء غير مشمولين لأن صلتهم بالتلميذ لم تُوثَّق بعد.
       *[other] { $count } من الأولياء غير مشمولين لأن صلتهم بالتلميذ لم تُوثَّق بعد.
    }
inbox-verify-guardians = توثيق الأولياء
inbox-choose-audience = اختر من يستلم الإعلان.
inbox-choose-one-class = اختر مجموعة واحدة على الأقل.
inbox-current-assignee = المكلّف الحالي: { $name }
inbox-thread-reassigned = أُسندت المحادثة إلى { $name }.
inbox-open-thread = فتح المحادثة
inbox-thread-kind-enquiry = استفسار
inbox-thread-kind-reply = ردّ خاص
inbox-thread-kind-contact = رسالة خاصة
inbox-thread-guardian-of = وليّ { $child }
inbox-thread-sent-office = أُرسلت إلى الإدارة
inbox-thread-sent-person = أُرسلت إلى { $name }
inbox-thread-about = بخصوص { $child }
inbox-thread-from-notice = الإعلان: { $subject }
inbox-thread-col-about = الموضوع
inbox-thread-older = رسائل أقدم
inbox-sent-to =
    { $count ->
        [zero] نُشر الإعلان ولم يستلمه أحد.
        [one] أُرسل الإعلان إلى شخص واحد.
        [two] أُرسل الإعلان إلى شخصين.
        [few] أُرسل الإعلان إلى { $count } أشخاص.
        [many] أُرسل الإعلان إلى { $count } شخصًا.
       *[other] أُرسل الإعلان إلى { $count } شخص.
    }
inbox-draft-kept = حُفظ الإعلان في المسودات.
inbox-remind-unopened = تذكير من لم يطّلع بعد
inbox-reminder-sent =
    { $count ->
        [zero] لم يبق من يحتاج إلى تذكير.
        [one] أُرسل التذكير إلى شخص واحد.
        [two] أُرسل التذكير إلى شخصين.
        [few] أُرسل التذكير إلى { $count } أشخاص.
        [many] أُرسل التذكير إلى { $count } شخصًا.
       *[other] أُرسل التذكير إلى { $count } شخص.
    }
inbox-correct-short = تصحيح
inbox-archive-short = أرشفة
inbox-written-by = بقلم { $name }
inbox-notice-to-class = إعلان لهذه المجموعة
inbox-student-ages-error = اكتب الأعمار على شكل 12-14، 16-18.
inbox-col-pupil = التلميذ

# 059 announced absence
absence-notice-action = إبلاغ عن غياب
absence-notice-title = إبلاغات الغياب
absence-notice-days = أيام الغياب
absence-notice-today = اليوم
absence-notice-tomorrow = غدًا
absence-notice-other-days = أيام أخرى
absence-notice-from = من يوم
absence-notice-until = إلى يوم
absence-notice-range = من { $from } إلى { $to }
absence-notice-reason = السبب
absence-notice-category-illness = مرض
absence-notice-category-appointment = موعد
absence-notice-category-family = ظرف عائلي
absence-notice-category-travel = سفر
absence-notice-category-other = سبب آخر
absence-notice-hint = يصل الإبلاغ إلى المدرسة، وهي التي تقرّر إن كان الغياب بعذر.
absence-notice-send = إرسال الإبلاغ
absence-notice-sent = وصل الإبلاغ إلى المدرسة.
absence-notice-recorded = سُجّل الإبلاغ.
absence-notice-change = تغيير
absence-notice-change-title = تغيير الإبلاغ
absence-notice-save = حفظ التغيير
absence-notice-changed = تغيّر الإبلاغ.
absence-notice-cancel = إلغاء الإبلاغ
absence-notice-cancel-body = لن يظهر هذا الغياب بعد الآن عند المعلمين والإدارة.
absence-notice-cancel-started = بدأ هذا الغياب. ينتهي الإبلاغ أمس، وتبقى الأيام الماضية.
absence-notice-cancelled = أُلغي الإبلاغ.
absence-notice-first-fixed = بدأ الغياب { $date }، ولا يتغيّر يومه الأول.
absence-notice-not-sent = لم يُرسل الإبلاغ. تحقّق من الاتصال.
absence-notice-empty = لا توجد إبلاغات غياب.
absence-notice-history = سجل الإبلاغ
absence-notice-state-active = قائم
absence-notice-state-over = انتهى
absence-notice-state-cancelled = أُلغي
absence-notice-event-reported = إبلاغ
absence-notice-event-changed = تغيير
absence-notice-event-cancelled = إلغاء
absence-notice-by-you = أنت
absence-notice-by-guardian = وليّ أمر آخر
absence-notice-by-office = الإدارة
absence-notice-office-record = تسجيل إبلاغ من الأسرة
absence-notice-office-reason = سبب التغيير أو الإلغاء
absence-notice-channel = كيف أبلغت الأسرة؟
absence-notice-channel-app = التطبيق
absence-notice-channel-web = الموقع
absence-notice-channel-phone = الهاتف
absence-notice-channel-desk = الحضور إلى المكتب
absence-notice-channel-assistant = المساعد
absence-notice-register-mark = أبلغت الأسرة بالغياب
absence-notice-problem-overlap = يوجد إبلاغ لهذه الأيام. غيّره بدل إضافة آخر.
absence-notice-problem-past = اختر يوم اليوم أو بعده.
absence-notice-problem-order = اليوم الأخير قبل اليوم الأول.
absence-notice-problem-too-long = المدة أطول من 14 يومًا.
absence-notice-problem-too-far = اختر يومًا خلال 60 يومًا من اليوم.
absence-notice-problem-stale = تغيّر هذا الإبلاغ قبل حفظك. هذه حالته الآن.
absence-notice-problem-category = اختر السبب.
absence-notice-problem-channel = اختر كيف أبلغت الأسرة.
absence-notice-problem-reason = اكتب سبب التغيير أو الإلغاء.
contact-view-announced = مُبلَّغ عنهم
contact-announced = أبلغت الأسرة
contact-not-marked = لم يُسجَّل بعد
home-info-announced = غيابات مُبلَّغ عنها اليوم: { $count }
home-info-announced-action = عرض القائمة
notification-center-pupil-absence = إبلاغ أسرة عن غياب
audit-action-pupil-absence-reported = إبلاغ عن غياب تلميذ
audit-action-pupil-absence-changed = تغيير إبلاغ عن غياب تلميذ
audit-action-pupil-absence-cancelled = إلغاء إبلاغ عن غياب تلميذ
audit-field-first-day = أول يوم
audit-field-last-day = آخر يوم
audit-field-channel = طريقة الإبلاغ

## 002 and 003: groups where the office works, one record per parent (issue 170)

problem-no-payer-left = لن يبقى دافع لهذا الطالب. اختر الدافع الجديد أو «لا دافع حاليًا».
problem-merge-flags-differ = وليّا الأمر مرتبطان بالطالب نفسه بصلاحيات مختلفة. اختر هل تُجمع الصلاحيات.
problem-guardian-merged = هذا السجل مدموج مع وليّ أمر آخر.
links-field-new-payer = من يدفع بعدها؟
links-new-payer-help = من التاريخ نفسه. يرى الدافع الجديد الرسوم، وتبقى الرسوم السابقة على الدافع السابق.
links-payer-none = لا دافع حاليًا
students-filter-no-group = بلا مجموعة
students-filter-import = استيراد
groups-places = { $count }/{ $capacity }
groups-error-nobody-chosen = لم تختر أي طالب.
groups-override-help = المجموعة ممتلئة. يُحفظ السبب مع العضوية.
groups-add-from-help = اليوم أو تاريخ لاحق.
groups-add-search-hint = اكتب اسمًا أو رقمًا مدرسيًا للبحث، ثم حدّد من تريد إضافتهم.
groups-already-member = في المجموعة
groups-notice-added-count =
    { $count ->
        [zero] لم يُضف أحد إلى المجموعة.
        [one] أُضيف طالب واحد إلى المجموعة.
        [two] أُضيف طالبان إلى المجموعة.
        [few] أُضيف { $count } طلاب إلى المجموعة.
        [many] أُضيف { $count } طالبًا إلى المجموعة.
       *[other] أُضيف { $count } طالب إلى المجموعة.
    }
groups-notice-already =
    { $count ->
        [zero] لا أحد كان فيها من قبل.
        [one] طالب واحد كان فيها من قبل.
        [two] طالبان كانا فيها من قبل.
        [few] { $count } طلاب كانوا فيها من قبل.
        [many] { $count } طالبًا كانوا فيها من قبل.
       *[other] { $count } طالب كانوا فيها من قبل.
    }
students-grouped-count =
    { $count ->
        [zero] لم يُضف أحد إلى { $group }.
        [one] أُضيف طالب واحد إلى { $group }.
        [two] أُضيف طالبان إلى { $group }.
        [few] أُضيف { $count } طلاب إلى { $group }.
        [many] أُضيف { $count } طالبًا إلى { $group }.
       *[other] أُضيف { $count } طالب إلى { $group }.
    }
students-grouped = أُضيف إلى المجموعة.
students-selected-count =
    { $count ->
        [zero] لا أحد محدّد
        [one] طالب واحد محدّد
        [two] طالبان محدّدان
        [few] { $count } طلاب محدّدون
        [many] { $count } طالبًا محدّدًا
       *[other] { $count } طالب محدّد
    }
students-add-to-group = إضافة إلى مجموعة
students-field-group = المجموعة (اختياري)
students-group-help = بلا مجموعة لن يظهر في أي كشف حضور.
students-accept = قبول
students-decline = رفض
students-photo-again = أعد اختيار الصورة: لا تُحفظ مع نموذج لم يُقبل.
students-link-same-person =
    { $gender ->
        [female] هي نفس الشخص، اربطها
       *[male] هو نفس الشخص، اربطه
    }
status-reason-optional = السبب (اختياري)
guardians-in-school = موجود في المدرسة
guardians-pick = اختيار
guardians-children-names = الأبناء: { $names }
guardians-children-more = و{ $count } غيرهم
link-verified = صلة موثّقة
link-unverified = صلة غير موثّقة
number-verified = رقم موثّق
number-unverified = رقم غير موثّق
guardians-verify-now = توثيق الآن
presence-guardians-unverified = لـ{ $name } وليّ أمر لم تُوثَّق صلته بعد. لا تُرسل الطلبات إلا إلى صلة موثّقة.
import-field-student-group = المجموعة
import-issue-group-unknown = لا توجد مجموعة نشطة بهذا الاسم. يُنشأ الطالب بلا مجموعة.
import-issue-group-ambiguous = أكثر من مجموعة بهذا الاسم. يُنشأ الطالب بلا مجموعة.
import-issue-group-full = المجموعة ممتلئة. أُنشئ الطالب بلا مجموعة.
import-issue-group-archived = أُرشفت المجموعة قبل التطبيق. أُنشئ الطالب بلا مجموعة.
import-left-out-download = تنزيل الصفوف التي لن تُنشأ
import-left-out-note = تُمحى الأسماء عند انتهاء الاستيراد. نزّل القائمة الآن إن أردت تصحيحها.
import-left-out-why = سبب عدم الإنشاء
import-left-out-skipped = اخترت تخطّي هذا الصف.
import-left-out-undecided = لم يُتخذ قرار في هذا الصف.
import-view-created = عرض التلاميذ المستوردين
import-guardians-note = أولياء الأمور المستوردون لا تصلهم الإشعارات قبل توثيقهم، ولا يدخلون التطبيق قبل دعوتهم.
import-guardians-verify = توثيقهم
audit-action-import-left-out-exported = تنزيل الصفوف التي لم تُنشأ
audit-action-guardian-merged = دمج وليّ أمر مكرّر
students-first-guardian = وليّ الأمر
guardians-none = لا يوجد وليّ أمر
guardians-view-identity = الهوية غير موثّقة
guardians-verify-next = توثيق والتالي
guardians-verified-next = تم التوثيق. هذا هو التالي.
guardians-merge-section = سجلّ مكرّر
guardians-merge-hint = هل سُجّل هذا الشخص مرتين؟ ادمج هذه النسخة مع السجل الذي تُبقيه.
guardians-merge-action = دمج مع وليّ أمر آخر
guardians-merge-title = دمج النسخة: { $name }
guardians-merge-intro = لا يُحذف شيء. تنتقل الصلات الحالية اليوم إلى السجل الذي تُبقيه، وتبقى الرسوم والمدفوعات والسجلات السابقة على هذه النسخة.
guardians-merge-search = ابحث عن السجل الذي تُبقيه
guardians-merge-keep = السجل الباقي
guardians-merge-other = اختيار سجل آخر
guardians-merge-children = الصلات التي تنتقل
guardians-merge-no-children = ليس لهذه النسخة أي صلة حالية. يُخفى السجل من البحث فقط.
guardians-merge-shared = مرتبط بالسجلين: تنتهي صلة النسخة فقط
guardians-merge-unite = للنسخة صلاحيات ليست للسجل الباقي. ماذا تفعل بها؟
guardians-merge-unite-yes = تُضاف إلى السجل الباقي (تلقي الحضور، رؤية الرسوم، الدفع)
guardians-merge-unite-no = تبقى صلاحيات السجل الباقي كما هي، وقد يبقى طالب بلا دافع
guardians-merge-verify = تحققتُ الآن من وثيقة وليّ الأمر
guardians-merge-verify-help = بدون هذا التحقّق تكون الصلات الجديدة غير موثّقة، ولا تصله إشعارات الأبناء ورسائلهم قبل توثيقها.
guardians-merge-account = لهذه النسخة حساب: يفقد الاطّلاع على الأبناء، ويجب دعوة صاحب السجل الباقي.
guardians-merge-invitation = تُلغى الدعوة المعلّقة لهذه النسخة.
guardians-merge-balance = يبقى المبلغ المستحق على هذه النسخة: { $amount }.
guardians-merge-confirm = دمج السجلين
guardians-merged = تم الدمج. هذا هو السجل الباقي.
guardians-merge-final = لا يمكن التراجع عن الدمج من التطبيق.
guardians-merge-sure = دمج { $from } في { $to }؟
invite-guardians-action = دعوة أولياء الأمور
invite-missing-action = دعوة من ليس لهم حساب
invite-guardians-of = أولياء أمور { $name }
invite-guardians-all = دعوة الجميع
invite-bulk-title = مراجعة الدعوات
invite-bulk-intro = لم تُرسل أي دعوة بعد.
invite-bulk-now = تُرسل دعوتهم اليوم
invite-bulk-later = تُرسل دعوتهم غدًا لأن حدّ الرسائل اليومي بُلغ
invite-bulk-no-email = لا دعوة لهم: بلا بريد إلكتروني
invite-bulk-already = لا دعوة لهم: دعوتهم السابقة ما زالت قائمة
invite-bulk-account = لا دعوة لهم: لديهم حساب
invite-bulk-unverified =
    { $count ->
        [zero] صلات جميع المدعوّين موثّقة.
        [one] صلة أحد المدعوّين بالطالب غير موثّقة: لا تصله الإشعارات قبل توثيقها.
        [two] صلة اثنين من المدعوّين بالطلاب غير موثّقة: لا تصلهما الإشعارات قبل توثيقها.
        [few] صلة { $count } من المدعوّين بالطلاب غير موثّقة: لا تصلهم الإشعارات قبل توثيقها.
        [many] صلة { $count } من المدعوّين بالطلاب غير موثّقة: لا تصلهم الإشعارات قبل توثيقها.
       *[other] صلة { $count } من المدعوّين بالطلاب غير موثّقة: لا تصلهم الإشعارات قبل توثيقها.
    }
invite-bulk-confirm =
    { $count ->
        [zero] لا دعوة للإرسال
        [one] إرسال دعوة واحدة
        [two] إرسال دعوتين
        [few] إرسال { $count } دعوات
        [many] إرسال { $count } دعوة
       *[other] إرسال { $count } دعوة
    }
invite-bulk-none = لا أحد في هذا الاختيار يمكن دعوته الآن.
invite-bulk-sending = جارٍ إرسال الدعوات
invite-bulk-left = بقي
invite-bulk-done = نتيجة الدعوات
invite-bulk-sent = أُرسلت دعوتهم

## 001 FR-020a: the audit log in words
audit-action-other = إجراء آخر
audit-action-school-created = إنشاء المدرسة
audit-action-school-activated = تفعيل المدرسة
audit-action-activity-created = إنشاء نشاط
audit-action-activity-updated = تعديل نشاط
audit-action-activity-published = نشر نشاط
audit-action-activity-discarded = حذف مسودّة نشاط
audit-action-activity-invited = دعوة أسر إلى نشاط
audit-action-activity-reminded = تذكير أسر بنشاط
audit-action-activity-answer-recorded = تسجيل ردّ أسرة على نشاط
audit-action-activity-supervisors-asked = طلب مرافقة نشاط
audit-action-activity-supervisor-replied = ردّ مرافق على نشاط
audit-action-activity-printed = طباعة قائمة المشاركين في نشاط
audit-action-activity-cancelled = إلغاء نشاط
audit-action-extra-session-added = إضافة حصة إضافية
audit-action-extra-session-edited = تعديل حصة إضافية
audit-action-extra-session-cancelled = إلغاء حصة إضافية
audit-action-extra-session-seen = الاطّلاع على حصة إضافية
audit-action-extra-session-type-added = إضافة نوع حصة إضافية
audit-action-extra-session-type-changed = تعديل نوع حصة إضافية
audit-action-behaviour-note-sent = إرسال ملاحظة معلّم
audit-action-behaviour-note-corrected = تصحيح ملاحظة معلّم
audit-action-behaviour-note-exported = تصدير ملاحظات المعلّمين
audit-action-conversation-reviewed = مراجعة محادثة مباشرة
audit-action-thread-assigned = إسناد محادثة خاصة
audit-action-thread-resolved = إغلاق محادثة خاصة
audit-action-notification-center-read = تعليم إشعار كمقروء عبر مساعد
audit-action-notification-center-read-all = تعليم كل الإشعارات كمقروءة عبر مساعد
audit-action-tuition-receipt-issued = إصدار وصل دفع
audit-action-tuition-receipt-printed = طباعة وصل دفع
audit-action-tuition-receipt-downloaded = تنزيل وصل دفع
audit-action-voice-policy-changed = تغيير إتاحة الدروس الصوتية
audit-action-voice-lesson-prepared = تحضير درس صوتي
audit-action-voice-lesson-started = بدء درس صوتي
audit-action-voice-lesson-action = إجراء في درس صوتي
audit-action-voice-lesson-ended = انتهاء درس صوتي
audit-action-mcp-token-created = إنشاء رمز وصول لمساعد
audit-action-mcp-token-revoked = إبطال رمز وصول لمساعد
audit-action-support-entered = دخول المشغّل إلى المدرسة
audit-action-support-impersonation-started = بدأ المشغّل العمل باسم عضو
audit-action-support-members-listed = اطّلع المشغّل على قائمة الأعضاء
audit-field-student = التلميذ
audit-field-other-student = التلميذ الآخر
audit-field-archived-student = السجل المؤرشف
audit-field-guardian = وليّ الأمر
audit-field-payer = الدافع
audit-field-staff-member = الموظف
audit-field-teacher = المعلّم
audit-field-substitute = البديل
audit-field-moderator = المشرف
audit-field-assignee = المكلَّف
audit-field-supervisor = المرافق
audit-field-group = المجموعة
audit-field-programme = البرنامج
audit-field-term = الفصل الدراسي
audit-field-academic-year = السنة الدراسية
audit-field-campus = الفرع
audit-field-session = الحصة
audit-field-name = الاسم
audit-field-title = المسمّى الوظيفي
audit-field-name-ar = الاسم بالعربية
audit-field-name-latin = الاسم بالحروف اللاتينية
audit-field-start-time = وقت البداية
audit-field-end-time = وقت النهاية
audit-field-month = الشهر
audit-field-archived = مؤرشف
audit-field-active = متاح
audit-field-enabled = مفعّل
audit-field-level = مستوى الدخول
audit-field-page = الصفحة
audit-field-relationship = الصلة
audit-field-priority = ترتيب الاتصال
audit-field-receives-attendance = يتلقى أخبار الحضور
audit-field-can-see-charges = يرى الرسوم
audit-field-is-payer = يدفع الرسوم
audit-field-left-without-guardian = بقي التلميذ بلا وليّ
audit-field-contact-language = لغة التواصل
audit-field-has-email = له بريد إلكتروني
audit-field-email = البريد الإلكتروني
audit-field-number-verified = رقم الهاتف موثّق
audit-field-document = وثيقة التحقق
audit-field-links = الصلات الموثّقة
audit-field-self = تلميذ راشد مسؤول عن نفسه
audit-field-school-number = الرقم المدرسي
audit-field-sex = الجنس
audit-field-date-of-birth = تاريخ الميلاد
audit-field-insured = مؤمَّن
audit-field-purpose = الغرض
audit-field-source-format = نوع الملف
audit-field-rows = عدد الأسطر
audit-field-rows-to-create = أسطر ستُضاف
audit-field-rows-skipped = أسطر متروكة
audit-field-rows-failed = أسطر بها أخطاء
audit-field-students-created = تلاميذ أُضيفوا
audit-field-guardians-created = أولياء أُضيفوا
audit-field-guardians-linked = أولياء رُبطوا
audit-field-teaching = يدرّس
audit-field-assignments-ended = إسنادات انتهت
audit-field-windows = أوقات التفرّغ
audit-field-capacity = السعة
audit-field-teaching-days = أيام التدريس
audit-field-slots = خانات الجدول
audit-field-sessions-created = حصص أُضيفت
audit-field-sessions-updated = حصص عُدّلت
audit-field-sessions-withdrawn = حصص سُحبت
audit-field-sessions-cancelled = حصص أُلغيت
audit-field-sessions-returned = حصص أُعيدت
audit-field-cancel-reason = سبب الإلغاء
audit-field-mark = العلامة
audit-field-on-behalf = أبلغت عنه الإدارة
audit-field-entered-after-start = أُبلغ عنه بعد بدايته
audit-field-mark-labels = تسميات علامات الحضور
audit-field-duties = المكلَّفون بمتابعة الرسائل
audit-field-student-question-ages = أعمار التلاميذ المسموح لهم بالأسئلة
audit-field-sender-corrections = تصحيح المرسل لإعلانه
audit-field-recipient-count = عدد المستلمين
audit-field-group-chat-enabled = محادثات المجموعات
audit-field-notice-discussions-enabled = النقاش تحت الإعلانات
audit-field-staff = الموظفون
audit-field-guardians = أولياء الأمور
audit-field-answer = الردّ
audit-field-accepted = قَبِل
audit-field-supervisors = عدد المرافقين
audit-field-new-target = هدف الحفظ الجديد
audit-field-revision-target = هدف المراجعة
audit-field-amount = المبلغ
audit-field-approval-limit = سقف التعديل دون موافقة
audit-field-method = طريقة الدفع
audit-field-posted = مستحقات أُنشئت
audit-field-legal-identifiers = البيانات القانونية على الوصل
audit-field-directory = القائمة
audit-status-pending = بانتظار القبول
audit-status-accepted = مقبولة
audit-status-expired = منتهية الصلاحية
audit-status-revoked = مُبطلة
audit-status-invited = مدعوّ
audit-status-active = نشِط
audit-status-ended = منتهٍ
audit-status-provisioning = قيد التهيئة
audit-status-draft = مسودّة
audit-status-published = منشور
audit-status-withdrawn = مسحوب
audit-status-discarded = محذوف
audit-status-reported = مُبلَّغ عنه
audit-status-confirmed = مؤكَّد
audit-status-in-progress = قيد الإعداد
audit-status-submitted = مُرسَل
audit-status-scheduled = مجدول
audit-status-changed = معدَّل
audit-status-taught = منجز
audit-status-cancelled = ملغى
audit-status-uploading = قيد الرفع
audit-status-analysed = للمراجعة
audit-status-applying = قيد التطبيق
audit-status-applicant = قيد التسجيل
audit-status-enrolled = مسجَّل
audit-status-student-withdrawn = منسحب
audit-status-graduated = متخرّج
audit-status-distinct = شخصان مختلفان
audit-status-duplicate-archived = سجلّ مكرّر أُرشف
audit-kind-staff-regular = دائم
audit-kind-staff-occasional = عرضي
audit-kind-staff-external = خارجي
audit-kind-holiday = عطلة
audit-kind-closure = إغلاق
audit-kind-timetable-regular = عادي
audit-kind-timetable-special = فترة خاصة
audit-kind-cover-assigned = تكليف بديل
audit-kind-cover-cancelled = إلغاء الحصة
audit-kind-cover-uncovered = بلا بديل
audit-kind-session-change-room = تغيير القاعة
audit-kind-session-change-time = تغيير الوقت
audit-kind-session-change-teacher = تغيير المعلّم
audit-kind-session-change-cancel = إلغاء الحصة
audit-kind-session-change-restore = إعادة الحصة
audit-kind-session-change-add = حصة إضافية
audit-kind-tuition-tuition = رسوم دراسية
audit-kind-tuition-opening-balance = رصيد افتتاحي
audit-kind-tuition-other = رسوم أخرى
audit-kind-tuition-discount = تخفيض
audit-kind-tuition-waiver = إعفاء
audit-kind-tuition-cancellation = إلغاء
audit-kind-tuition-correction = تصحيح
audit-kind-tuition-original = أصل
audit-kind-tuition-copy = نسخة
audit-level-read = اطّلاع فقط
audit-level-act = اطّلاع وإجراءات
audit-relationship-self = التلميذ نفسه
audit-purpose-absence-follow-up = متابعة غياب
audit-purpose-other = غرض آخر
audit-cancel-holiday = عطلة
audit-cancel-closure = إغلاق المدرسة
audit-cancel-office = قرار الإدارة
audit-cancel-teacher-absence = غياب المعلّم
audit-cancel-school-circumstance = ظرف في المدرسة
audit-cancel-too-few-pupils = عدد التلاميذ قليل
audit-cancel-other = سبب آخر
audit-answer-agree = يشارك
audit-answer-decline = لا يشارك
audit-reason-kept = السبب محفوظ مع سجل الحضور أو الغياب
audit-reason-added = أُضيفت صلة جديدة
audit-reason-reorder = تغيّر ترتيب الاتصال
audit-reason-enrolment = عند التسجيل
audit-reason-confirmed-distinct-at-enrolment = أُكّد عند التسجيل أنهما شخصان مختلفان
audit-reason-confirmed-distinct-at-import = أُكّد عند الاستيراد أنهما شخصان مختلفان
audit-reason-duplicate = سجلّ مكرّر
audit-reason-role-default = صلاحية تأتي مع الدور
audit-reason-operator-access = دخول المشغّل
audit-reason-sign-out-all = خروج من كل الأجهزة
audit-reason-assigned-by-office = أسندتها الإدارة
audit-reason-resolved-by-assignee = أغلقها المكلَّف بها
audit-reason-enabled = تفعيل
audit-reason-disabled = إيقاف
audit-reason-teacher-prepared = حضّره المعلّم
audit-reason-teacher-started = بدأه المعلّم
audit-reason-teacher-ended = أنهاه المعلّم
audit-reason-opted-out = أوقفت المدرسة الدروس الصوتية
audit-reason-deadline = انتهى الوقت المحدّد
audit-reason-host-absent = غادر المعلّم الدرس
audit-reason-authority-lost = لم يعد المعلّم مخوّلًا
audit-reason-withdrawn = سُحب الدرس
audit-reason-provider-inactive = انقطعت الخدمة الصوتية
audit-reason-joined = انضمام تلميذ
audit-reason-left = مغادرة تلميذ
audit-reason-host-rejoined = عودة المعلّم
audit-reason-host-left = مغادرة المعلّم
audit-reason-offered-turn = إعطاء الدور
audit-reason-ended-turn = انتهاء الدور
audit-reason-removed = إخراج تلميذ
audit-directory-students = التلاميذ
audit-directory-guardians = أولياء الأمور
audit-directory-staff = الموظفون
audit-directory-student-cards = بطاقات التلاميذ
audit-directory-class-roster = تلاميذ المجموعة
audit-directory-groups = المجموعات
audit-directory-payers = الدافعون
audit-directory-payer-account = حساب دافع
audit-directory-audit = سجلّ التدقيق
audit-directory-grants = الصلاحيات
audit-directory-inventory = الجرد
audit-directory-timetables = الجداول الأسبوعية
audit-directory-campuses = الفروع
audit-directory-people = الأشخاص
audit-directory-class-progress = تقدّم المجموعة
audit-directory-fee-schedules = جداول الرسوم
audit-directory-reconciliation = المقبوضات
audit-directory-statement = كشف الحساب
audit-directory-charge = مستحَق
audit-directory-notice-recipients = مستلمو إعلان
audit-directory-support-grants = دخول المشغّل
audit-directory-extra-session-types = أنواع الحصص الإضافية
audit-directory-my-groups = مجموعات معلّم
audit-directory-my-details = بيانات موظف

## 008 FR-011, FR-012: the setup checklist and what a form still needs
setup-title = إعداد المدرسة
setup-progress = { $done } من { $total }
setup-done = تمّ
setup-step-details = بيانات المدرسة وأيام العطلة
setup-step-year = السنة الدراسية
setup-step-programme = البرنامج
setup-step-rooms = القاعات (اختياري)
setup-step-teacher = المعلّمون
setup-step-group = المجموعات
setup-step-students = التلاميذ
setup-step-timetable = الجدول الأسبوعي
setup-step-fees = رسوم الدراسة (اختياري)
setup-import = استيراد من ملف
setup-web-only = على الويب فقط
missing-year = لا توجد سنة دراسية بعد.
missing-year-add = إضافة سنة دراسية
missing-programme = لا يوجد برنامج بعد.
missing-programme-add = إضافة برنامج
missing-group = لا توجد مجموعة بعد.
missing-group-add = إضافة مجموعة
missing-fee-schedule = لا يوجد جدول رسوم بعد.
missing-fee-schedule-add = إضافة جدول رسوم
audit-field-merged-from = النسخة المدموجة
audit-field-merged-into = السجل المحتفظ به
audit-field-flags-united = جُمعت الصلاحيات
audit-field-on = التاريخ


links-order-current = الترتيب الحالي
links-order-proposed = الترتيب الذي اقترحته
links-order-no-longer-linked = لم يعد مرتبطًا
links-order-review-current = مراجعة الترتيب الحالي

paper-source-label = المصدر
paper-source-manual = ورقة { $number } · أدخلها { $name }
paper-source-photo = ورقة { $number } · قُرئت من صورة وأكّدها { $name }
paper-photo-method-label = الطريقة
paper-photo-method-read = قراءة صورة، ثم تأكيد
paper-photo-method-manual = إدخال يدوي

paper-photo-idle-hint = وجّه الكاميرا إلى بطاقة طالب أو ورقة
paper-photo-move-back = أبعد الهاتف لتظهر الورقة كلها
paper-photo-reading-progress = قُرئ { $done } من { $total }، لا تتحرّك
paper-photo-read-complete = قُرئت الورقة كلها
paper-photo-too-dark = الإضاءة ضعيفة: اقترب من الضوء
paper-photo-blurry = الصورة غير واضحة: ثبّت الهاتف
paper-photo-two-sheets = ظهرت ورقتان معًا: أرِ ورقة واحدة فقط
paper-photo-private-note = تُقرأ الصورة على هذا الهاتف ولا تُحفظ.
paper-photo-manual-entry = إدخال يدوي

paper-photo-page-title = الصفحة { $page }
paper-photo-page-range = التلاميذ { $from } إلى { $to }
paper-photo-page-duplicate = هذه الصفحة { $shown } من جديد. أرِ الصفحة { $next }
paper-photo-page-manual = إدخال الصفحة { $page } يدويًا

paper-photo-count-absent = غائب { $count }
paper-photo-count-late = متأخر { $count }
paper-photo-count-excused = بعذر { $count }
paper-photo-count-present = حاضرون { $count }
paper-photo-count-confirm = للتأكيد { $count }
paper-photo-another-sheet = ورقة أخرى
paper-photo-review = مراجعة

paper-photo-to-confirm-count = للتأكيد: { $count }
paper-photo-clear-count = قُرئ بوضوح: { $count }
paper-photo-unread-count = لم يُقرؤوا: { $count }
paper-photo-fold-note = الورقة مطويّة هنا. افتحها وأرِها للكاميرا، أو أجب بنفسك.
paper-photo-reason-double = علامتان
paper-photo-reason-double-underlined = علامتان، وإحداهما تحتها خط
paper-photo-reason-faint = علامة خفيفة
paper-photo-reason-unread = لم يُقرأ
paper-photo-zoom-underline-hint = إن وضع المعلّم خطًا تحت دائرة، فهي الصحيحة.
paper-photo-confirm-choice = تأكيد: { $choice }
paper-photo-remaining-pupils =
    { $count ->
        [zero] جاهز للإرسال
        [one] بقي تلميذ واحد
        [two] بقي تلميذان
        [few] بقي { $count } تلاميذ
        [many] بقي { $count } تلميذًا
       *[other] بقي { $count } تلميذ
    }
paper-photo-rescan = قراءة جديدة
paper-photo-joined-pupils = تلاميذ انضمّوا بعد الطباعة

paper-photo-mostly-doubtful-title = أكثر العلامات غير واضحة
paper-photo-mostly-doubtful-body = قد يكون القلم خفيفًا أو الورقة بعيدة. صورة أقرب تكفي غالبًا، والإدخال من الورقة أسرع من تأكيد كل خانة.
paper-photo-clear-of-total = { $clear } أجوبة واضحة من { $total }
paper-photo-replaced-title = حلّت محلّها ورقة أخرى
paper-photo-replaced-body = طُبعت الورقة { $number } بدلًا منها يوم { $date }. لم يُقرأ شيء من هذه الورقة.
paper-photo-open-sheet = فتح الورقة { $number }
paper-photo-layout-new-title = هذه الورقة أحدث من التطبيق
paper-photo-layout-new-body = تغيّر شكل الأوراق منذ آخر تحديث لهذا الهاتف. حدّث التطبيق لقراءة صورتها. الإدخال اليدوي يعمل الآن.
paper-photo-update-app = تحديث التطبيق
paper-photo-slip-title = هذه القسيمة تُكتب ولا تُقرأ
paper-photo-slip-body = كتبها { $teacher } بخط اليد. افتح نموذجها وأدخل ما فيها؛ المعلّم محدّد مسبقًا.
paper-photo-request-title = هذا الطلب يُكتب ولا يُقرأ
paper-photo-request-body = كتبه { $teacher } بخط اليد. افتح نموذجه وأدخل ما فيه؛ المعلّم محدّد مسبقًا.
paper-photo-open-form = فتح النموذج
paper-photo-nocam-title = الكاميرا غير مسموح بها
paper-photo-nocam-ios = اسمح بها من الإعدادات، ثم منبتنا، ثم الكاميرا. دونها، سجّل الوصول من «الحصص» وأدخل الأوراق من «المتابعة الورقية».
paper-photo-nocam-android = اسمح بها من الإعدادات، ثم التطبيقات، ثم منبتنا، ثم الأذونات. دونها، سجّل الوصول من «الحصص» وأدخل الأوراق من «المتابعة الورقية».
paper-photo-open-settings = فتح الإعدادات

paper-photo-pile-next = قُرئت. ضع الورقة التالية
paper-photo-pile-confirm-count =
    { $count ->
        [zero] تأكيد الأوراق
        [one] تأكيد ورقة واحدة
        [two] تأكيد ورقتين
        [few] تأكيد { $count } أوراق
        [many] تأكيد { $count } ورقة
       *[other] تأكيد { $count } ورقة
    }
paper-photo-queue-title = تأكيد الأوراق
paper-photo-queue-ready = جاهزة
paper-photo-queue-confirm =
    { $count ->
        [zero] جاهزة
        [one] خانة واحدة للتأكيد
        [two] خانتان للتأكيد
        [few] { $count } خانات للتأكيد
        [many] { $count } خانة للتأكيد
       *[other] { $count } خانة للتأكيد
    }
paper-photo-queue-handwriting =
    { $count ->
        [zero] لا كتابة
        [one] كتابة واحدة
        [two] كتابتان
        [few] { $count } كتابات
        [many] { $count } كتابة
       *[other] { $count } كتابة
    }
paper-photo-queue-privacy = لا يُحفظ شيء قبل تأكيدك. إن أغلقت التطبيق، تُصوَّر الأوراق من جديد.
paper-photo-queue-start = بدء التأكيد
paper-photo-sent-next = التالية
paper-photo-next-sheet = الورقة التالية
paper-photo-handwriting-count = كتابة بخط اليد: { $count }
paper-photo-handwriting-other = مقطع آخر بخط اليد
paper-photo-handwriting-type = كتابته

# 063: web sheet photo reading
paper-photo-choose-image = التقاط صورة أو اختيار ملف
paper-photo-read-from-image = قراءة من صورة أو ملف
paper-photo-private-note-web = تُقرأ الصورة في هذا المتصفح فقط ولا تُرفع أو تُحفظ.
paper-photo-queue-private-web = لا يُحفظ شيء قبل تأكيدك. إغلاق التبويب أو تحديثه يمسح القراءات غير المؤكّدة ويبقي تسجيل الوصول.
paper-photo-file-unsupported = هذا الملف ليس صورة مدعومة. اختر صورة JPG أو PNG أو WebP، أو أدخل الورقة يدويًا.
paper-photo-file-too-dark = الصورة معتمة جدًا. اختر صورة أوضح، أو جرّب الكاميرا، أو أدخل يدويًا.
paper-photo-file-blurry = الصورة غير واضحة. اختر صورة أثبت، أو جرّب الكاميرا، أو أدخل يدويًا.
paper-photo-file-missing-corners = لم تظهر زوايا الورقة الأربع كاملة. ابتعد قليلًا أو اختر صورة كاملة للورقة، أو أدخل يدويًا.
paper-photo-file-unreadable = تعذّر قراءة هذه الصورة. اختر صورة أخرى، أو جرّب الكاميرا، أو أدخل يدويًا.
paper-photo-nocam-web = الكاميرا غير مسموح بها. اسمح لها من إعدادات المتصفح بجانب عنوان الموقع، أو التقط صورة، أو اختر ملفًا.
paper-photo-nocam-none = لم يُعثر على كاميرا متصلة. يمكنك التقاط صورة أو اختيار ملف، أو الإدخال يدويًا.
paper-photo-layout-new-web = هذه الورقة أحدث من هذه النسخة. حدّث الصفحة أو انتظر التحديث، ويمكنك الإدخال يدويًا الآن.
paper-photo-layout-old-web = تخطيط هذه الورقة قديم ولا يمكن قراءته تلقائيًا. يمكنك الإدخال يدويًا الآن.
paper-photo-sheet-progress = جارٍ قراءة الورقة…
paper-photo-taken-unconfirmed = الصف الأخير غير مشطوب. أكّد أن الحصة سُجّلت قبل الإرسال.
paper-photo-day-sent-locked = سبق إرسال هذا اليوم، وتُجاهل عند القراءة.
paper-photo-back-to-form = العودة إلى النموذج
paper-photo-zoom-row = تكبير الصف مع الصفّين المجاورين
paper-photo-rescan-missing = قراءة جديدة للصفوف الناقصة
paper-photo-pages-progress = الصفحات المقروءة: { $done } من { $total }
paper-photo-missing-pages = صفحات لم تُقرأ بعد: { $pages }
paper-photo-reading-error = تعذّرت القراءة الآن. أعد المحاولة أو أدخل الورقة يدويًا.
paper-photo-conflict-sent = سبق إرسال هذا السجل من جهة أخرى. يُعتمد الإرسال الأسبق.
paper-photo-clear-rows = الصفوف الواضحة ({ $count })
paper-photo-change-answer = تغيير الجواب
paper-photo-save-confirm = تأكيد وحفظ
paper-photo-apply-to-form = تعبئة النموذج للمراجعة
paper-photo-skip-sheet = إزالة من القائمة
paper-photo-check-in-camera = بدء كاميرا الاستلام
paper-photo-check-in-only-code = سُجّل الاستلام دون قراءة لأن زوايا الورقة لم تظهر كلها.
paper-photo-choose-option = اختر الجواب الصحيح
paper-photo-handwriting-empty = اكتب ما في الصورة
paper-photo-clear-empty = فارغ
paper-photo-drop-reading = إلغاء القراءة
paper-photo-next-missing-page = أضف الصفحة { $page }
paper-photo-sheet-named = ورقة { $number } · { $title } · { $teacher }
paper-photo-network-kept = انقطع الاتصال. بقيت القراءة في هذه الصفحة حتى يعود الاتصال أو يُغلق التبويب.
paper-photo-load-failed = تعذّر تحميل أداة القراءة. تحقّق من الاتصال أو أدخل يدويًا.
paper-photo-other-pages = اختر صورة أخرى
paper-photo-try-camera = تجربة الكاميرا
paper-photo-send-day = تأكيد وإرسال اليوم
paper-photo-review-day = مراجعة قبل الإرسال
paper-photo-open-register = فتح السجل
paper-photo-unknown-sheet = لم يُعثر على ورقة بهذا الرمز.

# 061 phase 5: exercises, end of term, availability and choices
paper-sheet-exercises = ورقة التمارين
paper-sheet-term = ورقة نهاية الفصل
paper-sheet-availability = ورقة أوقات التوفّر
paper-kind-recitation = الحفظ
paper-kind-start = البداية
paper-kind-exercises = التمارين
paper-kind-term = نهاية الفصل
paper-kind-availability = التوفّر
paper-how-exercises = ضع علامة على الدائرة لمن سلّم التمرين. اكتب التمارين الجديدة في الأسفل.
paper-how-term = اختر العبارات المناسبة لكل تلميذ، أو اكتب ملاحظة إضافية في الخلف.
paper-how-availability = ضع علامة على الأوقات التي يمكنك فيها التدريس كل أسبوع.
paper-print-exercises = أوراق التمارين
paper-print-term = أوراق نهاية الفصل
paper-print-availability = ورقة أوقات التوفّر
paper-choices-title = عبارات نهاية الفصل
paper-choices-hint = تسع عبارات في ثلاث مجموعات، طول كل واحدة حتى 30 حرفًا.
paper-choices-saved = حُفظت عبارات نهاية الفصل.
paper-choices-error = أدخل 9 عبارات، طول كل واحدة من حرف إلى 30 حرفًا.
paper-term-group-well = أحسن في
paper-term-group-improve = يحتاج إلى تحسين
paper-term-group-home = في البيت
paper-term-preview = ما سيقرأه وليّ الأمر
paper-term-feedback = ملاحظة إضافية
paper-term-home-activity = نشاط في البيت
paper-term-goal-new = هدف الحفظ
paper-term-goal-review = هدف المراجعة
paper-term-back-note = ملاحظة
paper-exercises-new = تمارين جديدة
paper-exercises-title = العنوان
paper-exercises-subject = المادة
paper-exercises-due = موعد التسليم
paper-exercises-done = تمّ التسليم
paper-availability-day = اليوم
paper-availability-hint = اختر الساعات المتاحة لكل يوم من أيام الأسبوع.
paper-error-note-long = تجاوزت الملاحظة 280 حرفًا.
paper-error-exercise = تحقّق من بيانات التمرين.
paper-error-availability = تعذّر حفظ أوقات التوفّر.

# 066: changing a lesson from the week
change-time = نقلها إلى وقت آخر
change-teacher = تغيير المعلّم
change-room = تغيير القاعة
change-cancel = إلغاؤها
change-now = الآن: { $value }
change-open-lesson = صفحة الحصة والحضور
change-times-title = أوقات مناسبة
change-times-empty = لا يوجد وقت مناسب هذا الأسبوع.
change-swaps-title = تبديل مع حصة أخرى
change-swap-with = تبديل مع { $group }
change-other-time = وقت آخر
change-field-date = اليوم
change-field-start = من
change-field-end = إلى
change-continue = متابعة
change-when = متى؟
change-once = هذه المرة فقط
change-once-date = يوم { $date } فقط
change-weekly = كل أسبوع
change-weekly-from = ابتداءً من { $date }
change-weekly-until = من { $date } إلى { $until }
change-before = قبل
change-after = بعد
change-notify-families = إبلاغ أولياء أمور { $groups } ({ $count } تلميذ)
change-teachers-told = سيُبلَّغ: { $names }
change-notice-delay = يُرسل الإشعار بعد خمس دقائق.
change-notice-now = يُرسل الإشعار فورًا لأن الحصة قريبة.
change-single-title = تغييرات سابقة على حصص قادمة
change-single-keep = إبقاؤها
change-single-replace = استبدالها
change-teacher-joins = يصبح الفوج من أفواج هذا المعلّم ابتداءً من { $date }.
change-prepared-also = يتغيّر أيضًا في الجدول الذي تُحضّرونه.
change-prepared-kept = الجدول الذي تُحضّرونه يبقى كما هو.
change-confirm-once = تأكيد: هذه المرة فقط
change-confirm-weekly = تأكيد: كل أسبوع
change-done = تم التغيير.
change-undo = تراجع
change-undone = تم التراجع.
change-recent-title = آخر التغييرات
change-recent-empty = لا توجد تغييرات على حصص قادمة.
change-not-saved = لم يُحفظ التغيير. حاولوا من جديد.
change-preparing = يوجد جدول قيد التحضير.
change-section-free = متاحون
change-section-outside = خارج أوقاتهم المسجّلة
change-section-busy = مشغولون
change-section-other = موظفون آخرون
change-room-free = قاعات فارغة
change-room-busy = مشغولة
change-busy-until = { $who } حتى { $time }
change-moved-room = القاعة المقترحة: { $room }
change-fits = مناسب
change-group-busy = للفوج حصة أخرى في هذا الوقت
change-teacher-busy = المعلّم مشغول: { $who }
change-room-taken = القاعة مشغولة: { $who }
change-day-off = يوم عطلة
change-outside-period = خارج فترة نشاط الفوج
change-outside-hours = خارج أوقات الحصص
change-outside-availability = خارج الأوقات المسجّلة للمعلّم
change-rest-day = يوم راحة أسبوعية
change-programme-day-off = لا يُدرَّس البرنامج في هذا اليوم
change-pupil-overlap = بعض التلاميذ لديهم حصة أخرى
change-error-lesson-changed = تغيّرت الحصة منذ فتحها. هذه حالتها الآن.
change-error-place-taken = لم يعد المكان متاحًا.
change-error-lesson-started = بدأت الحصة، ولا يمكن تغييرها من هنا.
change-error-register-marked = سُجّل الحضور في هذه الحصة.
change-error-already-undone = سبق التراجع عن هذا التغيير.
change-mark = معدّلة
change-error-nothing = لم يتغيّر شيء.
change-undo-reason = تراجع عن تغيير في الجدول
change-sentence-move = { $group }: نُقلت من { $before } إلى { $after }
change-sentence-teacher = { $group }، { $when }: { $after } بدل { $before }
change-sentence-room = { $group }، { $when }: قاعة { $after } بدل { $before }
change-sentence-swap = تبادلت { $group } و{ $other } وقتيهما
change-sentence-cancel = { $group }، { $when }: أُلغيت
change-sentence-add = { $group }، { $when }: حصة مضافة
change-sentence-weekly = كل أسبوع ابتداءً من { $date }: { $text }
change-nobody = لا أحد
change-no-room = بلا قاعة
change-show = عرض جدول
change-add-title = إضافة حصة
change-add-once-hint = مرة واحدة، ولا يتغيّر الجدول الأسبوعي. يُبلَّغ أولياء الأمور.
change-add-confirm-once = إضافة: هذه المرة فقط
change-add-confirm-weekly = إضافة: كل أسبوع
change-add-done = أُضيفت الحصة.
change-card-title = تغيّر في جدول { $child }
change-card-moved = حصة { $group }: { $when } بدل { $slot }
change-card-new = حصة { $group }: { $when }
change-card-cancelled = { $when }: أُلغيت الحصة
change-card-room = الغرفة: { $room }
change-card-once = هذه المرة فقط
change-card-weekly = كل أسبوع، ابتداءً من { $date }
change-card-more = تغييرات أخرى: { $count }
change-card-open = جدول { $child }
change-card-seen = فهمت
change-channel-urgent = تغييرات عاجلة في الحصص
change-lesson-of = حصة { $group }
change-who-teaches = من سيدرّس هذه الحصة؟
change-which-room = في أي غرفة؟
change-find-teacher = ابحث عن معلّم أو مادة
change-find-room = ابحث عن غرفة
change-find-none = لا نتائج. جرّب كلمة أخرى.
change-report-absence = المعلّم غائب؟ أبلغ عن غيابه وابحث عن بديل
change-move-ask = إلى أي وقت تنقل حصة { $group }؟ اضغط على الوقت الجديد.
change-type-time = كتابة الوقت
change-move-stop = إلغاء النقل
change-regular-link = الجداول المعتادة
change-moved-to = نُقلت إلى { $when }
change-clash-week = تعارض في أسبوع { $date }.
change-show-school = كل المدرسة
change-show-button = عرض

# 066: push and email of a changed lesson (FR-031).
lesson-alert-changed = حصة «{ $group }» أصبحت يوم { $date } من { $start } إلى { $to }
lesson-alert-added = حصة جديدة لـ«{ $group }» يوم { $date } من { $start } إلى { $to }
lesson-alert-cancelled = أُلغيت حصة «{ $group }» يوم { $date } من { $start } إلى { $to }
lesson-alert-room = ، في { $room }
lesson-alert-teacher = ، مع { $teacher }
lesson-alert-was = ، بدل { $before }
lesson-alert-weekly = كل أسبوع ابتداءً من { $from }: { $text }
lesson-alert-undone = أُلغي التغيير السابق. { $text }
lesson-alert-child = { $child }: { $text }
change-taken = مشغول
# 064: Public website (manbitna.com)
vitrine-meta-title = مَنبِتنا · برنامج مجاني لتسيير المدرسة الإسلامية بالعربية | Manbitna
vitrine-meta-description = برنامج خيري مجاني لتسيير المدارس الإسلامية المستقلة بالعربية: الحضور، الاستخلاف، متابعة حفظ القرآن، التواصل مع الأولياء، وتطبيق الهاتف على أندرويد وآيفون.
vitrine-ld-description = برنامج مجاني بالعربية لتسيير المدارس الإسلامية المستقلة والتواصل مع الأولياء.
vitrine-brand = مَنبِتنا
vitrine-skip = تجاوز إلى المحتوى الرئيسي
vitrine-theme-label = تبديل المظهر النهاري والليلي
vitrine-lang-group = اللغة
vitrine-menu = القائمة
vitrine-enlarge = تكبير الصورة
vitrine-dismiss = إغلاق
vitrine-nav-day = يوم المدرسة
vitrine-nav-progress = الحفظ والتقدّم
vitrine-nav-comms = التواصل
vitrine-nav-mobile = تطبيق الهاتف
vitrine-nav-start = كيف نبدأ؟
vitrine-nav-faq = الأسئلة
vitrine-cta-demo = جرّب منبتنا
vitrine-cta-connect = الدخول إلى مدرستي
vitrine-cta-connect-short = مدرستي
vitrine-cta-contact = راسلنا لفتح مدرسة
vitrine-hero-line1 = مدرستك الإسلامية،
vitrine-hero-line2 = من الحضور إلى
vitrine-hero-em = حفظ القرآن.
vitrine-hero-lead = منبتنا برنامج مجاني يجمع الإدارة والمعلّمين والأولياء في مكان واحد لمتابعة يوم المدرسة وتقدّم كلّ تلميذ.
vitrine-hero-note = استكشف مدرسة ببيانات خيالية، دون إنشاء حساب.
vitrine-hero-phone-alt = على آيفون · خريطة الحفظ في يد وليّ الأمر
vitrine-day-h2 = يوم في منبتنا
vitrine-day-lead = تبدأ المديرة يومها بمعرفة من غاب، وأيّ حصّة تحتاج إلى معلّم بديل.
vitrine-day-tab-home = الرئيسية · المديرة
vitrine-day-cap-home = تفتح المديرة يومها على ما ينتظر قراراً: الغيابات، طلبات حضور الأولياء، والملاحظات.
vitrine-day-tab-today = حصص اليوم والاستخلاف
vitrine-day-cap-today = حصص اليوم، السجلات المتأخرة، التلاميذ الغائبون، والاستخلاف في صفحة واحدة.
vitrine-day-tab-register = سجل الحضور في القسم
vitrine-day-cap-register = تسجّل المعلّمة الحضور أو تمسح بطاقات التلاميذ أو تؤشّر «الباقون حاضرون» بنقرة.
vitrine-day-tab-finance = متابعة الرسوم والأقساط
vitrine-day-cap-finance = متابعة الأقساط والمدفوعات والإيصالات في دفتر مستقل تماماً عن أجور المعلمين.
vitrine-progress-h2 = متابعة حفظ القرآن والمراجعة بين المعلّم والوليّ
vitrine-progress-lead = يسجّل المعلّم التسميع والتكرار في القسم، فيطّلع الوليّ على تقدم ابنه وملاحظة المراجعة في البيت من حاسوبه أو هاتفه، من غير ترتيب بين التلاميذ.
vitrine-progress-tab-mem = خريطة الحفظ (30 جزءاً)
vitrine-progress-cap-mem = يرى الوليّ ما أتمّه ابنه وما هو قيد الحفظ أو المراجعة عبر الأجزاء الثلاثين.
vitrine-progress-tab-sum = حصيلة الشهر وملاحظة البيت
vitrine-progress-cap-sum = تظهر علامة الحفظ والتكرار والغياب والأهداف ونشاط المراجعة المقترح في البيت.
vitrine-progress-tab-rep = خريطة التكرار
vitrine-progress-cap-rep = خريطة مستقلة لمتابعة تثبيت المحفوظ وتكراره.
vitrine-progress-tab-rec = ورقة التسميع عند المعلّمة
vitrine-progress-cap-rec = تنتقل المعلّمة في تسميع الفوج من تلميذ إلى الذي يليه في شاشة واحدة.
vitrine-comms-h2 = التواصل مع الأولياء وبين فريق المدرسة
vitrine-comms-lead = تجتمع المحادثات الخاصة ومجموعات العمل والإعلانات وطلبات حضور الوليّ في مكان واحد، وتبقى أرقام هواتف الأسر عند الإدارة وحدها ولا تظهر للأولياء الآخرين.
vitrine-comms-tab-group = المجموعات والتصويت
vitrine-comms-cap-group = مجموعات الأقسام وفريق المدرسة مع إمكانية طرح تصويت وتنظيم الإشراف.
vitrine-comms-tab-dm = الرسائل الخاصة
vitrine-comms-cap-dm = مراسلة مباشرة بين الإدارة أو المعلّم ووليّ الأمر دون الحاجة لكشف رقم الهاتف.
vitrine-comms-tab-disc = النقاش حول إعلان رسمي
vitrine-comms-cap-disc = الأسئلة العامة حول رحلة أو نشاط تُجاب مرة واحدة ليراها المعنيون، ويبقى الاستفسار الخاص خاصاً.
vitrine-comms-tab-pres = طلب حضور الوليّ للاستلام
vitrine-comms-cap-pres = عند إلغاء حصة أو طارئ، تتابع الإدارة ردود الأولياء ومن حضر لاستلام ابنه.
vitrine-mobile-h2 = منبتنا على هاتفك
vitrine-mobile-lead = اختر دورك ثم اختر آيفون أو أندرويد لتطّلع على ما تراه في التطبيق.
vitrine-mobile-platforms-label = نوع الهاتف
vitrine-platform-iphone = iPhone
vitrine-platform-android = Android
vitrine-role-director = مديرة المدرسة
vitrine-role-director-ios = آيفون · رئيسية المديرة ومتابعة اليوم
vitrine-role-director-android = أندرويد · بحث سريع وإجراء فوري من أسفل الشاشة
vitrine-role-guardian = وليّ الأمر
vitrine-role-guardian-ios = آيفون · التنقّل بين الأبناء وحضور الأسبوع وطلبات الاستلام
vitrine-role-guardian-android = أندرويد · خريطة حفظ القرآن (30 جزءاً) للابن
vitrine-role-teacher = المعلّمة
vitrine-role-teacher-ios = آيفون · تسجيل الحضور بيد واحدة (يعمل حتى بلا إنترنت)
vitrine-role-teacher-android = أندرويد · تسميع الفوج وتسجيل العلامة والتكرار
vitrine-role-admin = مسؤول الإدارة
vitrine-role-admin-ios = آيفون · مسح بطاقات التلاميذ عند البوابة أو في القسم
vitrine-role-admin-android = أندرويد · ملفات الطلاب وأولياء الأمور والاتصال
vitrine-role-finance = مسؤولة المالية
vitrine-role-finance-ios = آيفون · ملخص التحصيل وآخر الدفعات المسجّلة
vitrine-role-finance-android = أندرويد · متابعة الأقساط وتسجيل دفعة جديدة
vitrine-start-h2 = ابدأ بما تستعمله مدرستك اليوم
vitrine-start-step1 = استورد قوائم التلاميذ والأولياء من إكسل وراجع الأسماء المكرّرة.
vitrine-start-step2 = اطبع ورقة الحضور الأسبوعية للمعلّم الذي يفضّل العمل على الورق.
vitrine-start-step3 = صوّر الورقة بعد أن يملأها المعلّم. راجع ما قرأه التطبيق قبل تأكيد الحضور.
vitrine-start-sheet-alt = ورقة الحضور الأسبوعية
vitrine-start-scan-alt = قراءة ورقة الحضور بكاميرا الهاتف
vitrine-identity-h2 = منبتنا باسم مدرستك وهويّتها
vitrine-identity-lead = تختار كل مدرسة لونها المعتمد وتقويمها وعملتها، وتعمل على عنوانها المستقل. انقر لتجربة الألوان الثمانية على شاشة المدرسة الحقيقية:
vitrine-palettes-label = ألوان المدرسة
vitrine-pal-sidr = السدر
vitrine-pal-nour = النور
vitrine-pal-zaytoun = الزيتون
vitrine-pal-rumman = الرمّان
vitrine-pal-bahr = البحر
vitrine-pal-layl = الليل
vitrine-pal-teen = الطين
vitrine-pal-khuzama = الخزامى
vitrine-about-h2 = لماذا منبتنا؟
vitrine-about-story = منبتنا مشروع خيري لخدمة المدارس الإسلامية المستقلة. يتكفّل القائمون عليه بتكاليف التشغيل. إذا أردت معرفة كيف تبدأ مدرستك، راسلنا على
vitrine-commit-1-h3 = مجاني بالكامل
vitrine-commit-1-p = مشروع خيري لا يطلب اشتراكاً شهرياً ولا رسوم انضمام، ولا توجد فيه مزايا مقفلة.
vitrine-commit-2-h3 = بيانات كل مدرسة منفصلة عن غيرها
vitrine-commit-2-p = لا ترى أي مدرسة بيانات مدرسة أخرى. وإن احتاجت المدرسة إلى دعم تقني، يظهر إشعار لمديرها ويمكنه إنهاء الدخول متى شاء.
vitrine-commit-3-h3 = لا يُمسح السجلّ السابق
vitrine-commit-3-p = كشوف الحضور المرسلة والإيصالات لا تُعدّل في مكانها؛ وعند الخطأ يُضاف تصحيح جديد يوضّح من عدّله ومتى ولماذا.
vitrine-commit-4-h3 = يعمل حتى مع ضعف الإنترنت
vitrine-commit-4-p = يفتح بسرعة على الهواتف العادية، ويمكن للمعلّم تسجيل الحضور في القسم دون اتصال بالإنترنت ثم إرساله لاحقاً.
vitrine-faq-h2 = أسئلة شائعة
vitrine-faq-lead = إجابات مختصرة قبل تجربة البرنامج أو مراسلتنا.
vitrine-faq-1-q = لماذا البرنامج مجاني؟ وهل سيصبح مدفوعاً لاحقاً؟
vitrine-faq-1-a = منبتنا عمل خيري لخدمة المدارس الإسلامية المستقلة، وتكاليف تشغيله بسيطة يتكفّل بها القائمون على المشروع. لا يوجد اشتراك اليوم ولا لاحقاً.
vitrine-faq-2-q = هل تطبيق الهاتف للأولياء فقط أم للعاملين في المدرسة أيضاً؟
vitrine-faq-2-a = التطبيق متاح على آيفون وأندرويد لجميع الأدوار: المدير، الإدارة، المعلّم، مسؤول المالية، وليّ الأمر، والطالب. كل شخص يرى فيه ما يخصّ عمله.
vitrine-faq-3-q = أين يسجّل المعلمون والأولياء دخولهم؟
vitrine-faq-3-a = لا يوجد تسجيل دخول على الصفحة الرئيسية manbitna.com. تحصل كل مدرسة على عنوانها الخاص (مثل nour.manbitna.com) ويدخل أعضاؤها برمز يصل إلى البريد الإلكتروني، أو عبر تطبيق الهاتف.
vitrine-closing-h2 = استكشف المدرسة التجريبية
vitrine-closing-sub = تحتوي المدرسة التجريبية على هذه البيانات التخيلية نفسها، لتتصفّحها كمدير أو معلّم أو وليّ أمر دون إنشاء حساب.
vitrine-footer-member-note = لديك حساب في مدرسة تستعمل منبتنا؟
vitrine-footer-tagline = مَنبِتنا · «وَأَنبَتَهَا نَبَاتًا حَسَنًا»
vitrine-footer-demo = المدرسة التجريبية
vitrine-footer-privacy = سياسة الخصوصية
vitrine-ov-all = الكل
vitrine-ov-direct = الخاصة
vitrine-ov-groups = المجموعات
vitrine-ov-discussions = النقاشات
vitrine-ov-search-name = بحث بالاسم
vitrine-ov-search-today = المجموعة أو المعلّم
vitrine-ov-from = من
vitrine-ov-to = إلى
vitrine-ov-month = الشهر
vitrine-ov-group = المجموعة
vitrine-ov-view = العرض
vitrine-ov-teacher = المعلّم
vitrine-ov-room = القاعة
vitrine-ov-status = الحالة

# 065 · Connect to your school (manbitna.com/connect)
connect-title = الدخول إلى مدرستك
connect-back-home = العودة إلى الرئيسية
connect-intro = أدخل بريدك الإلكتروني ليصلك رمز الدخول ونفتح مدرستك مباشرة.
connect-code-title = إدخال الرمز
connect-code-intro = إن كان بريدك مسجّلًا فقد أرسلنا إليه رمزًا من ستة أرقام. يصلح لمدة { $count } دقائق.
connect-choose-title = اختر مدرستك
connect-choose-intro = حسابك مرتبط بأكثر من مدرسة. اختر المدرسة التي تريد فتحها.
connect-handoff-title = جارٍ فتح مدرستك
connect-handoff-body = جارٍ فتح { $school }…
connect-handoff-go = افتح المدرسة الآن
connect-handoff-note = لا يُحفظ أي ملف تعريف ارتباط على manbitna.com؛ تبقى جلستك داخل نطاق مدرستك فقط.
connect-empty-title = لا يوجد دور نشِط
connect-expired-title = انتهت صلاحية الجلسة
connect-expired-body = انتهت صلاحية اختيار المدرسة أو استُعمل من قبل. ابدأ من جديد.
connect-start-again = البدء من جديد
connect-tagline = مَنبِتنا · «وَأَنبَتَهَا نَبَاتًا حَسَنًا»

# 067 · Unified weekly timetable and overview
wg-view-week = الأسبوع
wg-view-focus = تركيز يوم
wg-view-label = طريقة العرض
wg-zoom-day = تركيز يوم { $day }
wg-back-to-week = عودة للأسبوع
wg-cluster-count =
    { $count ->
        [zero] لا حصص
        [one] حصة واحدة
        [two] حصتان
        [few] { $count } حصص
        [many] { $count } حصة
       *[other] { $count } حصة
    }
wg-cluster-title =
    { $count ->
        [zero] لا حصص متزامنة
        [one] حصة واحدة متزامنة
        [two] حصتان متزامنتان
        [few] { $count } حصص متزامنة
        [many] { $count } حصة متزامنة
       *[other] { $count } حصة متزامنة
    }
wg-cluster-more = +{ $count } أخرى
wg-cluster-zoom = تكبير يوم { $day }
subject-week-version-label = نسخة الجدول
wg-recurring-summary = { $sessions } متكررة · { $groups }
wg-legend-lesson = حصة
wg-legend-cluster = ٣+ حصص متزامنة
wg-legend-closed = خارج أوقات الحصص
wg-legend-unavail = غير متاح
wg-hint-overview = اضغط على حصة لتغييرها أو على بطاقة مجمّعة لعرض كل الحصص وتكبير اليوم
wg-hint-focus = عرض مركّز ليوم { $day } · اضغط على أي يوم جانبي للانتقال إليه أو على «الأسبوع» للعودة
wg-hint-readonly = اضغط على أي يوم لتكبير تفاصيله
wg-regular-scope-note = أي تعديل هنا يُطبّق على الجدول المعتاد كل أسبوع.
schedule-week-prev-short = السابق
schedule-week-next-short = التالي
wg-month-tag-span = { $from } / { $to } { $year }
change-past-weekly-only = بدأت هذه الحصة أو سُجّل حضورها؛ التعديل يُطبَّق على الأسابيع القادمة فقط.

# 068 paper sheets page
paper-tab-sheets = الأوراق
paper-tab-teachers = المعلّمون على الورق
paper-print-week-action = طباعة الأسبوع
paper-enter-sheet = إدخال ورقة
paper-kind = النوع
paper-print-what = ما يُطبع
paper-print-attendance-included = الحضور — يُطبع دائمًا
paper-print-none = لا شيء للطباعة. اختر معلّمًا أو ورقة.
paper-print-too-many = أكثر من { $max } صفحة. اطبع على دفعات.
paper-print-left-out = بلا ورقة مرقّمة هذا الأسبوع: { $names }
paper-teacher-groups = المجموعات
paper-check-in-type = إدخال الرقم يدويًا
paper-choose-teachers = اختيار المعلّمين
paper-photo-image = اختيار صورة
paper-print-every-week = كل أسبوع
paper-print-per-class = حسب القسم
paper-print-for-teacher = للمعلّم
paper-print-memorisation = أوراق الحفظ
paper-pick-count = { $chosen } من { $total }
paper-pick-search = ابحث بالاسم
