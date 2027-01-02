# Exact notification content

Generated from the approved [mockup](../../../design/mockups/050-email-notifications/index.html). Implementation reproduces these lines, detail labels and their order; values are examples.

For the original categories below, every push: title = school name, body = the line. Every email: subject and heading = the line, then the details, button «فتح في منبتنا», «وصلك هذا البريد لأنك فعّلت البريد لفئة «{category}».», «تفضيلات التنبيهات», «بدعم من منبتنا».

Hours such as 16:00–17:00 are sent inside the left-to-right marks of 009 FR-037, not written here.

All lines are approved by the founder (2026-12-25), including the versions added after the first mockup.

## Verified payer · Monthly tuition (068 draft)

[068 FR-024–029](../../068-tuition/spec.md) adds the category «تذكيرات الرسوم الدراسية». The examples below use January 2027. Use the actual billing month and school date preferences.

- Push title — school name.
- Inbox line, push body, email subject and heading — نرجو زيارة مكتب المالية بالمدرسة لتسديد رسوم جانفي 2027.
- Email details — المدرسة = مدرسة النور النموذجية · الشهر = جانفي 2027.
- Button — «فتح كشف الحساب» opens the signed-in school statement.
- Footer — «يمكنك إيقاف رسائل التذكير بالرسوم الدراسية من تفضيلات التنبيهات.» Link «تفضيلات التنبيهات» to the school role’s preferences. Keep «بدعم من منبتنا».

Omit pupil names, amounts, contacts and adjustment reasons. This category defaults to email on, so its footer makes no claim that the payer enabled it manually.

## Guardian

### 1. Urgent presence request sent or reminded (طلبات الحضور العاجلة)

- approved: طلب عاجل: نرجو حضوركم للمدرسة من أجل سلمى
- details: التلميذ = سلمى بن علي · الوقت = اليوم 10:40 · المكان = مكتب الإدارة
- approved, reminder: تذكير عاجل: ما زلنا ننتظر حضوركم من أجل سلمى

### 2. Urgent presence request cancelled (طلبات الحضور العاجلة)

- approved: أُلغي طلب الحضور الخاص بسلمى، لا حاجة للمجيء
- details: التلميذ = سلمى بن علي · الوقت = اليوم 11:05

### 3. Urgent notice, its correction or reminder (الإعلانات الضرورية)

- approved: إعلان ضروري: إغلاق المدرسة غدًا. يُرجى تأكيد الاطلاع
- details: العنوان = إغلاق المدرسة غدًا · من = الإدارة
- approved, correction: تصحيح إعلان ضروري: إغلاق المدرسة غدًا. يُرجى تأكيد الاطلاع من جديد
- approved, reminder: تذكير: لم تؤكّدوا بعد الاطلاع على «إغلاق المدرسة غدًا»

### 4. Activity date/time changed or activity cancelled (الإعلانات الضرورية)

- approved: تغيّر موعد «الرحلة إلى المكتبة» إلى السبت 16 يناير
- details: التلميذ = سلمى بن علي · النشاط = الرحلة إلى المكتبة · كان = السبت 9 يناير، 09:00 · صار = السبت 16 يناير، 09:00
- approved, cancelled: أُلغي نشاط «الرحلة إلى المكتبة» المقرّر السبت 9 يناير

### 5. Other notice, its correction or reminder (إعلانات المدرسة)

- approved: إعلان جديد: اجتماع أولياء الأمور
- details: العنوان = اجتماع أولياء الأمور · من = الإدارة
- approved, correction: تصحيح إعلان: اجتماع أولياء الأمور
- approved, reminder: تذكير بإعلان: اجتماع أولياء الأمور

### 6. Non-urgent presence request or reminder (إعلانات المدرسة)

- approved: المدرسة تطلب حضوركم هذا الأسبوع بخصوص سلمى
- details: التلميذ = سلمى بن علي · التاريخ = قبل الخميس 14 يناير · المكان = مكتب الإدارة
- approved, reminder: تذكير: المدرسة تطلب حضوركم بخصوص سلمى قبل الخميس 14 يناير

### 7. Extra session published, changed or cancelled (إعلانات المدرسة)

- approved: حصة إضافية لسلمى: الأربعاء 13 يناير على 16:00
- details: التلميذ = سلمى بن علي · المجموعة = فوج الهدى · التاريخ = الأربعاء 13 يناير · الوقت = 16:00–17:00 · القاعة = القاعة 2
- approved, changed: تغيّر موعد الحصة الإضافية لسلمى: الخميس 14 يناير على 16:00
- approved, cancelled: أُلغيت الحصة الإضافية لسلمى يوم الأربعاء 13 يناير

### 8. Session cancelled (families ticked) or restored (إعلانات المدرسة)

- approved: أُلغيت حصة سلمى اليوم على 16:00
- details: التلميذ = سلمى بن علي · المجموعة = فوج الهدى · التاريخ = اليوم · الوقت = 16:00–17:00
- approved, restored: عادت حصة سلمى اليوم على 16:00 إلى موعدها

### 9. Activity invitation or reminder (إعلانات المدرسة)

- approved: دعوة لسلمى: «الرحلة إلى المكتبة» السبت 9 يناير
- details: التلميذ = سلمى بن علي · النشاط = الرحلة إلى المكتبة · التاريخ = السبت 9 يناير · الوقت = 09:00–12:00
- approved, reminder: تذكير: بانتظار ردّكم على دعوة «الرحلة إلى المكتبة»

### 10. Asked to supervise an activity (إعلانات المدرسة)

- approved: طُلب منكم المرافقة في «الرحلة إلى المكتبة»
- details: النشاط = الرحلة إلى المكتبة · التاريخ = السبت 9 يناير · الوقت = 09:00–12:00
- approved, changed, for supervisors: تغيّر موعد «الرحلة إلى المكتبة» الذي ترافقون فيه إلى السبت 16 يناير
- approved, cancelled, for supervisors: أُلغي نشاط «الرحلة إلى المكتبة» الذي كنتم سترافقون فيه

### 11. Child absence or lateness released (الحضور)

- approved: سُجّل تأخّر سلمى عن حصة اليوم
- details: التلميذ = سلمى بن علي · المجموعة = فوج الهدى · التاريخ = اليوم · الوقت = حصة 08:00 · الحالة = متأخّرة
- approved, absence: سُجّل غياب سلمى عن حصة اليوم

### 12. Child arrival scan (الحضور)

- approved: وصلت سلمى إلى المدرسة على 07:52
- details: التلميذ = سلمى بن علي · التاريخ = اليوم · الوقت = 07:52

### 13. Progress saved for the child (15 min group) (تقدم التلميذ)

- approved: تحديث جديد في متابعة سلمى: حفظ ومراجعة
- details: التلميذ = سلمى بن علي · الجديد = استظهار، وتكليف للمراجعة · الأستاذ(ة) = الأستاذة مريم

### 14. Behaviour note delivered, corrected or reminded (ملاحظات المعلّمين)

- approved: ملاحظة جديدة من الأستاذة مريم حول سلمى
- details: التلميذ = سلمى بن علي · الأستاذ(ة) = الأستاذة مريم · التاريخ = اليوم · المطلوب = يُرجى تأكيد الاطلاع

### 15. Note author replies to your reply (ملاحظات المعلّمين)

- approved: ردّت الأستاذة مريم على رسالتكم حول سلمى
- details: التلميذ = سلمى بن علي · الأستاذ(ة) = الأستاذة مريم
- approved, correction: تصحيح ملاحظة الأستاذة مريم حول سلمى. يُرجى تأكيد الاطلاع
- approved, reminder: تذكير: لم تؤكّدوا بعد الاطلاع على ملاحظة حول سلمى

### 16. Reply in a private thread (الرسائل الخاصة)

- approved: ردّ جديد من الإدارة على «طلب شهادة مدرسية»
- details: العنوان = طلب شهادة مدرسية · من = الإدارة

### 17. New conversation post (المحادثات)

- approved: رسالة جديدة في محادثة «فوج الهدى»
- details: المحادثة = فوج الهدى · من = الأستاذة مريم

### 18. Decision on your suggestion (الاقتراحات)

- approved: صدر قرار بخصوص اقتراحكم: اعتُمد
- details: العنوان = توقيت خروج المساء · القرار = اعتُمد
- approved, deferred: صدر قرار بخصوص اقتراحكم: أُجّل

## Teacher

### 19. Cover decided or changed (الغياب والتعويض)

- approved: تعويض: حصة فوج الهدى غدًا 16:00
- details: المجموعة = فوج الهدى · التاريخ = غدًا · الوقت = 16:00–17:00 · القاعة = القاعة 2 · المعوِّض = الأستاذ يوسف · الغائب = الأستاذة مريم
- approved, changed: تغيّر التعويض: حصة فوج الهدى غدًا 16:00
- approved, cancelled: أُلغي التعويض: حصة فوج الهدى غدًا 16:00

### 20. Your absence confirmed or withdrawn (الغياب والتعويض)

- approved: تم تأكيد غيابكم يوم 13 يناير
- details: التاريخ = الأربعاء 13 يناير · الحالة = مؤكَّد
- approved, withdrawn: سُحب غيابكم المسجّل يوم 13 يناير

### 21. Office cancels or restores your session (الغياب والتعويض)

- approved: ألغت الإدارة حصتكم مع فوج الهدى اليوم 16:00
- details: المجموعة = فوج الهدى · التاريخ = اليوم · الوقت = 16:00–17:00
- approved, restored: أعادت الإدارة حصتكم مع فوج الهدى اليوم 16:00

### 22. Register reminder from the office (تذكيرات سجل الحضور)

- approved: تذكير: سجل حضور فوج الهدى لم يُملأ بعد
- details: المجموعة = فوج الهدى · التاريخ = اليوم · الوقت = حصة 08:00

### 23. Someone else adds, changes or cancels your extra session (الحصص الإضافية)

- approved: أضافت الإدارة حصة إضافية لكم: 13 يناير 16:00
- details: المجموعة = فوج الهدى · التاريخ = الأربعاء 13 يناير · الوقت = 16:00–17:00 · القاعة = القاعة 2
- approved, changed: غيّرت الإدارة حصتكم الإضافية: 14 يناير 16:00
- approved, cancelled: ألغت الإدارة حصتكم الإضافية يوم 13 يناير

### 24. Your behaviour note acknowledged or replied to (ملاحظات المعلّمين)

- approved: ردّ وليّ أمر سلمى على ملاحظتكم
- details: التلميذ = سلمى بن علي · من = وليّ الأمر
- approved, direction replies: ردّت الإدارة على ملاحظتكم حول سلمى

### 25. Notice addressed to staff (urgent) (الإعلانات الضرورية)

- approved: إعلان ضروري للطاقم: تغيير مواقيت الغد
- details: العنوان = تغيير مواقيت الغد · من = الإدارة

### 26. Notice addressed to staff (إعلانات المدرسة)

- approved: إعلان جديد للطاقم: اجتماع الأساتذة
- details: العنوان = اجتماع الأساتذة · من = الإدارة

### 27. Thread reply (الرسائل الخاصة)

- approved: ردّ جديد من وليّ أمر على «مواعيد المراجعة»
- details: العنوان = مواعيد المراجعة · من = وليّ أمر

### 28. New conversation post (المحادثات)

- approved: رسالة جديدة في محادثة «الأساتذة»
- details: المحادثة = الأساتذة · من = الأستاذ يوسف

### 29. Decision on your suggestion (الاقتراحات)

- approved: صدر قرار بخصوص اقتراحكم: أُجّل
- details: العنوان = تجهيز القاعة 2 · القرار = أُجّل
- approved, adopted: صدر قرار بخصوص اقتراحكم: اعتُمد

## Director / administrator

### 30. Teacher absence reported (الغياب والتعويض)

- approved: غياب الأستاذة مريم يوم 13 يناير: حصتان تحتاجان تعويضًا
- details: الغائب = الأستاذة مريم · التاريخ = الأربعاء 13 يناير · الحصص = حصتان

### 31. Teacher cancels their own session (الغياب والتعويض)

- approved: ألغى الأستاذ يوسف حصة فوج الهدى اليوم 16:00
- details: الأستاذ(ة) = الأستاذ يوسف · المجموعة = فوج الهدى · التاريخ = اليوم · الوقت = 16:00–17:00

### 32. Urgent request unanswered or "call me" (طلبات الحضور العاجلة)

- approved: لا ردّ على طلب الحضور العاجل الخاص بسلمى: يلزم الاتصال
- details: التلميذ = سلمى بن علي · الوقت = أُرسل 10:40
- approved, guardian asks for a call: وليّ أمر سلمى يطلب الاتصال به بخصوص طلب الحضور العاجل

### 33. Teacher adds, edits or cancels an extra session (الحصص الإضافية)

- approved: أضافت الأستاذة مريم حصة إضافية: 13 يناير 16:00
- details: الأستاذ(ة) = الأستاذة مريم · المجموعة = فوج الهدى · التاريخ = الأربعاء 13 يناير · الوقت = 16:00–17:00
- approved, edited: غيّرت الأستاذة مريم الحصة الإضافية: 14 يناير 16:00
- approved, cancelled: ألغت الأستاذة مريم الحصة الإضافية يوم 13 يناير

### 34. Behaviour note sent to the direction, or family reply (ملاحظات المعلّمين)

- approved: أرسلت الأستاذة مريم ملاحظة إلى الإدارة حول سلمى
- details: التلميذ = سلمى بن علي · الأستاذ(ة) = الأستاذة مريم
- approved, family reply: ردّ وليّ أمر على ملاحظة حول سلمى

### 35. New suggestion (directors only, 15 min group) (الاقتراحات)

- approved: اقتراحان جديدان بانتظار المراجعة
- details: العدد = 2

### 36. New enquiry to assign, or thread assigned to you (الرسائل الخاصة)

- approved: استفسار جديد من وليّ أمر: «طلب شهادة مدرسية»
- details: العنوان = طلب شهادة مدرسية · من = وليّ أمر
- approved, assigned to you: أُسند إليكم استفسار: «طلب شهادة مدرسية»

### 37. Notice addressed to staff (urgent) (الإعلانات الضرورية)

- approved: إعلان ضروري للطاقم: تغيير مواقيت الغد
- details: العنوان = تغيير مواقيت الغد · من = الإدارة

### 38. Notice addressed to staff (إعلانات المدرسة)

- approved: إعلان جديد للطاقم: اجتماع الأساتذة
- details: العنوان = اجتماع الأساتذة · من = الإدارة

### 39. New conversation post (المحادثات)

- approved: رسالة جديدة في محادثة «الأساتذة»
- details: المحادثة = الأساتذة · من = الأستاذ يوسف

## Other forms: untitled, gender, counts

Approved by the founder (2026-12-25). They fill in untitled items, the other gender and Arabic counts; آدم and يوسف are example male names. Where a row has no draft, its approved line needs no other form. An untitled item also drops the العنوان detail (rows 18 and 29 need no other line). Detail labels and statuses follow the person's gender; «التلميذ» stays as approved. French and English are written with the catalog keys.

### Row 3

- approved, no title: إعلان ضروري من الإدارة. يُرجى تأكيد الاطلاع
- approved, no title, correction: تصحيح إعلان ضروري من الإدارة. يُرجى تأكيد الاطلاع من جديد
- approved, no title, reminder: تذكير: لم تؤكّدوا بعد الاطلاع على إعلان ضروري من الإدارة

### Row 5

- approved, no title: إعلان جديد من الإدارة
- approved, no title, correction: تصحيح إعلان من الإدارة
- approved, no title, reminder: تذكير بإعلان من الإدارة

### Row 11

- approved, male form, status: متأخّر (غائب)

### Row 12

- approved, male form: وصل آدم إلى المدرسة على 07:52

### Row 15

- approved, male form: ردّ الأستاذ يوسف على رسالتكم حول آدم

### Row 16

- approved, no title: ردّ جديد من الإدارة في الرسائل الخاصة

### Row 19

- approved, male form / female, detail labels: المعوِّضة · الغائب

### Row 25

- approved, no title: إعلان ضروري للطاقم من الإدارة

### Row 26

- approved, no title: إعلان جديد للطاقم من الإدارة

### Row 27

- approved, no title: ردّ جديد من وليّ أمر في الرسائل الخاصة

### Row 30

- approved, male form: غياب الأستاذ يوسف يوم 13 يناير: حصتان تحتاجان تعويضًا
- approved, count 0: غياب الأستاذة مريم يوم 13 يناير: لا حصص تحتاج تعويضًا
- approved, count 1: غياب الأستاذة مريم يوم 13 يناير: حصة واحدة تحتاج تعويضًا
- approved, count 3–10: غياب الأستاذة مريم يوم 13 يناير: 3 حصص تحتاج تعويضًا
- approved, count 11–99: غياب الأستاذة مريم يوم 13 يناير: 11 حصة تحتاج تعويضًا
- approved, count 100+: غياب الأستاذة مريم يوم 13 يناير: 100 حصة تحتاج تعويضًا

### Row 31

- approved, female form: ألغت الأستاذة مريم حصة فوج الهدى اليوم 16:00

### Row 33

- approved, male form: أضاف الأستاذ يوسف حصة إضافية: 13 يناير 16:00
- approved, male form, edited: غيّر الأستاذ يوسف الحصة الإضافية: 14 يناير 16:00
- approved, male form, cancelled: ألغى الأستاذ يوسف الحصة الإضافية يوم 13 يناير

### Row 34

- approved, male form: أرسل الأستاذ يوسف ملاحظة إلى الإدارة حول آدم

### Row 35

- approved, count 1: اقتراح جديد بانتظار المراجعة
- approved, count 3–10: 3 اقتراحات جديدة بانتظار المراجعة
- approved, count 11–99: 11 اقتراحًا جديدًا بانتظار المراجعة
- approved, count 100+: 100 اقتراح جديد بانتظار المراجعة

### Row 36

- approved, no title: استفسار جديد من وليّ أمر بانتظار الإسناد
- approved, no title, assigned to you: أُسند إليكم استفسار من وليّ أمر

### Row 37

- approved, no title: إعلان ضروري للطاقم من الإدارة

### Row 38

- approved, no title: إعلان جديد للطاقم من الإدارة
