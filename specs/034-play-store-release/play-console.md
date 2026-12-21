# Google Play Console: what to enter

Copy-paste sheet for the first release of `com.manbitna.app`. Listing text comes from `android/fastlane/metadata/android/` (source of truth; `StoreListingTest` checks limits). Fictional data only; the reviewer code is never written here.

## Main store listing

Default language: Arabic (`ar`). Add translations French (`fr-FR`) and English (`en-US`).

### ar

**App name** (max 30): `منبتنا: إدارة المدرسة`

**Short description** (max 80):

```text
الحضور والإعلانات والرسوم والجداول لمدرستكم، في تطبيق واحد بالعربية أولًا.
```

**Full description** (max 4,000):

```text
منبتنا تطبيق لإدارة المدارس، صُمّم بالعربية أولًا ومن اليمين إلى اليسار، ويعمل أيضًا بالفرنسية والإنجليزية.

للمعلّمين
- تسجيل الحضور بلمسة واحدة لكل طالب، مع تسجيل الباقين حاضرين دفعة واحدة.
- مسح بطاقة الطالب عند المدخل أو في الحصة فيُسجَّل حضوره فورًا.
- جدول الأسبوع والحصص القادمة والمجموعات في مكان واحد.

للإدارة
- صفحة رئيسية تعرض ما يحتاج متابعتكم اليوم: سجلات حضور ناقصة، غيابات، حصص جارية.
- إعلانات إلى الأولياء والمجموعات المعنية، مع متابعة من قرأها.
- حسابات رسوم كل عائلة: المطلوب والمدفوع والمتأخر، وتسجيل الدفعات.
- الطلاب والأولياء والموظفون والمجموعات والجداول والمخزون وصندوق الاقتراحات.

للأولياء
- حضور كل ابن يومًا بيوم، والحصص القادمة، وإعلانات المدرسة.
- مراسلة المدرسة وكشف الرسوم.

بيانات كل مدرسة منفصلة عن غيرها، ولا يرى كل شخص إلا ما يخصّه حسب دوره وصلاحياته.

يتطلب التطبيق حسابًا تمنحه لكم مدرستكم.

```

### fr-FR

**App name** (max 30): `Manbitna : gestion d’école`

**Short description** (max 80):

```text
Présences, annonces, frais et emplois du temps de votre école, en une appli.
```

**Full description** (max 4,000):

```text
Manbitna est une application de gestion d’école, pensée d’abord en arabe et de droite à gauche, et disponible en français et en anglais.

Pour les enseignants
- Faites l’appel en un geste par élève, et marquez d’un coup les autres présents.
- Scannez la carte de l’élève à l’entrée ou en classe : sa présence est enregistrée.
- Emploi du temps de la semaine, séances à venir et groupes au même endroit.

Pour la direction
- Un accueil qui montre ce qui vous attend aujourd’hui : appels à compléter, absences, séances en cours.
- Des annonces aux parents et aux groupes concernés, avec le suivi de lecture.
- Les frais de chaque famille : dû, payé, en retard, et l’enregistrement des paiements.
- Élèves, familles, personnel, groupes, emplois du temps, inventaire et boîte à idées.

Pour les parents
- La présence de chaque enfant au quotidien, les prochaines séances et les annonces de l’école.
- Écrire à l’école et consulter son relevé de frais.

Les données de chaque école restent séparées, et chacun ne voit que ce que son rôle et ses droits lui permettent.

L’application demande un compte fourni par votre école.

```

### en-US

**App name** (max 30): `Manbitna: school management`

**Short description** (max 80):

```text
Attendance, notices, fees and timetables for your school, in one app.
```

**Full description** (max 4,000):

```text
Manbitna is a school management app, designed Arabic first and right to left, and also available in French and English.

For teachers
- Take the register with one tap per student, and mark everyone else present at once.
- Scan a student's card at the entrance or in class to record them present.
- The week's timetable, upcoming lessons and groups in one place.

For the school office
- A home page with what needs you today: registers to complete, absences, lessons in progress.
- Notices to the right parents and groups, with who has read them.
- Each family's fees: charged, paid and overdue, and recording payments.
- Students, families, staff, groups, timetables, inventory and a suggestion box.

For parents
- Each child's attendance day by day, upcoming lessons and school notices.
- Message the school and see your fee statement.

Each school's data is kept apart, and everyone sees only what their role and permissions allow.

The app needs an account given to you by your school.

```

### Graphics (same names in each language folder)

| Field | File |
|---|---|
| App icon 512×512 | `android/fastlane/metadata/android/<lang>/images/icon.png` |
| Feature graphic 1024×500 | `.../<lang>/images/featureGraphic.png` |
| Phone screenshots (6) | `.../<lang>/images/phoneScreenshots/1_guardian-home.png` … `6_tuition.png` |

## Store settings

| Field | Value |
|---|---|
| App or game | App |
| Category | Education |
| Tags | School management, Education |
| Contact email | privacy@manbitna.com (or a support address you read) |
| Website | https://manbitna.com |
| Privacy policy URL | https://manbitna.com/privacy |

## App content

### App access

All or some functionality is restricted. Add one set of instructions:

- Name: Store reviewer
- Username: `store-reviewer@manbitna.com`
- Password: the six digits in the GitHub repository variable `STORE_REVIEW_CODE`
- Instructions: "Enter the email, tap Send code, then type this six-digit code. No email is sent. You land as the director of a fictional demo school."

### Ads

No, the app does not contain ads.

### Content rating (IARC questionnaire)

Category: "Reference, News, or Educational" (or "All other app types"). Answer No to violence, sexual content,
language, controlled substances, gambling. User interaction: Yes, users can communicate (school notices,
conversations), moderated by the school; no sharing of location; no digital purchases.

### Target audience and content

Decision needed (see note at the end). Recommended if student accounts are only for older pupils:
age groups 18 and over plus the ages of your oldest pupils; "Appeals to children": No.

### Data safety

Data is encrypted in transit: Yes. Users can request deletion: Yes (privacy@manbitna.com, stated on
/privacy). Data shared with third parties: No (hosting, email, push and crash providers act on Manbitna's
behalf, which Google does not count as sharing). Data sold: No.

| Data type | Collected | Required | Purpose |
|---|---|---|---|
| Personal info: Name | Yes | Required | App functionality, Account management |
| Personal info: Email address | Yes | Required | App functionality, Account management |
| Personal info: Phone number | Yes | Optional | App functionality |
| Personal info: User IDs | Yes | Required | App functionality, Account management |
| Personal info: Other info (role, relationship to pupil) | Yes | Required | App functionality |
| Financial info: Other financial info (tuition charges and payments, teacher pay) | Yes | Optional | App functionality |
| Photos | Yes | Optional | App functionality (profile photos) |
| Messages: Other in-app messages | Yes | Optional | App functionality |
| App activity: Other user-generated content (attendance, notices, suggestions) | Yes | Required | App functionality |
| App info and performance: Crash logs, Diagnostics | Yes | Required | Analytics (stability only) |
| Device or other IDs (push token, device name) | Yes | Optional | App functionality |

Not collected: location, contacts, calendar, audio, files, health, web browsing, purchase history (no in-app purchases).

### Other forms

- Government apps: No. Financial features: None (the app records fees; it does not move money).
- Health apps: No. News app: No.
- Account deletion: web link https://manbitna.com/privacy (section "Your rights": write to
  privacy@manbitna.com), and in-app the same address.
