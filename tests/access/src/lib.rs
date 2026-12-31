//! Harness of the access suites (feature 001 T032).
//!
//! Each test gets a fresh database on the server named by `DATABASE_URL_OWNER`: the harness creates
//! it, runs the real migrations, loads the fixture schools and drops it afterwards. Tests then act
//! as the application does: a `manbitna_app` connection, and `app.begin_request` for any fixture
//! membership.
//!
//! - `DATABASE_URL_OWNER` unset: the suites print a skip message and pass, unless
//! - `MANBITNA_REQUIRE_DB=1` is set (CI does): then a missing database fails the suite.
//! - `MANBITNA_TEST_DEMO=1` migrates every database with `--demo` too (feature 010: the CI demo leg runs
//!   the whole suite against a demo database); [`TestDb::start_demo`] always does, and
//!   [`TestDb::write_template`] writes the demo template into it.
//! - `DATABASE_URL_APP` (optional) names the `manbitna_app` login. Without it the harness uses the
//!   owner URL's server with the user `manbitna_app` and no password.
//!
//! The owner role needs `CREATEDB`; it is only ever pointed at a throwaway server. Tests use the
//! multi-thread runtime: dropping the harness waits for the database to be dropped, which needs the
//! test's own connection tasks to keep running.

use std::io::Write as _;
use std::sync::atomic::{AtomicU32, Ordering};

use db::context::{Request, begin_request};
use seed::ids;
use sha2::{Digest, Sha256};
use tokio_postgres::config::Host;
use tokio_postgres::{Client, Config};
use uuid::Uuid;

pub use seed;

pub mod attendance;
pub mod demo;
pub mod inbox;
pub mod family;
pub mod imports;
pub mod timetable;
pub mod tuition;
pub mod fake_reach;
pub mod reach;

/// Tenant tables and the column that holds the school (`schools` is the tenant root). The fixtures
/// of `tools/seed` hold rows of both schools in every one of them, feature 002's tables included
/// (T027), so the isolation suites mean something for each.
pub const TENANT_TABLES: [(&str, &str); 34] = [
    ("schools", "id"),
    ("campuses", "school_id"),
    ("persons", "school_id"),
    ("memberships", "school_id"),
    ("invitations", "school_id"),
    ("permission_grants", "school_id"),
    ("support_grants", "school_id"),
    ("audit_events", "school_id"),
    ("students", "school_id"),
    ("student_number_counters", "school_id"),
    ("guardians", "school_id"),
    ("contact_numbers", "school_id"),
    ("guardian_links", "school_id"),
    ("student_status_changes", "school_id"),
    ("duplicate_candidates", "school_id"),
    // Feature 003: the calendar tables, which `seed::scheduling::calendar` fills in both schools.
    ("academic_years", "school_id"),
    ("terms", "school_id"),
    ("programmes", "school_id"),
    ("calendar_exceptions", "school_id"),
    ("rooms", "school_id"),
    // Feature 021: filled in both schools by `seed::scheduling::calendar`.
    ("inventory_items", "school_id"),
    // Feature 030: filled in both schools by `seed::scheduling::calendar`.
    ("suggestion_participation", "school_id"),
    // The staff directory (T049): `seed::scheduling::staff` fills both schools.
    ("staff", "school_id"),
    ("staff_availability", "school_id"),
    // The group fixtures (T064): `seed::scheduling::groups` fills both schools.
    ("groups", "school_id"),
    ("teaching_assignments", "school_id"),
    ("group_enrolments", "school_id"),
    // Feature 047: filled in both schools by `seed::scheduling::groups`.
    ("activities", "school_id"),
    ("activity_students", "school_id"),
    ("activity_supervisors", "school_id"),
    ("activity_answers", "school_id"),
    ("activity_supervisor_replies", "school_id"),
    ("activity_events", "school_id"),
    // Feature 049: filled in both schools by `seed::scheduling::calendar`.
    ("insurance_marks", "school_id"),
];

/// The tenant tables of feature 003 that the fixtures do not fill yet (the timetable and sessions), not
/// yet in [`TENANT_TABLES`]: the isolation suite writes its own rows into both schools
/// ([`timetable::seed_both_schools`]), and each table moves into [`TENANT_TABLES`] when its user story's
/// seed task lands (T090 timetable). The calendar tables moved with T034, the staff tables with T049 and
/// the group tables with T064. The structural suites (RLS on, nothing without a context) chain this list.
pub const TIMETABLE_TABLES: [(&str, &str); 15] = [
    ("timetables", "school_id"),
    ("timetable_slots", "school_id"),
    ("sessions", "school_id"),
    ("timetable_publications", "school_id"),
    ("session_changes", "school_id"),
    // 066
    ("timetable_changes", "school_id"),
    ("family_change_dismissals", "school_id"),
    // 039 exceptional session
    ("extra_session_types", "school_id"),
    ("extra_sessions", "school_id"),
    ("extra_session_events", "school_id"),
    ("extra_session_seen", "school_id"),
    ("extra_session_notices", "school_id"),
    // 038 amendment 2026-12-22
    ("session_cancellations", "school_id"),
    ("session_cancellation_notices", "school_id"),
    ("session_cancellation_seen", "school_id"),
];

/// Feature 030's tenant tables that are private inside the school too: the author and the directors.
/// Fixtures fill both schools; who reads what is the suggestion suite's.
pub const PRIVATE_TABLES: [(&str, &str); 17] = [
    // 059: the office and the pupil's verified guardians; filled in both schools by `seed::scheduling::groups`.
    ("pupil_absence_notices", "school_id"),
    // 053: written only by functions; the operator_access suite covers who and which school.
    ("operator_accesses", "school_id"),
    ("operator_access_notices", "school_id"),
    ("suggestions", "school_id"),
    ("suggestion_events", "school_id"),
    // 040 behaviour notes: the author and the directors only; the behaviour_notes suite writes rows into
    // both schools.
    ("behaviour_notes", "school_id"),
    ("behaviour_note_versions", "school_id"),
    ("behaviour_note_events", "school_id"),
    ("behaviour_note_items", "school_id"),
    ("behaviour_note_reads", "school_id"),
    ("behaviour_note_staff_messages", "school_id"),
    // 041 notification center: each recipient reads only their own; the notification_center suite covers who.
    ("notification_center_entries", "school_id"),
    ("notification_center_reads", "school_id"),
    ("voice_policies", "school_id"),
    ("voice_lessons", "school_id"),
    ("voice_invitees", "school_id"),
    ("voice_recipients", "school_id"),
];

/// Feature 031's tenant tables. The conversations suite verifies isolation and live eligibility.
pub const CONVERSATION_TABLES: [(&str, &str); 14] = [
    ("conversation_settings", "school_id"),
    ("conversations", "school_id"),
    ("conversation_segments", "school_id"),
    ("conversation_member_windows", "school_id"),
    ("conversation_posts", "school_id"),
    ("conversation_poll_options", "school_id"),
    ("conversation_votes", "school_id"),
    ("conversation_changes", "school_id"),
    ("conversation_participation", "school_id"),
    ("conversation_reports", "school_id"),
    ("conversation_reviews", "school_id"),
    ("conversation_moderation_events", "school_id"),
    ("conversation_write_receipts", "school_id"),
    ("conversation_delivery_outbox", "school_id"),
];

/// Feature 029's tenant data. The progress suite supplies its own rows.
/// Feature 061: the paper sheets and their records.
pub const PAPER_TABLES: [(&str, &str); 4] = [
    ("staff_work_marks", "school_id"),
    ("paper_sheets", "school_id"),
    ("paper_sheet_events", "school_id"),
    ("paper_choices", "school_id"),
];
pub const PROGRESS_TABLES: [(&str, &str); 8] = [
    ("progress_lessons", "school_id"),
    ("progress_practice", "school_id"),
    ("progress_preferences", "school_id"),
    ("progress_settings", "school_id"),
    ("progress_notes", "school_id"),
    ("progress_exercises", "school_id"),
    ("progress_handins", "school_id"),
    ("progress_goals", "school_id"),
];

/// Feature 024's tenant data. The photo suite supplies its own revisions.
pub const PROFILE_PHOTO_TABLES: [(&str, &str); 1] = [("profile_photo_revisions", "school_id")];

/// Every tenant table of feature 003, seeded or not.
pub const ALL_003_TABLES: [&str; 15] = [
    "academic_years",
    "terms",
    "programmes",
    "calendar_exceptions",
    "rooms",
    "staff",
    "staff_availability",
    "groups",
    "teaching_assignments",
    "group_enrolments",
    "timetables",
    "timetable_slots",
    "sessions",
    "timetable_publications",
    "session_changes",
];

/// The tenant tables of feature 002 (student and family records), a subset of [`TENANT_TABLES`]
/// for the suites that look only at them. Import tables are added by the import migration (002
/// T077), here and in [`TENANT_TABLES`].
pub const STUDENT_TABLES: [(&str, &str); 7] = [
    ("students", "school_id"),
    ("student_number_counters", "school_id"),
    ("guardians", "school_id"),
    ("contact_numbers", "school_id"),
    ("guardian_links", "school_id"),
    ("student_status_changes", "school_id"),
    ("duplicate_candidates", "school_id"),
];

/// Tables that no manbitna_app privilege reaches. Everything else in `public` is a tenant table.
pub const GLOBAL_TABLES: [&str; 10] = [
    // 065: owner only, read and written by connect entry functions before any school context exists.
    "connect_handoffs",
    // 053: owner only, read and written by the entry functions before any school context exists.
    "operator_entry_tickets",
    "accounts",
    "auth_sessions",
    "sign_in_codes",
    "platform_operators",
    "usage_daily",
    "push_daily_stats",
    "mail_quota_reservations",
    "schema_migrations",
];

/// The only functions of schema `app` that `manbitna_app` may execute: the entry functions of the
/// data model, the request-context readers and the helpers that policies, defaults and constraints
/// call as the invoker. Anything else (the private helpers, `app.start_session` above all) is
/// owner-only. A feature that adds a function for the app role adds it here, in the same change as
/// its `GRANT EXECUTE`; a new function that is not granted must `REVOKE EXECUTE ... FROM PUBLIC`.
pub const APP_CALLABLE_FUNCTIONS: [&str; 122] = [
    // 065 connect to your school
    "verify_connect_code",
    "exchange_connect_grant",
    "redeem_connect_ticket",
    "business_metrics_schools",
    "business_metrics_hourly",
    "business_metrics_daily",
    "record_push_open",
    "rollup_push_daily_stats",
    "operator_push_summary",
    "operator_push_reachability",
    "school_operator_accesses",
    "pending_operator_notices",
    "schools_with_operator_notices",
    "operator_school_accesses",
    "open_operator_access",
    "end_operator_access",
    "my_operator_accesses",
    "operator_access_members",
    "create_entry_ticket",
    "redeem_entry_ticket",
    "operator_school_health",
    "behaviour_note_alert_pupil",
    "record_pdf_usage",
    "staff_web_alert_allowed",
    "accept_invitation",
    "active_school_ids",
    "affected_sessions",
    "suggestion_facts",
    "analyse_import",
    "apply_import_chunk",
    "begin_invitation_job",
    "begin_job",
    "begin_operator_console",
    "begin_request",
    "can_manage_school",
    "confirm_non_otp_mail",
    "correction_window_end",
    "create_mcp_token",
    "current_account_id",
    "current_actor_kind",
    "current_actor_role",
    "current_membership_id",
    "current_permissions",
    "current_person_id",
    "current_school_id",
    "desired_sessions",
    "end_staff",
    "expected_registers",
    "guardian_student_ids",
    "in_maintenance",
    "inbox_delivery_account",
    "inbox_delivery_session",
    "invitation_preview",
    "list_mcp_tokens",
    "lock_session",
    "mode_on",
    "my_account",
    "my_memberships",
    "my_sessions",
    "next_school_number",
    "next_teaching_day",
    "non_otp_mail_used",
    "operator_create_school",
    "operator_first_invitation",
    "operator_resend_first_invitation",
    "operator_schools",
    "prune_non_otp_mail",
    "purge_check_in_attempts",
    "purge_register_syncs",
    "purge_sign_in_codes",
    "purge_stale_imports",
    "record_usage",
    "request_sign_in_code",
    "reserve_non_otp_mail",
    "resolve_mcp_token",
    "reveal_contact_number",
    "revoke_mcp_token",
    "revoke_sessions",
    "school_email_identity",
    "school_host_id",
    "sign_in_code_status",
    "sign_out",
    "sign_out_all",
    "student_ids_in_reach",
    "support_operators",
    "tuition_add_charge",
    "tuition_adjust_charge",
    "tuition_allocate",
    "tuition_charge_balances",
    "tuition_is_copayer",
    "tuition_issue_receipt",
    "tuition_lock_charge",
    "tuition_lock_payer",
    "tuition_payer_accounts",
    "tuition_post_charges",
    "tuition_preview_charges",
    "tuition_print_receipt",
    "tuition_receipt",
    "tuition_receipt_group",
    "tuition_receipt_identity",
    "tuition_receipts_for_payer",
    "tuition_record_payment",
    "tuition_refund",
    "tuition_require_finance",
    "tuition_reverse_payment",
    "tuition_today",
    "update_account_preferences",
    "usage_summary",
    "uuid_v7",
    "valid_legal_identifiers",
    "valid_teaching_days",
    "valid_weekend_days",
    "verify_sign_in_code",
    // 039 exceptional session
    "extra_session_check",
    // 040 behaviour notes
    "behaviour_note_for_item",
    "behaviour_note_readable",
    "behaviour_unread",
    // 038 presence requests (FR-065)
    "guardian_gets_email",
    "chat_enabled",
    "paper_teachers",
    // 059 announced absence
    "verified_child_ids",
    "announced_absent",
];

/// The functions of schema `app` that `manbitna_app` may execute besides [`APP_CALLABLE_FUNCTIONS`] in a
/// database migrated with `--demo` (feature 010, data-model.md "Functions"). A product database has
/// none of them. A demo function for the app role is listed here in the same change as its
/// `GRANT EXECUTE` in `migrations/demo/`.
pub const DEMO_APP_CALLABLE_FUNCTIONS: [&str; 10] = [
    "demo_check_database",
    "demo_counts",
    "demo_enter",
    "demo_erase_expired",
    "demo_inbox_copies",
    "demo_new_copy",
    "demo_personas",
    "demo_start_over",
    "demo_store_inbox_message",
    "demo_store_message",
];

/// The tenant tables of the demo migration (row-level security forced, like every tenant table).
pub const DEMO_TENANT_TABLES: [(&str, &str); 2] = [("demo_personas", "school_id"), ("demo_mailbox", "school_id")];

/// The platform tables of the demo migration: no privilege reaches them from `manbitna_app`.
pub const DEMO_GLOBAL_TABLES: [&str; 6] =
    ["demo_template", "demo_copies", "demo_visits", "demo_entry_counts", "demo_salt", "demo_daily"];

/// Fixture memberships that can sign in, with their school.
pub const ACTIVE_MEMBERSHIPS: [(&str, Uuid, Uuid); 6] = [
    ("Sidr director", ids::MEMBERSHIP_SIDR_DIRECTOR, ids::SIDR),
    ("Sidr Amina (teacher)", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::SIDR),
    ("Sidr Amina (guardian)", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::SIDR),
    ("Sidr Yusuf (administrator)", ids::MEMBERSHIP_SIDR_YUSUF, ids::SIDR),
    ("Nour director", ids::MEMBERSHIP_NOUR_DIRECTOR, ids::NOUR),
    ("Nour Yusuf (teacher)", ids::MEMBERSHIP_NOUR_YUSUF, ids::NOUR),
];

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Writes to stderr past the test harness's output capture, so a skip is visible without
/// `--nocapture`.
pub fn say(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}

/// Set on owner sessions only: fixtures and tests write `current_date`, which must be the fixture schools' day and not
/// the UTC one, or everything dated "today" breaks between their midnight and UTC's. The app's sessions stay on UTC.
const SCHOOL_TIME: &str = "-c timezone=Africa/Algiers";

/// A fresh, migrated and seeded database, dropped when this value is.
pub struct TestDb {
    /// A connection as the owner (the harness's own, for set-up and checks).
    pub owner: Client,
    demo: bool,
    admin_config: Config,
    owner_config: Config,
    app_config: Config,
    name: String,
}

impl TestDb {
    /// The database, or `None` when the suite should skip (and has said so).
    pub async fn start() -> Option<TestDb> {
        let require = std::env::var("MANBITNA_REQUIRE_DB").is_ok_and(|v| v == "1");
        let Some(url) = std::env::var("DATABASE_URL_OWNER").ok().filter(|v| !v.is_empty()) else {
            if require {
                panic!("DATABASE_URL_OWNER is not set, and MANBITNA_REQUIRE_DB=1 makes a missing database a failure");
            }
            say("access-tests: SKIPPED, DATABASE_URL_OWNER is not set (set it to run against PostgreSQL; MANBITNA_REQUIRE_DB=1 makes this a failure)");
            return None;
        };
        let demo = std::env::var("MANBITNA_TEST_DEMO").is_ok_and(|v| v == "1");
        Some(Self::create(&url, demo).await.unwrap_or_else(|e| panic!("access-tests: cannot prepare the test database: {e}")))
    }

    /// A database that is never migrated with `--demo`, whatever `MANBITNA_TEST_DEMO` says: for the
    /// tests that prove the demo is absent from a product database (feature 010).
    pub async fn start_product() -> Option<TestDb> {
        let url = std::env::var("DATABASE_URL_OWNER").ok().filter(|v| !v.is_empty())?;
        Some(Self::create(&url, false).await.unwrap_or_else(|e| panic!("access-tests: cannot prepare the test database: {e}")))
    }

    /// A database migrated with `--demo` as well (feature 010), loaded with the fixtures like any other.
    /// The demo template is not written: call [`TestDb::write_template`] when a test needs it.
    pub async fn start_demo() -> Option<TestDb> {
        let require = std::env::var("MANBITNA_REQUIRE_DB").is_ok_and(|v| v == "1");
        let Some(url) = std::env::var("DATABASE_URL_OWNER").ok().filter(|v| !v.is_empty()) else {
            if require {
                panic!("DATABASE_URL_OWNER is not set, and MANBITNA_REQUIRE_DB=1 makes a missing database a failure");
            }
            say("access-tests: SKIPPED, DATABASE_URL_OWNER is not set (set it to run against PostgreSQL; MANBITNA_REQUIRE_DB=1 makes this a failure)");
            return None;
        };
        Some(Self::create(&url, true).await.unwrap_or_else(|e| panic!("access-tests: cannot prepare the demo test database: {e}")))
    }

    /// Whether this database was migrated with `--demo`.
    pub fn is_demo(&self) -> bool {
        self.demo
    }

    /// Writes the demo template (`seed demo-template`) into a demo database.
    pub async fn write_template(&mut self) {
        assert!(self.demo, "the demo template needs a database migrated with --demo");
        seed::demo::demo_template(&mut self.owner, &seed::demo::Options::default())
            .await
            .unwrap_or_else(|e| panic!("access-tests: cannot write the demo template: {e}"));
    }

    async fn create(url: &str, demo: bool) -> migrate::Result<TestDb> {
        let admin_config: Config = url.parse()?;
        let name = format!(
            "mb_access_{}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos())
        );
        let template_var = if demo { "MANBITNA_TEST_DEMO_TEMPLATE" } else { "MANBITNA_TEST_TEMPLATE" };
        let template = std::env::var(template_var).ok().filter(|v| {
            !v.is_empty()
                && v.len() <= 63
                && v.as_bytes()[0].is_ascii_lowercase()
                && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        });

        let admin = migrate::connect_config(&admin_config).await?;
        if let Some(ref tpl) = template {
            // Serialize template creation and cloning across threads and test binaries
            // (PostgreSQL rejects concurrent CREATE DATABASE ... TEMPLATE reads with 55006).
            admin.execute("SELECT pg_advisory_lock(728391042)", &[]).await?;
            let exists = admin
                .query_opt("SELECT 1 FROM pg_database WHERE datname = $1", &[tpl])
                .await?
                .is_some();
            if !exists {
                let setup: migrate::Result<()> = async {
                    admin.batch_execute(&format!("CREATE DATABASE {tpl}")).await?;
                    let mut tpl_config = admin_config.clone();
                    tpl_config.dbname(tpl).options(SCHOOL_TIME);
                    let mut tpl_owner = migrate::connect_config(&tpl_config).await?;
                    let migrations = migrate::load_set(&migrate::default_dir(), demo)?;
                    migrate::up(&mut tpl_owner, &migrations).await?;
                    seed::fixtures(&mut tpl_owner).await?;
                    drop(tpl_owner);
                    // Wait briefly for tpl_owner's TCP backend to vanish before cloning.
                    for _ in 0..20 {
                        let n: i64 = admin
                            .query_one(
                                "SELECT count(*) FROM pg_stat_activity WHERE datname = $1 AND pid <> pg_backend_pid()",
                                &[tpl],
                            )
                            .await
                            .map_or(1, |r| r.get(0));
                        if n == 0 {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                    }
                    Ok(())
                }
                .await;
                if let Err(e) = setup {
                    let _ = admin
                        .execute(
                            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
                              WHERE datname = $1 AND usename = current_user AND pid <> pg_backend_pid()",
                            &[tpl],
                        )
                        .await;
                    let _ = admin.batch_execute(&format!("DROP DATABASE IF EXISTS {tpl}")).await;
                    let _ = admin.execute("SELECT pg_advisory_unlock(728391042)", &[]).await;
                    return Err(e);
                }
            }
            let mut last_err = None;
            for _ in 0..20 {
                match admin.batch_execute(&format!("CREATE DATABASE {name} TEMPLATE {tpl}")).await {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(e) if e.code().is_some_and(|c| c.code() == "55006") => {
                        last_err = Some(e);
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        break;
                    }
                }
            }
            let _ = admin.execute("SELECT pg_advisory_unlock(728391042)", &[]).await;
            if let Some(e) = last_err {
                return Err(e.into());
            }
            // CREATE DATABASE ... TEMPLATE resets database-level ACLs (pg_database.datacl), so
            // mirror any TEMPORARY revocation present on the template without masking migration regressions.
            let acl = admin
                .query_one(
                    "SELECT NOT has_database_privilege('public', $1, 'TEMP'), \
                            NOT has_database_privilege('manbitna_app', $1, 'TEMP')",
                    &[tpl],
                )
                .await?;
            if acl.get::<_, bool>(0) {
                admin.batch_execute(&format!("REVOKE TEMPORARY ON DATABASE {name} FROM PUBLIC")).await?;
            }
            if acl.get::<_, bool>(1) {
                admin.batch_execute(&format!("REVOKE TEMPORARY ON DATABASE {name} FROM manbitna_app")).await?;
            }
        } else {
            admin.batch_execute(&format!("CREATE DATABASE {name}")).await?;
        }
        drop(admin);

        let mut owner_config = admin_config.clone();
        owner_config.dbname(&name).options(SCHOOL_TIME);
        let app_config = match std::env::var("DATABASE_URL_APP") {
            Ok(app_url) => {
                let mut c: Config = app_url.parse()?;
                c.dbname(&name);
                c
            }
            Err(_) => {
                let mut c = Config::new();
                for host in owner_config.get_hosts() {
                    match host {
                        Host::Tcp(h) => c.host(h),
                        #[cfg(unix)]
                        Host::Unix(p) => c.host_path(p),
                    };
                }
                for port in owner_config.get_ports() {
                    c.port(*port);
                }
                c.user("manbitna_app").dbname(&name).ssl_mode(owner_config.get_ssl_mode());
                c
            }
        };

        let mut owner = migrate::connect_config(&owner_config).await?;
        if template.is_none() {
            // Migration 0001 creates the cluster-wide roles. On a new cluster every test of the single
            // `access` binary reaches it at once and they collide on `CREATE ROLE`, so until the roles
            // exist the migrations run one at a time (same lock as the template path above).
            let admin = migrate::connect_config(&admin_config).await?;
            let roles_exist = admin
                .query_opt("SELECT 1 FROM pg_roles WHERE rolname = 'manbitna_owner'", &[])
                .await?
                .is_some();
            if !roles_exist {
                admin.execute("SELECT pg_advisory_lock(728391042)", &[]).await?;
            }
            let migrations = migrate::load_set(&migrate::default_dir(), demo)?;
            let migrated = migrate::up(&mut owner, &migrations).await;
            if !roles_exist {
                let _ = admin.execute("SELECT pg_advisory_unlock(728391042)", &[]).await;
            }
            migrated?;
            seed::fixtures(&mut owner).await?;
        }
        Ok(TestDb {
            owner,
            demo,
            admin_config,
            owner_config,
            app_config,
            name,
        })
    }

    /// A new connection as the owner.
    pub async fn owner_connection(&self) -> Client {
        migrate::connect_config(&self.owner_config).await.expect("owner connection")
    }

    /// A new connection as `manbitna_app`, with no school context.
    pub async fn app(&self) -> Client {
        migrate::connect_config(&self.app_config).await.expect("manbitna_app connection")
    }

    /// Connection config for `manbitna_app` (used by budget suites' wire-level round-trip counters).
    pub fn app_config(&self) -> &Config {
        &self.app_config
    }

    /// Starts a session for the membership's account (as the owner) and runs
    /// `app.begin_request` for it on `app`, the way the application does. Panics if refused.
    pub async fn act_as<'a>(&self, app: &'a mut Client, membership: Uuid) -> Request<'a> {
        let token_hash = self.session_for(membership).await;
        begin_request(app, &token_hash, membership, new_id())
            .await
            .expect("begin_request")
            .expect("begin_request refused a fixture membership")
    }

    /// Inserts a session for the account of a membership and returns its token hash.
    pub async fn session_for(&self, membership: Uuid) -> Vec<u8> {
        let token_hash = new_token_hash();
        self.owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' \
                   FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token_hash],
            )
            .await
            .expect("insert session");
        token_hash
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let config = self.admin_config.clone();
        let name = self.name.clone();
        let _ = std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
                return;
            };
            runtime.block_on(async {
                let Ok(admin) = migrate::connect_config(&config).await else {
                    return;
                };
                // Terminate owner sessions and poll briefly until app connections close, avoiding
                // PostgreSQL's 5-second internal stall per failed DROP DATABASE attempt.
                for _ in 0..40 {
                    let _ = admin
                        .execute(
                            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
                              WHERE datname = $1 AND usename = current_user AND pid <> pg_backend_pid()",
                            &[&name],
                        )
                        .await;
                    let remaining: i64 = admin
                        .query_one(
                            "SELECT count(*) FROM pg_stat_activity \
                              WHERE datname = $1 AND pid <> pg_backend_pid()",
                            &[&name],
                        )
                        .await
                        .map_or(1, |r| r.get(0));
                    if remaining == 0 {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
                let mut last = None;
                for _ in 0..3 {
                    match admin.batch_execute(&format!("DROP DATABASE IF EXISTS {name}")).await {
                        Ok(()) => {
                            last = None;
                            break;
                        }
                        Err(e) if e.code().is_some_and(|c| c.code() == "55006") => {
                            last = Some(e);
                            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                        }
                        Err(e) => {
                            last = Some(e);
                            break;
                        }
                    }
                }
                if let Some(e) = last {
                    say(&format!("access-tests: could not drop {name}: {e}"));
                }
            });
        })
        .join();
    }
}

/// 32 distinct bytes standing in for the SHA-256 of a session token.
pub fn new_token_hash() -> Vec<u8> {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    Sha256::digest(format!("test-session-{n}-{nanos}-{}", std::process::id())).to_vec()
}

/// A fresh id for rows the tests create (production code uses UUIDv7 from its own generator).
pub fn new_id() -> Uuid {
    let digest = Sha256::digest(format!("id-{}-{}", COUNTER.fetch_add(1, Ordering::SeqCst), std::process::id()));
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x70;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

/// The SQLSTATE of a failed statement, if the server gave one.
pub fn sqlstate(error: &tokio_postgres::Error) -> Option<String> {
    error.code().map(|c| c.code().to_string())
}
