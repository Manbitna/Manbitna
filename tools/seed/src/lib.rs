//! The fictional fixture schools (feature 001 T014, research R14, quickstart Setup).
//!
//! ```text
//! مدرسة السدر   sidr  palette sidr, Readex Pro, Africa/Algiers, DZD, Fri-Sat weekend, Western
//!               digits, Maghreb months, Gregorian + Hijri.
//! مدرسة النور   nour  palette nour, Rubik, Europe/Paris, EUR, Sat-Sun weekend, Arabic-Indic
//!               digits, Mashreq months.
//! ```
//!
//! People: a director per school; Amina (teacher and guardian at Sidr, one person with two
//! memberships); Yusuf (staff in both schools: administrator at Sidr, teacher at Nour, one account);
//! a platform operator (an account, not a school role). Each school also has a pending invitation
//! and an expired support grant, so every tenant table holds rows of both schools.
//!
//! Everything here is invented: names, `example.test` addresses and invitation tokens. The tokens
//! are not secrets. Loading is idempotent: a database that already holds the Sidr fixture is left
//! alone.
//!
//! The rows are written as `manbitna_owner`. Row-level security is forced on the owner too, so each
//! school's transaction sets that school's context first, as the application would.

pub mod attendance;
pub mod demo;
pub mod scheduling;
pub mod students;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

/// The stored hash of a token in wire form: SHA-256 of the 32 decoded bytes (data-model.md "Token
/// convention"). `None` when the text is not 32 bytes of base64url without padding.
pub fn token_hash(token: &str) -> Option<[u8; 32]> {
    let bytes = URL_SAFE_NO_PAD.decode(token).ok()?;
    (bytes.len() == 32).then(|| Sha256::digest(&bytes).into())
}

/// Fixed ids so tests and demos can name fixture rows. UUIDv7-shaped (version nibble 7).
pub mod ids {
    use uuid::Uuid;

    const fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0000 | n)
    }

    pub const SIDR: Uuid = id(0x0101);
    pub const NOUR: Uuid = id(0x0102);

    pub const ACCOUNT_SIDR_DIRECTOR: Uuid = id(0x1001);
    pub const ACCOUNT_NOUR_DIRECTOR: Uuid = id(0x1002);
    pub const ACCOUNT_AMINA: Uuid = id(0x1003);
    pub const ACCOUNT_YUSUF: Uuid = id(0x1004);
    pub const ACCOUNT_OPERATOR: Uuid = id(0x1005);

    pub const PERSON_SIDR_DIRECTOR: Uuid = id(0x2001);
    pub const PERSON_SIDR_AMINA: Uuid = id(0x2002);
    pub const PERSON_SIDR_YUSUF: Uuid = id(0x2003);
    pub const PERSON_SIDR_SALMA: Uuid = id(0x2004);
    pub const PERSON_NOUR_DIRECTOR: Uuid = id(0x2011);
    pub const PERSON_NOUR_YUSUF: Uuid = id(0x2012);
    pub const PERSON_NOUR_HUDA: Uuid = id(0x2013);

    pub const MEMBERSHIP_SIDR_DIRECTOR: Uuid = id(0x3001);
    pub const MEMBERSHIP_SIDR_AMINA_TEACHER: Uuid = id(0x3002);
    pub const MEMBERSHIP_SIDR_AMINA_GUARDIAN: Uuid = id(0x3003);
    pub const MEMBERSHIP_SIDR_YUSUF: Uuid = id(0x3004);
    pub const MEMBERSHIP_SIDR_SALMA_INVITED: Uuid = id(0x3005);
    pub const MEMBERSHIP_NOUR_DIRECTOR: Uuid = id(0x3011);
    pub const MEMBERSHIP_NOUR_YUSUF: Uuid = id(0x3012);
    pub const MEMBERSHIP_NOUR_HUDA_INVITED: Uuid = id(0x3013);

    pub const INVITATION_SIDR: Uuid = id(0x4001);
    pub const INVITATION_NOUR: Uuid = id(0x4011);
    /// Fictional invitation tokens, in the wire form of the token convention (data-model.md
    /// "Token convention"): 32 bytes, base64url without padding. Their SHA-256 is stored. Not
    /// secrets. The links are `/i/{token}`; `seed fixtures` prints them.
    pub const INVITATION_TOKEN_SIDR: &str = "Zml4dHVyZS1zaWRyLXNhbG1hLWludml0ZS0wMDAwMDE";
    pub const INVITATION_TOKEN_NOUR: &str = "Zml4dHVyZS1ub3VyLWh1ZGEtaW52aXRlLTAwMDAwMDE";

    pub const SUPPORT_GRANT_SIDR: Uuid = id(0x6001);
    pub const SUPPORT_GRANT_NOUR: Uuid = id(0x6011);
    pub const CAMPUS_SIDR: Uuid = id(0x7001);
    pub const CAMPUS_NOUR: Uuid = id(0x7011);
}

pub const SIDR_DIRECTOR_EMAIL: &str = "director@sidr.example.test";
pub const NOUR_DIRECTOR_EMAIL: &str = "director@nour.example.test";
pub const AMINA_EMAIL: &str = "amina@example.test";
pub const YUSUF_EMAIL: &str = "yusuf@example.test";
pub const OPERATOR_EMAIL: &str = "operator@example.test";

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

struct SchoolRow {
    id: Uuid,
    slug: &'static str,
    name_ar: &'static str,
    name_latin: &'static str,
    timezone: &'static str,
    currency: &'static str,
    weekend_days: Vec<i16>,
    digit_system: &'static str,
    month_names: &'static str,
    calendar_display: &'static str,
    enabled_languages: Vec<&'static str>,
    phone_region: &'static str,
    palette_id: &'static str,
    typeface: &'static str,
    campus_id: Uuid,
    campus_name: &'static str,
}

struct PersonRow {
    id: Uuid,
    name_ar: &'static str,
    name_latin: &'static str,
    email: &'static str,
}

struct MembershipRow {
    id: Uuid,
    person_id: Uuid,
    account_id: Option<Uuid>,
    role: &'static str,
    status: &'static str,
}

/// Which step groups to leave out. `skip` names them as `--skip` does (`scheduling`).
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub skip: Vec<String>,
    /// Also publish the school timetables (003 T090), with their sessions. Off by default: the access suites
    /// build their own timetables on an empty one; `seed fixtures` and the devserver turn it on.
    pub timetable: bool,
    /// A `postgres://` URL of the `manbitna_app` role on the same database. The timetable step publishes
    /// through it, as a real request does, so row-level security scopes it to one school. Without it
    /// the URL is derived from the owner's (same host, port and database, user `manbitna_app`, no
    /// password), which suits CI, the devserver and the local demo.
    pub app_url: Option<String>,
    /// Also load the 004 fixtures (`seed fixtures --with-attendance`, feature 004 T039 to T041): the cover
    /// coordinator, the people who sign in for the attendance scenarios and the per-school settings. Needs the
    /// 003 scheduling step. Off by default, so the other suites see the 001 to 003 fixtures unchanged, and
    /// idempotent: it also applies to a database whose fixtures are already loaded.
    pub attendance: bool,
}

impl Options {
    fn skips(&self, step: &str) -> bool {
        self.skip.iter().any(|s| s == step)
    }
}

/// Loads the fixtures. Returns false when they were already there.
pub async fn fixtures(client: &mut Client) -> Result<bool> {
    fixtures_with(client, &Options::default()).await
}

/// Loads the fixtures except the step groups in `options.skip`. Returns false when they were
/// already there (the 004 step, when asked for, is applied either way and counts on its own).
pub async fn fixtures_with(client: &mut Client, options: &Options) -> Result<bool> {
    let present = client
        .query_one(
            "SELECT EXISTS (SELECT FROM public.schools WHERE slug = 'sidr')",
            &[],
        )
        .await?
        .get::<_, bool>(0);
    let mut changed = false;
    if !present {
        load_base(client, options).await?;
        changed = true;
    }
    if options.attendance {
        if options.skips(scheduling::STEP) {
            return Err(
                "--with-attendance needs the 003 scheduling fixtures: do not skip them".into(),
            );
        }
        changed |= attendance::load(client).await?;
    }
    Ok(changed)
}

/// The 001, 002 and 003 fixtures, into an empty database.
async fn load_base(client: &mut Client, options: &Options) -> Result<()> {
    let tx = client.transaction().await?;
    accounts(&tx).await?;
    tx.commit().await?;

    // مدرسة السدر
    let tx = client.transaction().await?;
    school(
        &tx,
        &SchoolRow {
            id: ids::SIDR,
            slug: "sidr",
            name_ar: "مدرسة السدر",
            name_latin: "Sidr School",
            timezone: "Africa/Algiers",
            currency: "DZD",
            weekend_days: vec![5, 6],
            digit_system: "latn",
            month_names: "maghreb",
            calendar_display: "both",
            enabled_languages: vec!["ar", "fr"],
            phone_region: "DZ",
            palette_id: "sidr",
            typeface: "readex_pro",
            campus_id: ids::CAMPUS_SIDR,
            campus_name: "المقر الرئيسي",
        },
        &[
            PersonRow {
                id: ids::PERSON_SIDR_DIRECTOR,
                name_ar: "ليلى بن علي",
                name_latin: "Leila Benali",
                email: SIDR_DIRECTOR_EMAIL,
            },
            PersonRow {
                id: ids::PERSON_SIDR_AMINA,
                name_ar: "أمينة بوزيد",
                name_latin: "Amina Bouzid",
                email: AMINA_EMAIL,
            },
            PersonRow {
                id: ids::PERSON_SIDR_YUSUF,
                name_ar: "يوسف مراد",
                name_latin: "Yusuf Mourad",
                email: YUSUF_EMAIL,
            },
            PersonRow {
                id: ids::PERSON_SIDR_SALMA,
                name_ar: "سلمى قاسم",
                name_latin: "Salma Kassem",
                email: "salma@example.test",
            },
        ],
        &[
            MembershipRow {
                id: ids::MEMBERSHIP_SIDR_DIRECTOR,
                person_id: ids::PERSON_SIDR_DIRECTOR,
                account_id: Some(ids::ACCOUNT_SIDR_DIRECTOR),
                role: "director",
                status: "active",
            },
            MembershipRow {
                id: ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
                person_id: ids::PERSON_SIDR_AMINA,
                account_id: Some(ids::ACCOUNT_AMINA),
                role: "teacher",
                status: "active",
            },
            MembershipRow {
                id: ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
                person_id: ids::PERSON_SIDR_AMINA,
                account_id: Some(ids::ACCOUNT_AMINA),
                role: "guardian",
                status: "active",
            },
            MembershipRow {
                id: ids::MEMBERSHIP_SIDR_YUSUF,
                person_id: ids::PERSON_SIDR_YUSUF,
                account_id: Some(ids::ACCOUNT_YUSUF),
                role: "administrator",
                status: "active",
            },
            MembershipRow {
                id: ids::MEMBERSHIP_SIDR_SALMA_INVITED,
                person_id: ids::PERSON_SIDR_SALMA,
                account_id: None,
                role: "teacher",
                status: "invited",
            },
        ],
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        (
            ids::INVITATION_SIDR,
            ids::MEMBERSHIP_SIDR_SALMA_INVITED,
            "salma@example.test",
            ids::INVITATION_TOKEN_SIDR,
        ),
        ids::SUPPORT_GRANT_SIDR,
    )
    .await?;
    tx.commit().await?;

    // مدرسة النور
    let tx = client.transaction().await?;
    school(
        &tx,
        &SchoolRow {
            id: ids::NOUR,
            slug: "nour",
            name_ar: "مدرسة النور",
            name_latin: "Nour School",
            timezone: "Europe/Paris",
            currency: "EUR",
            weekend_days: vec![6, 7],
            digit_system: "arab",
            month_names: "mashreq",
            calendar_display: "gregorian",
            enabled_languages: vec!["ar", "fr"],
            phone_region: "FR",
            palette_id: "nour",
            typeface: "rubik",
            campus_id: ids::CAMPUS_NOUR,
            campus_name: "الحرم الرئيسي",
        },
        &[
            PersonRow {
                id: ids::PERSON_NOUR_DIRECTOR,
                name_ar: "كريم الحداد",
                name_latin: "Karim Haddad",
                email: NOUR_DIRECTOR_EMAIL,
            },
            PersonRow {
                id: ids::PERSON_NOUR_YUSUF,
                name_ar: "يوسف مراد",
                name_latin: "Yusuf Mourad",
                email: YUSUF_EMAIL,
            },
            PersonRow {
                id: ids::PERSON_NOUR_HUDA,
                name_ar: "هدى منصور",
                name_latin: "Huda Mansour",
                email: "huda@example.test",
            },
        ],
        &[
            MembershipRow {
                id: ids::MEMBERSHIP_NOUR_DIRECTOR,
                person_id: ids::PERSON_NOUR_DIRECTOR,
                account_id: Some(ids::ACCOUNT_NOUR_DIRECTOR),
                role: "director",
                status: "active",
            },
            MembershipRow {
                id: ids::MEMBERSHIP_NOUR_YUSUF,
                person_id: ids::PERSON_NOUR_YUSUF,
                account_id: Some(ids::ACCOUNT_YUSUF),
                role: "teacher",
                status: "active",
            },
            MembershipRow {
                id: ids::MEMBERSHIP_NOUR_HUDA_INVITED,
                person_id: ids::PERSON_NOUR_HUDA,
                account_id: None,
                role: "administrator",
                status: "invited",
            },
        ],
        ids::MEMBERSHIP_NOUR_DIRECTOR,
        (
            ids::INVITATION_NOUR,
            ids::MEMBERSHIP_NOUR_HUDA_INVITED,
            "huda@example.test",
            ids::INVITATION_TOKEN_NOUR,
        ),
        ids::SUPPORT_GRANT_NOUR,
    )
    .await?;
    tx.commit().await?;

    // Feature 002: the students and families of both schools.
    students::load(client).await?;
    // Feature 003: the calendar, and later staff, groups and the timetable.
    if !options.skips(scheduling::STEP) {
        scheduling::load(client, options.timetable, options.app_url.as_deref()).await?;
    }
    Ok(())
}

async fn accounts(tx: &Transaction<'_>) -> Result<()> {
    for (id, email, language) in [
        (ids::ACCOUNT_SIDR_DIRECTOR, SIDR_DIRECTOR_EMAIL, None),
        (ids::ACCOUNT_NOUR_DIRECTOR, NOUR_DIRECTOR_EMAIL, None),
        (ids::ACCOUNT_AMINA, AMINA_EMAIL, None),
        (ids::ACCOUNT_YUSUF, YUSUF_EMAIL, Some("fr")),
        (ids::ACCOUNT_OPERATOR, OPERATOR_EMAIL, None),
    ] {
        tx.execute(
            "INSERT INTO public.accounts (id, email, preferred_language) VALUES ($1, $2::text::citext, $3)",
            &[&id, &email, &language],
        )
        .await?;
    }
    tx.execute(
        "INSERT INTO public.platform_operators (account_id) VALUES ($1)",
        &[&ids::ACCOUNT_OPERATOR],
    )
    .await?;
    Ok(())
}

async fn school(
    tx: &Transaction<'_>,
    s: &SchoolRow,
    people: &[PersonRow],
    memberships: &[MembershipRow],
    director_membership: Uuid,
    invitation: (Uuid, Uuid, &str, &str),
    support_grant: Uuid,
) -> Result<()> {
    // The owner role has its own policy on every tenant table, so no request context is needed.
    let languages: Vec<String> = s.enabled_languages.iter().map(|l| l.to_string()).collect();
    tx.execute(
        "INSERT INTO public.schools (id, slug, name_ar, name_latin, status, timezone, currency, \
             currency_minor_units, weekend_days, digit_system, month_names, calendar_display, \
             default_language, enabled_languages, attendance_mode, phone_region, palette_id, typeface) \
         VALUES ($1, $2, $3, $4, 'active', $5, $6, 2, $7, $8::text::digit_system, $9::text::month_names, \
             $10::text::calendar_display, 'ar', $11, 'daily', $12, $13, $14)",
        &[
            &s.id, &s.slug, &s.name_ar, &s.name_latin, &s.timezone, &s.currency, &s.weekend_days,
            &s.digit_system, &s.month_names, &s.calendar_display, &languages, &s.phone_region,
            &s.palette_id, &s.typeface,
        ],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.campuses (id, school_id, name) VALUES ($1, $2, $3)",
        &[&s.campus_id, &s.id, &s.campus_name],
    )
    .await?;

    for p in people {
        db::persons::insert_person(
            tx,
            s.id,
            &db::persons::NewPerson {
                id: p.id,
                name_ar: Some(p.name_ar),
                name_latin: Some(p.name_latin),
                email: Some(p.email),
            },
        )
        .await?;
    }

    for m in memberships {
        // The director is provisioned by the platform (no creator); everyone else is created by
        // the director.
        let created_by: Option<Uuid> = (m.id != director_membership).then_some(director_membership);
        tx.execute(
            "INSERT INTO public.memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, $6::text::membership_status, DATE '2025-09-01', $7)",
            &[&m.id, &s.id, &m.person_id, &m.account_id, &m.role, &m.status, &created_by],
        )
        .await?;
    }

    // Director defaults (data-model.md Permission grant): manage_roles, tuition, contact_visibility.
    // salary_visibility is never a default.
    for permission in ["manage_roles", "tuition", "contact_visibility"] {
        tx.execute(
            "INSERT INTO public.permission_grants (id, school_id, membership_id, permission, reason) \
             VALUES (app.uuid_v7(), $1, $2, $3::text::permission, 'role default')",
            &[&s.id, &director_membership, &permission],
        )
        .await?;
    }

    let (invitation_id, membership_id, email, token) = invitation;
    tx.execute(
        "INSERT INTO public.invitations (id, school_id, membership_id, email, token_hash, expires_at, created_by) \
         VALUES ($1, $2, $3, $4::text::citext, $5, now() + interval '7 days', $6)",
        &[&invitation_id, &s.id, &membership_id, &email, &token_hash(token).ok_or("fixture token is not 32 base64url bytes")?.as_slice(), &director_membership],
    )
    .await?;

    // An expired support grant: the operator has no access at the start (quickstart V14).
    tx.execute(
        "INSERT INTO public.support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
         VALUES ($1, $2, $3, 'مساعدة في استيراد البيانات', $4, now() - interval '3 days', now() - interval '2 days')",
        &[&support_grant, &s.id, &ids::ACCOUNT_OPERATOR, &director_membership],
    )
    .await?;

    for (action, entity_type, entity_id) in [
        ("school.provisioned", "school", s.id),
        ("invitation.created", "invitation", invitation_id),
        ("support_grant.created", "support_grant", support_grant),
    ] {
        tx.execute(
            "INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, \
                 action, entity_type, entity_id, request_id) \
             VALUES ($1, 'user', NULL, $2, $3, $4, $5, app.uuid_v7())",
            &[&s.id, &director_membership, &action, &entity_type, &entity_id],
        )
        .await?;
    }
    Ok(())
}
