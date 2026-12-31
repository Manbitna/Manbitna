//! Copy fidelity (feature 010 T023; FR-008, SC-003; data-model.md "Copy rules"; research R2, R3).
//!
//! The copy function is driven from the catalog, so these tests are its proof:
//!
//! - a copy of the full template has, in every table, as many rows as the template;
//! - every uuid of a copy except `school_id` points to a row of the copy, and none to a row of the
//!   template (strict: every uuid column, array and jsonb value is read);
//! - every date column moved by exactly `demo_copies.week_shift` weeks, and `time` columns did not;
//! - the personas resolve to memberships of the copy;
//! - two copies made the same day share no id;
//! - the template is unchanged after copies are made and used;
//! - a table nobody listed (a later feature's, here a synthetic one with a cycle of foreign keys and
//!   every column type the copy moves) is copied by the same function, with no change to it.

use std::collections::HashSet;

use access_tests::TestDb;
use access_tests::demo::{ANCHOR, TEMPLATE, day_in_week, new_copy, new_copy_at, plan, rows, visit};
use access_tests::new_token_hash;
use tokio_postgres::GenericClient;
use uuid::Uuid;

/// Uuid columns whose value names no row: a request id, and the key a slot hands its sessions.
/// They are mapped like every uuid, so they must not equal the template's either.
const IDENTITIES: [(&str, &str); 13] = [
    ("audit_events", "request_id"),
    ("timetable_slots", "slot_key"),
    ("sessions", "slot_key"),
    ("timetable_changes", "client_id"),
    ("register_syncs", "batch_id"),
    ("registers", "submitted_batch_id"),
    ("attendance_marks", "batch_id"),
    ("attendance_corrections", "batch_id"),
    ("attendance_corrections", "op_id"),
    ("inbox_command_receipts", "command_key"),
    ("conversation_write_receipts", "client_id"),
    ("check_in_attempts", "scan_id"),
    // 040 behaviour notes: the notes written together share it; it names no row.
    ("behaviour_notes", "batch_id"),
];

async fn ready() -> Option<TestDb> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    Some(db)
}

/// The columns of a table of the plan by type name.
async fn columns(client: &impl GenericClient, table: &str, types: &[&str]) -> Vec<String> {
    client
        .query(
            "SELECT a.attname::text FROM pg_attribute a WHERE a.attrelid = format('public.%I', $1::text)::regclass \
               AND a.attnum > 0 AND NOT a.attisdropped AND format_type(a.atttypid, NULL) = ANY ($2) ORDER BY a.attnum",
            &[&table, &types.iter().map(|t| t.to_string()).collect::<Vec<_>>()],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

/// Every `id` of a school's rows, over every table of the plan, plus its accounts and the school itself.
async fn ids_of(client: &impl GenericClient, school: Uuid) -> HashSet<Uuid> {
    let mut ids = HashSet::from([school]);
    for (table, _) in plan(client, true).await {
        if columns(client, &table, &["uuid"]).await.contains(&"id".to_string()) {
            for r in client.query(&format!("SELECT id FROM public.{table} WHERE school_id = $1"), &[&school]).await.unwrap() {
                ids.insert(r.get(0));
            }
        }
    }
    for r in client
        .query(
            "SELECT DISTINCT a.id FROM accounts a WHERE a.id IN (SELECT account_id FROM memberships WHERE school_id = $1) \
                OR a.id IN (SELECT actor_account_id FROM audit_events WHERE school_id = $1)",
            &[&school],
        )
        .await
        .unwrap()
    {
        ids.insert(r.get(0));
    }
    ids
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_has_as_many_rows_as_the_template_in_every_table() {
    let Some(db) = ready().await else { return };
    // Made as at the end of time: nothing of the registers is trimmed (the trim has its own test below).
    let copy = new_copy_at(&db.owner, &visit(1), day_in_week(0), "infinity").await;
    let tables = plan(&db.owner, false).await;
    // The plan is the catalog: every table with a school_id is in it or in the excluded list.
    let excluded: Vec<String> = db.owner.query_one("SELECT app.demo_copy_excluded()", &[]).await.unwrap().get(0);
    let with_school: Vec<String> = db
        .owner
        .query(
            "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
               JOIN pg_attribute a ON a.attrelid = c.oid AND a.attname = 'school_id' AND NOT a.attisdropped \
              WHERE n.nspname = 'public' AND c.relkind = 'r' ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    for table in &with_school {
        assert!(
            tables.iter().any(|(t, _)| t == table) ^ excluded.contains(table),
            "`{table}` has a school_id and is neither copied nor excluded"
        );
    }
    let mut nonempty = 0;
    for (table, _) in &tables {
        let (template, copied) = (rows(&db.owner, table, TEMPLATE).await, rows(&db.owner, table, copy).await);
        assert_eq!(template, copied, "`{table}`: {template} rows in the template, {copied} in the copy");
        nonempty += i32::from(template > 0);
    }
    assert!(nonempty >= 25, "the template fills {nonempty} tables");
    assert_eq!(rows(&db.owner, "schools", copy).await, 1);
    // The copy is a school of its own: active, with its own slug, and the template stays provisioning.
    let row = db
        .owner
        .query_one("SELECT status::text, slug, (SELECT status::text FROM schools WHERE id = $2) FROM schools WHERE id = $1", &[&copy, &TEMPLATE])
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "active");
    assert!(row.get::<_, String>(1).starts_with("demo-") && row.get::<_, String>(1).len() == 13);
    assert_eq!(row.get::<_, String>(2), "provisioning");
    // Academic year label recomputed from the moved dates; the persona accounts rewritten.
    let label: String = db.owner.query_one("SELECT label FROM academic_years WHERE school_id = $1 ORDER BY starts_on DESC LIMIT 1", &[&copy]).await.unwrap().get(0);
    assert_eq!(label, "2026/2027");
    let emails: Vec<String> = db
        .owner
        .query(
            "SELECT a.email::text FROM accounts a JOIN memberships m ON m.account_id = a.id \
               JOIN demo_personas dp ON dp.school_id = m.school_id AND dp.membership_id = m.id WHERE m.school_id = $1 ORDER BY 1",
            &[&copy],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(emails.len(), 7);
    assert!(emails.iter().all(|e| e.starts_with("persona.") && e.ends_with("@demo.manbitna.invalid")), "{emails:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_uuid_of_a_copy_points_to_a_row_of_the_copy_and_none_to_the_template() {
    let Some(db) = ready().await else { return };
    let copy = new_copy_at(&db.owner, &visit(1), day_in_week(2), "infinity").await;
    let (template_ids, copy_ids) = (ids_of(&db.owner, TEMPLATE).await, ids_of(&db.owner, copy).await);
    assert!(template_ids.len() > 1000 && copy_ids.len() == template_ids.len(), "{} / {}", template_ids.len(), copy_ids.len());
    assert!(template_ids.is_disjoint(&copy_ids), "an id is shared by the template and the copy");

    let mut checked = 0;
    for (table, _) in plan(&db.owner, false).await {
        let identity: Vec<&str> = IDENTITIES.iter().filter(|(t, _)| *t == table).map(|(_, c)| *c).collect();
        for column in columns(&db.owner, &table, &["uuid"]).await {
            if column == "school_id" {
                continue;
            }
            let values: Vec<Uuid> = db
                .owner
                .query(&format!("SELECT {column} FROM public.{table} WHERE school_id = $1 AND {column} IS NOT NULL"), &[&copy])
                .await
                .unwrap()
                .iter()
                .map(|r| r.get(0))
                .collect();
            for v in &values {
                assert!(!template_ids.contains(v), "{table}.{column} points to a row of the template: {v}");
                if !identity.contains(&column.as_str()) {
                    assert!(copy_ids.contains(v), "{table}.{column} points to no row of the copy: {v}");
                }
                checked += 1;
            }
        }
        for column in columns(&db.owner, &table, &["uuid[]"]).await {
            for r in db.owner.query(&format!("SELECT {column} FROM public.{table} WHERE school_id = $1"), &[&copy]).await.unwrap() {
                for v in r.get::<_, Vec<Uuid>>(0) {
                    assert!(copy_ids.contains(&v), "{table}.{column} holds {v}, a row of no copy");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 5000, "only {checked} references were checked");
    // The identity columns are mapped too.
    for (table, column) in IDENTITIES {
        let n: i64 = db
            .owner
            .query_one(
                &format!("SELECT count(*) FROM public.{table} c JOIN public.{table} t ON t.school_id = $1 AND t.{column} = c.{column} WHERE c.school_id = $2"),
                &[&TEMPLATE, &copy],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0, "{table}.{column} equals the template's");
    }
    // A uuid written inside a jsonb value is mapped as well: the drafted room change names a room of the copy.
    let room: String = db.owner.query_one("SELECT after ->> 'room_id' FROM session_changes WHERE school_id = $1 AND kind = 'room' AND status = 'draft'", &[&copy]).await.unwrap().get(0);
    assert!(copy_ids.contains(&room.parse::<Uuid>().unwrap()));
    assert!(!template_ids.contains(&room.parse::<Uuid>().unwrap()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dates_move_by_exactly_the_week_shift_and_times_do_not() {
    let Some(db) = ready().await else { return };
    db.owner.batch_execute("SET TIME ZONE 'UTC'").await.unwrap();
    for weeks in [3i64, -12] {
        let copy = new_copy_at(&db.owner, &visit(if weeks > 0 { 100 } else { 101 }), day_in_week(weeks), "infinity").await;
        let (shift, salt): (i32, Vec<u8>) = {
            let r = db.owner.query_one("SELECT week_shift, salt FROM demo_copies WHERE school_id = $1", &[&copy]).await.unwrap();
            (r.get(0), r.get(1))
        };
        assert_eq!(i64::from(shift), weeks, "the shift of a day in week {weeks} from the anchor");
        let days = shift * 7;
        let mut checked = 0;
        for (table, _) in plan(&db.owner, false).await {
            // Tables with no `id` column to align the template's row with its copy by: the counter has no date;
            // feature 004's settings (one row, keyed by the school) and receipts (keyed by `batch_id`) have only
            // `updated_at` and `received_at`, which the generic copy moves like every timestamp. 006's
            // `tuition_settings` is the same: one row keyed by the school, with only `updated_at`. 030's
            // `suggestion_events` is keyed by suggestion and version.
            if [
                "connect_handoffs", "operator_entry_tickets", "student_number_counters", "attendance_settings", "register_syncs", "tuition_settings",
                "suggestion_events", "conversation_settings", "conversation_member_windows",
                "conversation_votes", "conversation_changes", "conversation_participation",
                "conversation_write_receipts",
                // 037's preferences: keyed by membership and category, with only `updated_at`.
                "notification_preferences",
                // 049's email switches: keyed the same way, with only `updated_at`.
                "notification_email_preferences",
                // 040 behaviour notes: keyed by note (and version), like 030's events.
                "behaviour_note_versions", "behaviour_note_items", "behaviour_note_reads",
                // 041: a read is keyed by its alert, with only `read_at`.
                "notification_center_reads",
                // 005: a reading position is keyed by its thread and member, with only `read_at`.
                "inbox_thread_reads",
                // 038: keyed by the cancellation (and who opened it), with one timestamp each.
                "session_cancellation_notices",
                "session_cancellation_seen",
                // 066: keyed by who closed which item of the card.
                "family_change_dismissals",
                // 047: keyed by activity and pupil.
                "activity_students",
                // 037: platform daily rollup table keyed by (day, school_id, channel, category, event), no id column.
                "push_daily_stats",
            ]
            .contains(&table.as_str())
            {
                continue;
            }
            let keys: &[&str] = match table.as_str() {
                "voice_invitees" => &["lesson_id", "pupil_id"],
                "voice_recipients" => &["lesson_id", "pupil_id", "membership_id"],
                _ => &["id"],
            };
            let key_match = keys.iter()
                .map(|column| format!("c.{column} = app.demo_map($3, t.{column})"))
                .collect::<Vec<_>>().join(" AND ");
            for column in columns(&db.owner, &table, &["date"]).await {
                // A charge's month moves by whole months, not days (D007); checked below.
                if table == "charges" && column == "period_month" {
                    continue;
                }
                let bad: i64 = db
                    .owner
                    .query_one(
                        &format!(
                            "SELECT count(*) FROM public.{table} t JOIN public.{table} c ON c.school_id = $2 AND {key_match} \
                              WHERE t.school_id = $1 AND c.{column} IS DISTINCT FROM t.{column} + {days}"
                        ),
                        &[&TEMPLATE, &copy, &salt],
                    )
                    .await
                    .unwrap()
                    .get(0);
                assert_eq!(bad, 0, "{table}.{column} did not move by exactly {shift} weeks");
                checked += 1;
            }
            for column in columns(&db.owner, &table, &["timestamp with time zone"]).await {
                let bad: i64 = db
                    .owner
                    .query_one(
                        &format!(
                            "SELECT count(*) FROM public.{table} t JOIN public.{table} c ON c.school_id = $2 AND {key_match} \
                              WHERE t.school_id = $1 AND c.{column} IS DISTINCT FROM t.{column} + interval '{days} days'"
                        ),
                        &[&TEMPLATE, &copy, &salt],
                    )
                    .await
                    .unwrap()
                    .get(0);
                assert_eq!(bad, 0, "{table}.{column} did not move by exactly {shift} weeks");
                checked += 1;
            }
            for column in columns(&db.owner, &table, &["time without time zone", "timerange"]).await {
                let bad: i64 = db
                    .owner
                    .query_one(
                        &format!(
                            "SELECT count(*) FROM public.{table} t JOIN public.{table} c ON c.school_id = $2 AND {key_match} \
                              WHERE t.school_id = $1 AND c.{column} IS DISTINCT FROM t.{column}"
                        ),
                        &[&TEMPLATE, &copy, &salt],
                    )
                    .await
                    .unwrap()
                    .get(0);
                assert_eq!(bad, 0, "{table}.{column} is a time and must not move");
                checked += 1;
            }
        }
        assert!(checked > 40, "only {checked} date and time columns were compared");
        // A charge's month stays the first of a month and moves by the shift rounded to whole months.
        let months = (f64::from(days) / 30.4375).round() as i32;
        let bad_months: i64 = db
            .owner
            .query_one(
                "SELECT count(*) FROM charges t JOIN charges c ON c.school_id = $2 AND c.id = app.demo_map($3, t.id) \
                  WHERE t.school_id = $1 AND c.period_month IS DISTINCT FROM (t.period_month + make_interval(months => $4))::date",
                &[&TEMPLATE, &copy, &salt, &months],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(bad_months, 0, "charges.period_month did not move by {months} months");
        // The weekday alignment is kept: a session of the copy falls on the same weekday as its template twin.
        let off: i64 = db
            .owner
            .query_one(
                "SELECT count(*) FROM sessions t JOIN sessions c ON c.school_id = $2 AND c.id = app.demo_map($3, t.id) \
                  WHERE t.school_id = $1 AND extract(isodow FROM c.session_date) <> extract(isodow FROM t.session_date)",
                &[&TEMPLATE, &copy, &salt],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(off, 0);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn personas_resolve_to_memberships_of_the_copy() {
    let Some(db) = ready().await else { return };
    let copy = new_copy(&db.owner, &visit(1), day_in_week(0)).await;
    let personas = db
        .owner
        .query(
            "SELECT dp.key, dp.sort, m.school_id, m.role::text, m.status::text, a.email::text \
               FROM demo_personas dp JOIN memberships m ON m.school_id = dp.school_id AND m.id = dp.membership_id \
               JOIN accounts a ON a.id = m.account_id WHERE dp.school_id = $1 ORDER BY dp.sort",
            &[&copy],
        )
        .await
        .unwrap();
    let keys: Vec<String> = personas.iter().map(|r| r.get(0)).collect();
    assert_eq!(keys, ["director", "administrator", "finance_officer", "teacher", "guardian", "student", "adult_learner"]);
    for (i, r) in personas.iter().enumerate() {
        assert_eq!(r.get::<_, Uuid>(2), copy);
        assert_eq!(r.get::<_, String>(4), "active");
        let email: String = r.get(5);
        assert!(email.starts_with(&format!("persona.{}.", i + 1)), "{email}");
    }
    // A persona signs in through an ordinary session and the product's own entry function.
    let session = new_token_hash();
    let (status, membership) = access_tests::demo::enter(&db.owner, &visit(1), "teacher", &session).await;
    assert_eq!(status, "ok");
    let mut app = db.app().await;
    let request = db_begin(&mut app, &session, membership.unwrap()).await;
    let school: Uuid = request.tx.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get(0);
    assert_eq!(school, copy);
    let groups: i64 = request.tx.query_one("SELECT count(*) FROM groups", &[]).await.unwrap().get(0);
    assert_eq!(groups, 9, "the teacher's school is the copy, all of it, the archived group too");
    request.commit().await.unwrap();
}

async fn db_begin<'a>(app: &'a mut tokio_postgres::Client, session: &[u8], membership: Uuid) -> db::context::Request<'a> {
    db::context::begin_request(app, session, membership, access_tests::new_id())
        .await
        .expect("begin_request")
        .expect("begin_request refused a persona")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_copies_made_the_same_day_share_no_id() {
    let Some(db) = ready().await else { return };
    let a = new_copy(&db.owner, &visit(1), day_in_week(0)).await;
    let b = new_copy(&db.owner, &visit(2), day_in_week(0)).await;
    assert_ne!(a, b);
    let (ia, ib) = (ids_of(&db.owner, a).await, ids_of(&db.owner, b).await);
    assert!(ia.is_disjoint(&ib), "two copies share an id");
    let salts: i64 = db.owner.query_one("SELECT count(DISTINCT salt) FROM demo_copies", &[]).await.unwrap().get(0);
    assert_eq!(salts, 2);
    let slugs: i64 = db.owner.query_one("SELECT count(DISTINCT slug) FROM schools WHERE slug LIKE 'demo-%'", &[]).await.unwrap().get(0);
    assert_eq!(slugs, 3, "the template and the two copies each have their own address");
}

/// A fingerprint of every table of the template.
async fn fingerprint(client: &impl GenericClient) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (table, _) in plan(client, true).await {
        let sum: String = client
            .query_one(&format!("SELECT md5(coalesce(string_agg(t::text, '|' ORDER BY t::text), '')) FROM public.{table} t WHERE t.school_id = $1"), &[&TEMPLATE])
            .await
            .unwrap()
            .get(0);
        out.push((table, sum));
    }
    out.push((
        "schools".into(),
        client.query_one("SELECT md5(t::text) FROM schools t WHERE id = $1", &[&TEMPLATE]).await.unwrap().get(0),
    ));
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_template_is_unchanged_after_copies_are_made_and_used() {
    let Some(db) = ready().await else { return };
    let before = fingerprint(&db.owner).await;
    for n in 1..=2 {
        let copy = new_copy(&db.owner, &visit(n), day_in_week(i64::from(n))).await;
        // Use the copy as its director: a write, an audit row, a change of the school's settings.
        let session = new_token_hash();
        let (status, membership) = access_tests::demo::enter(&db.owner, &visit(n), "director", &session).await;
        assert_eq!(status, "ok");
        let mut app = db.app().await;
        let request = db_begin(&mut app, &session, membership.unwrap()).await;
        request
            .tx
            .execute("INSERT INTO campuses (id, school_id, name) VALUES ($1, $2, 'مقر جديد')", &[&access_tests::new_id(), &copy])
            .await
            .unwrap();
        request.tx.execute("UPDATE groups SET capacity = capacity + 1", &[]).await.unwrap();
        request.commit().await.unwrap();
    }
    assert_eq!(before, fingerprint(&db.owner).await, "a copy changed the template");
    assert_eq!(rows(&db.owner, "campuses", TEMPLATE).await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_table_nobody_listed_is_copied_by_the_same_function_even_with_a_cycle_of_foreign_keys() {
    let Some(db) = ready().await else { return };
    // A later feature's tables, as synthetic as can be: a cycle (a points at b, b at a, neither deferred),
    // every column type the copy moves (uuid, uuid[], date, timestamptz, ranges, time, jsonb) and a column
    // that is only a label. Nothing in the copy function names them.
    db.owner
        .batch_execute(
            "CREATE TABLE cyc_a (id uuid PRIMARY KEY, school_id uuid NOT NULL REFERENCES schools (id), b_id uuid, \
                 peers uuid[] NOT NULL DEFAULT '{}', day date, at timestamptz, span daterange, stamps tstzrange, \
                 hours timerange, opens time, meta jsonb, label text, UNIQUE (school_id, id)); \
             CREATE TABLE cyc_b (id uuid PRIMARY KEY, school_id uuid NOT NULL REFERENCES schools (id), a_id uuid NOT NULL, \
                 UNIQUE (school_id, id), FOREIGN KEY (school_id, a_id) REFERENCES cyc_a (school_id, id)); \
             ALTER TABLE cyc_a ADD FOREIGN KEY (school_id, b_id) REFERENCES cyc_b (school_id, id);",
        )
        .await
        .unwrap();
    let (a, b) = (access_tests::new_id(), access_tests::new_id());
    db.owner
        .execute(
            "INSERT INTO cyc_a (id, school_id, peers, day, at, span, stamps, hours, opens, meta, label) VALUES \
             ($1, $3, ARRAY[$1, $2]::uuid[], DATE '2026-12-01', TIMESTAMPTZ '2026-12-01 10:00+00', \
              daterange('2026-12-01', '2026-12-08'), tstzrange('2026-12-01 10:00+00', '2026-12-01 12:00+00'), \
              timerange('08:00', '09:00'), TIME '08:00', jsonb_build_object('a', $1::text, 'when', '2026-12-02'), 'x')",
            &[&a, &b, &TEMPLATE],
        )
        .await
        .unwrap();
    db.owner.execute("INSERT INTO cyc_b (id, school_id, a_id) VALUES ($1, $2, $3)", &[&b, &TEMPLATE, &a]).await.unwrap();
    db.owner.execute("UPDATE cyc_a SET b_id = $1 WHERE id = $2", &[&b, &a]).await.unwrap();

    let tables = plan(&db.owner, false).await;
    let position = |name: &str| tables.iter().position(|(t, _)| t == name).unwrap_or_else(|| panic!("{name} is not in the plan"));
    assert_ne!(position("cyc_a"), position("cyc_b"));
    let broken: Vec<&(String, Option<Vec<String>>)> = tables.iter().filter(|(t, d)| t.starts_with("cyc_") && d.is_some()).collect();
    assert_eq!(broken.len(), 1, "exactly one table of the cycle is copied in two steps: {broken:?}");

    let copy = new_copy(&db.owner, &visit(7), day_in_week(1)).await;
    let (shift, salt): (i32, Vec<u8>) = {
        let r = db.owner.query_one("SELECT week_shift, salt FROM demo_copies WHERE school_id = $1", &[&copy]).await.unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(shift, 1);
    db.owner.batch_execute("SET TIME ZONE 'UTC'").await.unwrap();
    let map = |id: Uuid| {
        let salt = salt.clone();
        let client = &db.owner;
        async move { client.query_one("SELECT app.demo_map($1, $2)", &[&salt, &id]).await.unwrap().get::<_, Uuid>(0) }
    };
    let (ma, mb) = (map(a).await, map(b).await);
    let r = db
        .owner
        .query_one(
            "SELECT b_id, peers, day::text, at::text, span::text, stamps::text, hours::text, opens::text, meta::text, label \
               FROM cyc_a WHERE school_id = $1 AND id = $2",
            &[&copy, &ma],
        )
        .await
        .expect("the synthetic row was copied");
    assert_eq!(r.get::<_, Uuid>(0), mb, "the cyclic column is set in the second step");
    assert_eq!(r.get::<_, Vec<Uuid>>(1), vec![ma, mb]);
    assert_eq!(r.get::<_, String>(2), "2026-12-08");
    assert_eq!(r.get::<_, String>(3), "2026-12-08 10:00:00+00");
    assert_eq!(r.get::<_, String>(4), "[2026-12-08,2026-12-15)");
    assert_eq!(r.get::<_, String>(5), "[\"2026-12-08 10:00:00+00\",\"2026-12-08 12:00:00+00\")");
    assert_eq!(r.get::<_, String>(6), "[08:00:00,09:00:00)", "a timerange does not move");
    assert_eq!(r.get::<_, String>(7), "08:00:00", "a time does not move");
    let meta: serde_json::Value = serde_json::from_str(&r.get::<_, String>(8)).unwrap();
    assert_eq!(meta["a"], ma.to_string(), "a uuid inside a jsonb value is mapped");
    assert_eq!(meta["when"], "2026-12-09", "and so is a date inside it");
    assert_eq!(r.get::<_, String>(9), "x");
    assert_eq!(rows(&db.owner, "cyc_b", copy).await, 1);

    // Erasing the copy leaves nothing of it, cycle included.
    let erased: bool = db.owner.query_one("SELECT app.demo_erase_copy($1)", &[&copy]).await.unwrap().get(0);
    assert!(erased);
    assert_eq!(access_tests::demo::total_rows(&db.owner, copy).await, 0);
}

/// A copy made at a given moment keeps the registers of the sessions that ended before it, with their marks,
/// and no others: the sessions still to come are open again, as an ordinary school's are (D004; FR-043).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_keeps_only_the_registers_of_sessions_that_ended_before_it_was_made() {
    let Some(db) = ready().await else { return };
    let counts = |school: Uuid| {
        let client = &db.owner;
        async move {
            let r = client
                .query_one(
                    "SELECT (SELECT count(*) FROM registers WHERE school_id = $1), \
                            (SELECT count(*) FROM attendance_marks WHERE school_id = $1), \
                            (SELECT count(*) FROM sessions WHERE school_id = $1 AND status = 'taught'), \
                            (SELECT count(*) FROM sessions WHERE school_id = $1 AND (locked_at IS NOT NULL) <> (taught_at IS NOT NULL))",
                    &[&school],
                )
                .await
                .unwrap();
            (r.get::<_, i64>(0), r.get::<_, i64>(1), r.get::<_, i64>(2), r.get::<_, i64>(3))
        }
    };
    let (template_registers, template_marks, template_taught, _) = counts(TEMPLATE).await;
    assert!(template_registers > 50 && template_marks > 700, "the template holds {template_registers} registers and {template_marks} marks");

    // At the end of time every register stays; at the beginning none does, and no session stays taught.
    let all = new_copy_at(&db.owner, &visit(1), ANCHOR + chrono::Duration::days(2), "infinity").await;
    assert_eq!(counts(all).await, (template_registers, template_marks, template_taught, 0));
    let none = new_copy_at(&db.owner, &visit(2), ANCHOR + chrono::Duration::days(2), "2000-01-01T00:00:00Z").await;
    assert_eq!(counts(none).await, (0, 0, 0, 0), "a copy made before any session ended holds no register");
    let sessions_in = |school: Uuid, status: &'static str| {
        let client = &db.owner;
        async move {
            client
                .query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND status::text = $2", &[&school, &status])
                .await
                .unwrap()
                .get::<_, i64>(0)
        }
    };
    assert_eq!(sessions_in(none, "scheduled").await, sessions_in(all, "scheduled").await + template_taught, "the trimmed sessions are scheduled again");
    for table in ["students", "groups", "sessions", "persons", "inbox_recipients", "staff"] {
        assert_eq!(rows(&db.owner, table, none).await, rows(&db.owner, table, TEMPLATE).await, "the trim touches only registers: {table}");
    }

    // Tuesday of the anchor week (no shift) at 10:20 school time (09:20 UTC, Africa/Algiers is UTC+1): the
    // first two periods of the morning (08:00-09:00, 09:15-10:15) have ended, the third (10:30-11:30) and the
    // afternoon have not.
    let tuesday = ANCHOR + chrono::Duration::days(2);
    let mid = new_copy_at(&db.owner, &visit(3), tuesday, "2026-12-01T09:20:00Z").await;
    let on = |school: Uuid, from: chrono::NaiveDate, to: chrono::NaiveDate| {
        let client = &db.owner;
        async move {
            client
                .query_one("SELECT count(*) FROM registers WHERE school_id = $1 AND register_date >= $2 AND register_date < $3", &[&school, &from, &to])
                .await
                .unwrap()
                .get::<_, i64>(0)
        }
    };
    let one_day = chrono::Duration::days(1);
    assert_eq!(on(mid, ANCHOR - chrono::Duration::days(30), tuesday).await, on(TEMPLATE, ANCHOR - chrono::Duration::days(30), tuesday).await, "every earlier day is kept");
    assert_eq!(on(mid, tuesday, tuesday + one_day).await, 4, "Tuesday: the four groups of the first two periods");
    assert_eq!(on(mid, tuesday + one_day, tuesday + chrono::Duration::days(30)).await, 0, "nothing after it");
    assert!(on(TEMPLATE, tuesday, tuesday + one_day).await > 4, "the template has the whole day");
    // A kept register keeps its marks, a dropped one has none, and a session is taught exactly when it has its register.
    let orphans: i64 = db
        .owner
        .query_one(
            "SELECT (SELECT count(*) FROM attendance_marks m WHERE m.school_id = $1 AND NOT EXISTS \
                        (SELECT FROM registers r WHERE r.school_id = m.school_id AND r.id = m.register_id)) \
                  + (SELECT count(*) FROM sessions s WHERE s.school_id = $1 AND s.session_date >= $2 AND s.session_date < $3 \
                        AND (s.status = 'taught') <> EXISTS (SELECT FROM registers r WHERE r.school_id = s.school_id AND r.session_id = s.id))",
            &[&mid, &tuesday, &(tuesday + chrono::Duration::days(30))],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(orphans, 0);
    let marks_of_kept: i64 = db
        .owner
        .query_one("SELECT count(*) FROM attendance_marks m JOIN registers r ON r.school_id = m.school_id AND r.id = m.register_id WHERE m.school_id = $1 AND r.register_date = $2", &[&mid, &tuesday])
        .await
        .unwrap()
        .get(0);
    assert!(marks_of_kept >= 4 * 12, "the four kept registers keep their pupils' marks, found {marks_of_kept}");
}

/// The people of the template keep their form of address in a copy (feature 012 FR-019, FR-043).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_keeps_every_persons_form_of_address() {
    let Some(db) = ready().await else { return };
    let copy = new_copy(&db.owner, &visit(1), day_in_week(0)).await;
    let by_form = |school: Uuid| {
        let client = &db.owner;
        async move {
            client
                .query("SELECT coalesce(form_of_address, '-'), count(*) FROM persons WHERE school_id = $1 GROUP BY 1 ORDER BY 1", &[&school])
                .await
                .unwrap()
                .iter()
                .map(|r| (r.get::<_, String>(0), r.get::<_, i64>(1)))
                .collect::<Vec<_>>()
        }
    };
    let template = by_form(TEMPLATE).await;
    assert!(template.iter().any(|(f, n)| f == "f" && *n > 10) && template.iter().any(|(f, n)| f == "m" && *n > 10), "{template:?}");
    assert_eq!(by_form(copy).await, template);
}
