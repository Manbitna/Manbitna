# Data Model: Public website (`064-public-website`)

Feature 064 adds **zero database tables, migrations, SQL functions or persistent server state**. The public website is a stateless, read-only server-rendered view built from static catalog definitions in `crates/app/src/web/vitrine.rs` and localized strings in `locales/{ar,fr,en}.ftl`.

## View-Model Entities (`crates/app/src/web/vitrine.rs`)

### 1. `VitrinePage`

Top-level Askama template model for `templates/pages/vitrine.html`.

| Field | Type | Constraints & Rules |
|---|---|---|
| `lang` | `&'static str` | Required; one of `"ar"`, `"fr"`, `"en"` (matches route `/` -> `"ar"`, `/fr` -> `"fr"`, `/en` -> `"en"`). |
| `dir` | `&'static str` | Required; `"rtl"` when `lang == "ar"`, `"ltr"` otherwise. |
| `nonce` | `String` | Required; non-empty per-request CSP nonce from `http::request_nonce()`, placed on inline `<script type="application/ld+json">`. |
| `canonical_url` | `String` | Required; HTTPS/HTTP absolute URL built from `WebOrigin::base()` + `""` (`/`), `"/fr"`, or `"/en"`. |
| `alt_ar_url` | `String` | Required; `{origin_base}/`. |
| `alt_fr_url` | `String` | Required; `{origin_base}/fr`. |
| `alt_en_url` | `String` | Required; `{origin_base}/en`. |
| `demo_url` | `String` | Required; `https://demo.{zone}` when `WebOrigin` has a DNS zone, else `https://demo.manbitna.com`. |
| `privacy_href` | `&'static str` | Required; `"/privacy"` for `ar`, `"/privacy?lang=fr"` for `fr`, `"/privacy?lang=en"` for `en`. |
| `day_tabs` | `Vec<DesktopPreviewTab>` | Required; exact length `4` (`home`, `today`, `register`, `finance`), index `0` selected initially. |
| `progress_tabs` | `Vec<DesktopPreviewTab>` | Required; exact length `4` (`mem`, `sum`, `rep`, `rec`), index `0` selected initially. |
| `comms_tabs` | `Vec<DesktopPreviewTab>` | Required; exact length `4` (`group`, `dm`, `disc`, `pres`), index `0` selected initially. |
| `mobile_roles` | `Vec<PhoneRolePreview>` | Required; exact length `5` (`director`, `guardian`, `teacher`, `admin`, `finance`), index `0` selected initially. |
| `palettes` | `Vec<PalettePreview>` | Required; exact length `8` matching `design::PALETTES` order (`sidr`, `nour`, `zaytoun`, `rumman`, `bahr`, `layl`, `teen`, `khuzama`), `sidr` selected initially. |
| `commitments` | `Vec<CommitmentItem>` | Required; exact length `4` (`"01"`..`"04"`). |
| `faqs` | `Vec<FaqItem>` | Required; exact length `3` (all rendered closed by default per Waha 2). |

### 2. `DesktopPreviewTab`

Represents one selectable screen inside «يوم في منبتنا», «متابعة حفظ القرآن» or «التواصل».

| Field | Type | Constraints & Rules |
|---|---|---|
| `id` | `&'static str` | Required; ASCII slug unique within its tablist. |
| `label` | `String` | Required; non-empty localized Fluent string. |
| `screen` | `&'static str` | Required; asset base name under `/vitrine/screens/{screen}-light.webp` (with matching `-dark.webp`). |
| `url` | `&'static str` | Required; fictional `nour.manbitna.com` URL shown in browser frame bar. |
| `caption` | `String` | Required; non-empty localized Fluent caption. |
| `overlay` | `PreviewOverlay` | Required; enum `None`, `TodayFilters`, `FeesFilters`, or `ConversationFilters` controlling Waha 2 `.preview-layout` overlay markup. |
| `selected` | `bool` | Required; `true` only for index `0` on initial render. |

### 3. `PhoneRolePreview`

Represents one role in «منبتنا على هاتفك» paired across `iPhone` and `Android`.

| Field | Type | Constraints & Rules |
|---|---|---|
| `id` | `&'static str` | Required; one of `"director"`, `"guardian"`, `"teacher"`, `"admin"`, `"finance"`. |
| `label` | `String` | Required; non-empty localized role tab label. |
| `ios_screen` | `&'static str` | Required; mobile screen base name under `/vitrine/screens/`. |
| `ios_tone` | `&'static str` | Required; one of `"school"`, `"surface"`, `"sand"` matching top bar color in `vitrine.css`. |
| `ios_caption` | `String` | Required; non-empty localized iPhone caption and `alt` text. |
| `android_screen` | `&'static str` | Required; mobile screen base name under `/vitrine/screens/`. |
| `android_tone` | `&'static str` | Required; one of `"school"`, `"surface"`, `"sand"`. |
| `android_caption` | `String` | Required; non-empty localized Android caption and `alt` text. |
| `selected` | `bool` | Required; `true` only for index `0` on initial render. |

### 4. `PalettePreview`

Represents one of the eight curated school colour palettes in «منبتنا باسم مدرستك وهويّتها».

| Field | Type | Constraints & Rules |
|---|---|---|
| `id` | `&'static str` | Required; one of `"sidr"`, `"nour"`, `"zaytoun"`, `"rumman"`, `"bahr"`, `"layl"`, `"teen"`, `"khuzama"`. |
| `name` | `String` | Required; non-empty localized palette name from Fluent. |
| `example_url` | `&'static str` | Required; fictional school URL (`https://nour.manbitna.com`, `https://manar.manbitna.com`, etc.). |
| `screen` | `&'static str` | Required; `pal-{id}` asset base under `/vitrine/screens/`. |
| `selected` | `bool` | Required; `true` only for `"sidr"` on initial render. |

### 5. `CommitmentItem` and `FaqItem`

| Entity.field | Type | Constraints & Rules |
|---|---|---|
| `CommitmentItem.num` | `&'static str` | Required; two-digit ASCII `"01"`, `"02"`, `"03"`, `"04"` wrapped in `<bdi>`. |
| `CommitmentItem.title` | `String` | Required; non-empty localized Fluent heading. |
| `CommitmentItem.body` | `String` | Required; non-empty localized Fluent paragraph. |
| `FaqItem.question` | `String` | Required; non-empty localized Fluent summary text. |
| `FaqItem.answer` | `String` | Required; non-empty localized Fluent answer paragraph. |

## Client-Side Display State (`static/js/vitrine.js`)

- `localStorage["mb_vitrine_theme"]`: optional `"light"` or `"dark"` string (wrapped in `try/catch` for private-browsing modes). Holds no identifier or personal data; defaults to `"light"` matching the approved mockup.
