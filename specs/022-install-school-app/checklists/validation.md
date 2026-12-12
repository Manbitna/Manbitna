# School installation validation

Baseline at 5454f74 uses one generic manifest and Apple touch icon. The 014 router
directs signed-out visitors to sign-in and active members to home or the role chooser.
The automated harness uses the fictional Sidr and Nour schools on separate origins
with a disposable database. See [the validation guide](../quickstart.md).

## Automated evidence · 2026-12-12

- The brand check and 14 inventory tests passed on Linux. All eight palettes have
  192 and 512 px PNG tiles. The generic manifest and touch icon are unchanged.
  The token generator rebuilt only the component bundle. All 13 i18n tests passed.
- Windows with disposable PostgreSQL 17 and required database checks passed the
  21 targeted access tests, including host and request context, substitute expiry,
  ended links, payer separation and tuition visibility. Tests use fictional data.
- The school router checks cover unauthenticated GET and HEAD, an incorrect Host,
  wrong and closed schools, an attempted write, changed artwork, missing icons,
  home and account discovery, role loss, expired sessions and local sign-out.
  For suspended schools the test compares access with the ordinary web route.
  The 24 sign-in and school-route tests, 7 navigation tests, 22 HTTP tests, 10 design
  tests and 2 icon unit tests passed. Four existing database tests reported delayed
  database cleanup on Windows. The disposable cluster was stopped and removed.
- Playwright ran the rendered Askama fragment with the actual scripts and styles
  on localhost in headless Windows Chrome, Edge and a phone profile. All 17 applicable
  checks passed. Seven skipped cases belong to the opposite device type. Prompt and
  standalone events were simulated. Reviewed the Arabic disclosure with mixed-script
  branding. This is separate from school staff acceptance.
- The installation script measured 1,249 bytes gzip. The largest tested home script
  set measured 25,411 bytes including htmx, below 30 KiB. Measurements use the LF
  source shipped by the Linux build. The tokens budget passed on an LF export of
  the staged Git tree. On a CRLF checkout the unchanged attendance script exceeded
  its own limit by 21 compressed bytes.

## CI evidence · implementation b56cf52

All 22 jobs passed in [run 48972161556](https://github.com/Manbitna/Manbitna/actions/runs/48972161556).

- T019 · [All 475 access tests passed with none skipped](https://github.com/Manbitna/Manbitna/actions/runs/48972161556/job/150625215192).
  `students_family_isolation` refused an unrelated child and a sibling under another
  payer. `attendance_cover_access` revoked substitute access and `inbox_access`
  denied publication after a cover grant expired. The [router suite](https://github.com/Manbitna/Manbitna/actions/runs/48972161556/job/150625215433)
  checked closed hosts, role loss and signing out of Sidr while Nour stayed accessible.
- T016 and T021 · [Desktop browser tests](https://github.com/Manbitna/Manbitna/actions/runs/48972161556/job/150626312733)
  covered the simulated prompt paths, filtered RTL print batches and loading the push
  module under the root service worker. [Phone tests](https://github.com/Manbitna/Manbitna/actions/runs/48972161556/job/150626312824)
  suppressed promotion. [Offline register tests](https://github.com/Manbitna/Manbitna/actions/runs/48972161556/job/150626312730)
  covered local saving, reconnect, sign-out and expiry. These tests do not establish
  notification delivery or native install behaviour.

## Windows browser automation · 2026-12-12

Used Windows 11 25H2 build 26200, headless browsers with disposable profiles and
a local HTTPS proxy for Sidr and Nour. An isolated export of b56cf52 enabled
`router_for_origin` with school hosts in the devserver. The application code,
assets, fictional fixture schools and dev mailer came from that export. The test
certificate was pinned only in those profiles. No system trust changes were needed.

| Test | Chrome 156.0.8078.47 | Edge 159.0.4402.55 |
| --- | --- | --- |
| T011 · school sign-in, both manifests, browser installability errors | Both schools signed in, no errors | Both schools signed in, no errors |
| T016 · choose Later, reload, retry from account | Both schools passed | Both schools passed |
| T011 · browser registration and standalone return | Both registered and reopened after browser restart with standalone selected | Both registered. Automated launch timed out |
| T019 · ten alternating app launches | 10 correct destinations, 0 wrong | No completed sequence |

The browser automation used the DevTools PWA commands. Chrome's first automated
launch reported browser display mode. Explicitly selecting standalone mode with
`PWA.changeAppUserSettings` produced standalone windows with promotion hidden.
Edge returned no page within 30 seconds for `PWA.launch`. Opening the current page
in the app also failed to produce a standalone window in the observed interval.
Check both default launch modes using the normal installation menus and icons.
Neither automated run measures human setup time or native prompt cancellation.

- **T011 and T019** · In one Chrome profile, the five Sidr landings were administrator
  home, administrator home, sign-in, role chooser and guardian home. Each intervening
  Nour launch reached its teacher home. Signing out of Sidr also sent a browser
  request for its protected home to sign-in. The next Sidr sign-in offered both
  roles. Switching from teacher to guardian worked. Revoking the teacher membership
  then gave HTTP 403 for teacher home. After the ten launches, expiring both sessions
  returned each app to its own sign-in.
- **T021** · In Chrome standalone mode, followed visible controls to a student record,
  back to the directory, through print preparation and back home. The print view hid
  the print button. The browser saved a 25,182-byte A4 PDF with a valid PDF header.
  In a separate installed teacher session, marking remaining pupils while offline
  showed `saved_local`. Reconnecting gave HTTP 200 on sync and state `sent`.
  Both schools activated independent root service workers and served the push
  module with HTTP 200. No notification was sent.
- **T021** · In three fresh Chrome Pixel 7 contexts, the teacher's next session
  became visible in 496, 533 and 543 ms. Promotion stayed hidden after load.
  Used the repository slow-4G profile with 150 ms latency, 1.6 Mbit/s down,
  750 kbit/s up and 4× CPU slowdown. This local visibility check covers one
  interaction target. Full usability on a deployed low-end phone remains open.
- **T021** · PostgreSQL 17 `pg_stat_statements` counted ten school identity calls
  per ten requests in each row below. A second run counted all application-role
  statements. Idle controls showed zero. Redirects were not followed. Each resource
  can also perform one logo-store read when a suitable object key is present.

| Resource | Artwork | HTTP | School lookups / requests | All SQL calls / requests |
| --- | --- | --- | --- | --- |
| `/school.webmanifest` | Palette fallback | 200 | 10 / 10 | 10 / 10 |
| `/school.webmanifest` | School PNG | 200 | 10 / 10 | 10 / 10 |
| `/school-touch.png` | Palette fallback | 302 | 10 / 10 | 10 / 10 |
| `/school-touch.png` | School PNG | 302 | 10 / 10 | 10 / 10 |

## Physical tests

| Computer | Browser | Install and retry | Quit and return | Two schools |
| --- | --- | --- | --- | --- |
| Windows | Edge | Pending | Pending | Pending |
| Windows | Chrome | Pending | Pending | Pending |
| macOS | Edge | Pending | Pending | Pending |
| macOS | Chrome | Pending | Pending | Pending |
| macOS 14+ | Safari | Pending | Pending | Pending |

Record browser and OS versions, times and anonymous results only. The physical checks
require two authorised HTTPS fixture school hosts. Do not use real school data.

## Release evidence outstanding

- The supplied test school redirected to sign-in and served it with HTTP 200.
  Both installation resources returned HTTP 404 on 2026-12-12. Verify both
  resources on a build containing 022 before provisioning another test school.
- T011, T016 and T019 still need the physical matrix, including native cancellation,
  blocked setup, timed installation, default launch mode and two-school isolation.
- T021 still needs hands-on shared-computer sign-out, external navigation, print,
  save, downloads where available, offline attendance and actual push delivery.
  Measure deployed Worker CPU, database trips, subrequests and slow-mobile usability.
- Obtain Arabic-speaking school staff review and run the five-person next-day trial.

## T022 · ورقة المراجعة والتجربة

لم ترد نتائج التجربة بعد. استخدم مدرستين وهميّتين وحسابات تجريبيّة فقط. لا تسجّل أسماء
المشاركين أو عناوين البريد أو رموز الدخول.

**مراجعة النص مع موظّفي المدرسة** — اعرض تعليمات التثبيت على الصفحة الرئيسية
وصفحة الحساب. اسأل «ماذا تفعل إذا لم يظهر زرّ التثبيت؟» و«إذا كان الحاسوب
مشتركًا، ماذا تفعل قبل أن تغادر؟». سجّل أي عبارة غير واضحة وما فهمه الموظّف
عن إغلاق النافذة وتسجيل الخروج من التطبيق والمتصفّح. نتيجة المراجعة بانتظار الموظّفين.

**اليوم الأول** — ساعد كل مشارك مرّة واحدة على إعداد المدرسة المخصّصة له.
أغلق النوافذ قبل عودته في اليوم التالي.

**اليوم التالي** — قل فقط «افتح مدرسة [اسم المدرسة] على هذا الحاسوب».
ابدأ التوقيت عند انتهاء الطلب، وأوقفه عند ظهور صفحة الدخول أو اختيار الدور
أو الصفحة الرئيسية للمدرسة المطلوبة. سجّل أي مساعدة أو بحث أو استخدام رابط
أو كتابة عنوان. إذا ظهرت مدرسة خاطئة، أوقف الاختبار وسجّل الواقعة دون بيانات شخصية.

| المشارك | المدرسة المطلوبة | الزمن بالثواني | المدرسة والصفحة التي ظهرت | مساعدة أو بحث أو رابط أو عنوان؟ | نجاح |
| --- | --- | --- | --- | --- | --- |
| ١ | — | — | — | — | — |
| ٢ | — | — | — | — | — |
| ٣ | — | — | — | — | — |
| ٤ | — | — | — | — | — |
| ٥ | — | — | — | — | — |

لم تُسجّل أي محاولة بعد. يتحقّق معيار SC-001 إذا وصل أربعة من خمسة على الأقل
إلى المدرسة الصحيحة خلال ٣٠ ثانية دون مساعدة أو بحث أو رابط أو كتابة عنوان.
