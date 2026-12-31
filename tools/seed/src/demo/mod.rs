//! `seed demo-template`: writes the demo school's template (feature 010 T003, T010; research R7, R9;
//! data-model.md "Template content").
//!
//! ```text
//! DATABASE_URL_OWNER=postgres://manbitna_owner@localhost/manbitna cargo run -p seed -- demo-template
//! ```
//!
//! The template is an ordinary school, «مدرسة النور النموذجية» / "École Nour (démo)", whose status
//! stays `provisioning` so that no job touches it and nobody can enter it. Every visitor's copy is made
//! from it by `app.demo_new_copy` (migrations/demo/D001_demo.sql).
//!
//! - **Fictional and deterministic.** Names come from the lists of `names`, choices from the fixed-seed
//!   generator of `rng`, ids from a counter: the same school is written every time.
//! - **Written around the anchor week**, the week of Sunday 2026-11-29 (week 13 of term 1), with no
//!   Hijri-fixed holiday (research R3): a copy moves every date by whole weeks so that the visitor's
//!   today falls in that week.
//! - **Idempotent.** An unchanged [`VERSION`] is a no-op. A new version erases and rewrites the
//!   template; copies already made are left alone, unless `--erase-copies` is given for a release that
//!   cannot keep them (research R9, FR-017).
//! - **Real code paths.** The timetable is written as a draft, published the way 003 publishes it, and
//!   its sessions come from `app.desired_sessions` through 003's own `reconcile_window`, so the template
//!   passes 003's constraints and guards without any maintenance window.
//!
//! The files: [`school`] (the school and its calendar), [`people`] (the staff), [`families`] (guardians
//! and students), [`groups`], [`timetable`] and [`personas`] (the seven roles a visitor can enter as).
//! A feature that adds school data adds its demo data here in the same change (AGENTS.md; the template
//! coverage test enforces it).

use chrono::NaiveDate;
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

use crate::Result;

pub mod attendance;
pub mod conversations;
pub mod families;
pub mod groups;
pub mod inbox;
pub mod names;
pub mod people;
pub mod personas;
mod profile_photos;
pub mod rng;
pub mod school;
pub mod timetable;
mod timetable_changes;
pub mod tuition;
pub mod activities;
mod insurance;
mod pupil_absences;
pub mod inventory;
pub mod paper;
pub mod progress;
pub mod suggestions;
mod voice_lessons;
// 039 exceptional session
pub mod extra_sessions;
// 038 guardian presence request
pub mod presence;
pub mod session_cancel;
// 040 behaviour notes
pub mod behaviour;
// 046 data views
pub mod data_views;
// 053 operator access
mod operator;

/// The template's version: bumped when the content changes (`demo_template.version`, research R9).
pub const VERSION: i32 = 32;

/// A date from a year, month and day known to be valid.
pub const fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    match NaiveDate::from_ymd_opt(y, m, d) {
        Some(date) => date,
        None => panic!("not a date"),
    }
}

/// The first teaching day (a Sunday) of the anchor week: week 13 of term 1 (research R3).
pub const ANCHOR: NaiveDate = day(2026, 11, 29);
pub const YEAR_START: NaiveDate = day(2026, 9, 6);
/// Exclusive.
pub const YEAR_END: NaiveDate = day(2027, 7, 4);
pub const TERM_1: (NaiveDate, NaiveDate) = (day(2026, 9, 6), day(2027, 1, 3));
pub const TERM_2: (NaiveDate, NaiveDate) = (day(2027, 1, 3), day(2027, 3, 28));
pub const TERM_3: (NaiveDate, NaiveDate) = (day(2027, 3, 28), day(2027, 6, 27));
/// School breaks named for the season, never for a Hijri-fixed holiday (research R3). Exclusive ends.
pub const WINTER_BREAK: (NaiveDate, NaiveDate) = (day(2026, 12, 20), day(2027, 1, 3));
pub const SPRING_BREAK: (NaiveDate, NaiveDate) = (day(2027, 3, 28), day(2027, 4, 11));
/// The first day of every student's enrolment.
pub const ENROLLED_ON: NaiveDate = day(2026, 9, 1);

/// Ids: a counter in a range no other fixture uses, UUIDv7-shaped. The order the generator asks in
/// is fixed, so the ids are too.
#[derive(Clone, Debug)]
pub struct Ids(u128);

const ID_BASE: u128 = 0x0194_0000_0000_7000_8000_0000_0000_0000;

/// The template school's id.
pub const SCHOOL: Uuid = Uuid::from_u128(ID_BASE | 1);

impl Ids {
    pub fn new() -> Ids {
        Ids(0x1000)
    }

    pub fn id(&mut self) -> Uuid {
        self.0 += 1;
        Uuid::from_u128(ID_BASE | self.0)
    }
}

impl Default for Ids {
    fn default() -> Self {
        Ids::new()
    }
}

#[derive(Clone, Debug)]
pub struct Person {
    pub id: Uuid,
    pub name_ar: String,
    pub name_latin: String,
    /// `f` or `m` for every adult (staff, guardians, the adult learner); none for a child (feature 012 FR-019).
    pub form_of_address: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub id: Uuid,
    pub email: String,
}

#[derive(Clone, Debug)]
pub struct Membership {
    pub id: Uuid,
    pub person: Uuid,
    pub account: Option<Uuid>,
    pub role: &'static str,
    pub status: &'static str,
    pub created_by: Option<Uuid>,
}

#[derive(Clone, Debug)]
pub struct Grant {
    pub membership: Uuid,
    pub permission: &'static str,
    pub granted_by: Option<Uuid>,
    pub reason: &'static str,
}

#[derive(Clone, Debug)]
pub struct Number {
    pub person: Uuid,
    pub e164: String,
    pub verified: bool,
}

#[derive(Clone, Debug)]
pub struct Term {
    pub id: Uuid,
    pub label: &'static str,
    pub range: (NaiveDate, NaiveDate),
}

#[derive(Clone, Debug)]
pub struct Programme {
    pub id: Uuid,
    pub name: &'static str,
    pub days: Option<Vec<i16>>,
}

#[derive(Clone, Debug)]
pub struct Exception {
    pub id: Uuid,
    pub kind: &'static str,
    pub label: &'static str,
    pub range: (NaiveDate, NaiveDate),
    pub published: bool,
}

#[derive(Clone, Debug)]
pub struct StaffRow {
    pub teaching: bool,
    pub id: Uuid,
    pub person: Uuid,
    pub kind: &'static str,
    pub title: &'static str,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    /// (ISO weekday, from, to).
    pub windows: Vec<(i16, &'static str, &'static str)>,
}

#[derive(Clone, Debug)]
pub struct Student {
    pub id: Uuid,
    pub person: Uuid,
    pub number: String,
    pub sex: &'static str,
    pub dob: NaiveDate,
    pub adult: bool,
    pub status: &'static str,
    pub status_since: NaiveDate,
}

#[derive(Clone, Debug)]
pub struct Guardian {
    pub id: Uuid,
    pub person: Uuid,
    pub verified: bool,
}

#[derive(Clone, Debug)]
pub struct Link {
    pub id: Uuid,
    pub guardian: Uuid,
    pub student: Uuid,
    pub relationship: &'static str,
    pub priority: i16,
    pub attendance: bool,
    pub charges: bool,
    pub payer: bool,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub verified: bool,
}

#[derive(Clone, Debug)]
pub struct StatusChange {
    pub id: Uuid,
    pub student: Uuid,
    pub from: Option<&'static str>,
    pub to: &'static str,
    pub effective_on: NaiveDate,
    pub reason: &'static str,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub id: Uuid,
    pub programme: Uuid,
    pub label: &'static str,
    pub capacity: i32,
    pub teacher: Uuid,
}

#[derive(Clone, Debug)]
pub struct Enrolment {
    pub id: Uuid,
    pub group: Uuid,
    pub student: Uuid,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub id: Uuid,
    pub key: Uuid,
    pub group: Uuid,
    pub weekday: i16,
    pub start: &'static str,
    pub end: &'static str,
    pub teacher: Uuid,
    pub room: Uuid,
}

/// One audit event of the template's own history.
#[derive(Clone, Debug)]
pub struct Audit {
    pub id: Uuid,
    /// Days before the anchor week's first day.
    pub days_before: i64,
    pub action: &'static str,
    pub entity_type: &'static str,
    pub entity_id: Uuid,
}

/// Everything the template holds, built in memory and then written in one transaction.
#[derive(Default)]
pub struct Rows {
    pub director: Uuid,
    pub administrator: Uuid,
    pub finance_officer: Uuid,
    pub campus: Uuid,
    pub year: Uuid,
    pub terms: Vec<Term>,
    pub programmes: Vec<Programme>,
    pub rooms: Vec<(Uuid, &'static str)>,
    pub exceptions: Vec<Exception>,
    pub persons: Vec<Person>,
    pub accounts: Vec<Account>,
    pub memberships: Vec<Membership>,
    pub grants: Vec<Grant>,
    pub numbers: Vec<Number>,
    pub staff: Vec<StaffRow>,
    pub students: Vec<Student>,
    pub guardians: Vec<Guardian>,
    pub links: Vec<Link>,
    pub changes: Vec<StatusChange>,
    pub pairs: Vec<(Uuid, Uuid)>,
    pub groups: Vec<Group>,
    pub enrolments: Vec<Enrolment>,
    pub slots: Vec<Slot>,
    pub timetable: Uuid,
    pub publication: Uuid,
    pub changes_publication: Uuid,
    pub audit: Vec<Audit>,
    /// Feature 004: the absences, cover, registers and their follow-up (`attendance`).
    pub attendance: attendance::Data,
    pub inbox: inbox::Data,
    /// Feature 006: schedules, charges and the money received (`tuition`).
    pub tuition: tuition::Data,
    /// Feature 021: the equipment (`inventory`).
    pub inventory: Vec<inventory::Item>,
    /// Feature 047: the school activities (`activities`).
    pub activities: Vec<activities::Activity>,
    /// Feature 030: the teacher persona's ideas (`suggestions`).
    pub suggestions: Vec<suggestions::Suggestion>,
    /// Feature 031: school conversations (`conversations`).
    pub conversations: conversations::Data,
    // 040 behaviour notes
    pub behaviour: behaviour::Data,
    /// Feature 029: recitations and practice (`progress`).
    pub paper: paper::Data,
    pub progress: Vec<progress::Lesson>,
    pub progress_settings: Vec<progress::Setting>,
    pub progress_report: progress::Report,
    pub progress_homework: Vec<progress::Exercise>,
    pub progress_goals: Vec<(Uuid, Uuid, i16, i16, Uuid)>,
    /// (key, membership id, sort).
    pub personas: Vec<(&'static str, Uuid, i16)>,
    /// A pending invitation: (id, membership, email, token).
    pub invitation: Option<(Uuid, Uuid, String, &'static str)>,
    /// The students of the family of the guardian persona, and that guardian's person.
    pub guardian_persona: Option<(Uuid, Vec<Uuid>)>,
    pub student_persona: Option<Uuid>,
    /// Feature 020: two classmates of the student persona who also have an account: (student, membership).
    pub classmates: Vec<(Uuid, Uuid)>,
    pub adult_persona: Option<Uuid>,
    pub teacher_persona: Option<Uuid>,
    /// The number of families (an adult learner counts as their own).
    pub families: usize,
}

/// What a run did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing was there: written at this version.
    Written(i32),
    /// An older version was there: erased and rewritten.
    Rewritten { from: i32, to: i32 },
    /// The same version was there: nothing changed.
    Unchanged(i32),
}

/// Options of `seed demo-template`.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Also erase every copy (a release that cannot keep them).
    pub erase_copies: bool,
}

/// Builds the whole template in memory. Pure: no database.
pub fn build() -> Rows {
    let mut rows = Rows::default();
    let mut ids = Ids::new();
    let mut rng = rng::Rng::template();
    school::build(&mut rows, &mut ids);
    people::build(&mut rows, &mut ids);
    families::build(&mut rows, &mut ids, &mut rng);
    groups::build(&mut rows, &mut ids);
    timetable::build(&mut rows, &mut ids);
    personas::build(&mut rows, &mut ids);
    // Feature 004: after the personas, whose memberships it uses.
    attendance::build(&mut rows, &mut ids);
    // Feature 059
    pupil_absences::build(&mut rows);
    // Feature 012: after the families and the personas, whose people it addresses and opens for.
    let inbox = inbox::build(&mut rows, &mut ids);
    rows.inbox = inbox;
    // Feature 006: last, so that the ids before it stay as they were.
    rows.tuition = tuition::build(&rows, &mut ids);
    // Feature 021: last, for the same reason.
    rows.inventory = inventory::build(&rows, &mut ids);
    // Feature 029: last, for the same reason.
    rows.progress = progress::build(&rows, &mut ids);
    rows.progress_settings = progress::settings(&rows, &mut ids);
    rows.progress_report = progress::report(&rows, &mut ids);
    rows.progress_homework = progress::homework(&rows, &mut ids);
    rows.progress_goals = progress::goals(&rows.progress_report, &mut ids);
    // Feature 030: last, for the same reason.
    rows.suggestions = suggestions::build(&mut ids);
    // Feature 031: last, so prior deterministic ids stay unchanged.
    rows.conversations = conversations::build(&mut ids);
    // 040 behaviour notes: last, so prior deterministic ids stay unchanged.
    rows.behaviour = behaviour::build(&rows, &mut ids);
    // Feature 047: last, so prior deterministic ids stay unchanged.
    rows.activities = activities::build(&rows, &mut ids);
    // Feature 061: last, so prior deterministic ids stay unchanged.
    rows.paper = paper::build(&rows, &mut ids);
    rows
}

/// The stored hash of the pending invitation's fictional token (the token is not a secret and is
/// never offered: nobody can accept this invitation).
pub fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Writes the template. See the module documentation.
pub async fn demo_template(client: &mut Client, options: &Options) -> Result<Outcome> {
    let tx = client.transaction().await?;
    tx.execute("SELECT pg_advisory_xact_lock(hashtextextended('manbitna.demo.template', 0))", &[]).await?;
    let has_demo = tx
        .query_one("SELECT to_regprocedure('app.demo_make_copy(bytea, date)') IS NOT NULL", &[])
        .await?
        .get::<_, bool>(0);
    if !has_demo {
        return Err("this database has no demo migration: run `migrate up --demo` first".into());
    }
    if options.erase_copies {
        let copies: Vec<Uuid> = tx.query("SELECT school_id FROM public.demo_copies ORDER BY school_id", &[]).await?
            .iter().map(|r| r.get(0)).collect();
        for copy in &copies {
            tx.execute("SELECT app.demo_erase_copy($1)", &[copy]).await?;
        }
        if !copies.is_empty() {
            println!("seed: erased {} demo copies", copies.len());
        }
    }
    let present: Option<i32> = tx
        .query_opt("SELECT version FROM public.demo_template", &[])
        .await?
        .map(|r| r.get(0));
    let outcome = match present {
        Some(v) if v == VERSION => {
            tx.commit().await?;
            return Ok(Outcome::Unchanged(v));
        }
        Some(v) if v > VERSION => {
            return Err(format!("the database holds template version {v}, newer than this seed ({VERSION})").into());
        }
        Some(v) => {
            let template: Uuid = tx.query_one("SELECT school_id FROM public.demo_template", &[]).await?.get(0);
            tx.execute("SELECT app.demo_erase_school($1)", &[&template]).await?;
            // The erase opened a maintenance window for the template's id that lasts as long as this
            // transaction. Closed here, the rewrite passes the guards and the triggers as a first
            // write does: with the window open, the school's insert would not create its attendance
            // settings and mode period, and the template's copies would expect no register at all.
            tx.execute("DELETE FROM app.school_maintenance WHERE xid = pg_current_xact_id()", &[]).await?;
            Outcome::Rewritten { from: v, to: VERSION }
        }
        None => {
            // A school with the template's id and no row of demo_template is a leftover of a failed
            // run in an older seed: refuse rather than guess.
            let stray: bool = tx.query_one("SELECT EXISTS (SELECT FROM public.schools WHERE id = $1)", &[&SCHOOL]).await?.get(0);
            if stray {
                return Err("a school with the template's id exists without a demo_template row".into());
            }
            Outcome::Written(VERSION)
        }
    };
    let rows = build();
    write(&tx, &rows).await?;
    // Not in the reviewer school, which is a production database.
    operator::write(&tx, &rows).await?;
    tx.execute(
        "INSERT INTO public.demo_template (school_id, version, anchor_week) VALUES ($1, $2, $3)",
        &[&SCHOOL, &VERSION, &ANCHOR],
    )
    .await?;
    tx.commit().await?;
    Ok(outcome)
}

/// The store reviewer school's slug (feature 036).
pub const REVIEWER_SLUG: &str = "review";

/// What `seed reviewer-school` did.
#[derive(Debug, PartialEq, Eq)]
pub enum ReviewerOutcome {
    Written,
    /// The school was there; its director's address and status were checked.
    AlreadyThere,
}

/// `seed reviewer-school --email <address>` (feature 036 research R6): the template's rows as an
/// ordinary active school, slug [`REVIEWER_SLUG`], whose director signs in with `email`. For a
/// database without the demo migrations (production); refused on a database that has them, where
/// the ids are the template's. Idempotent: a second run only keeps the address and status.
pub async fn reviewer_school(client: &mut Client, email: &str) -> Result<ReviewerOutcome> {
    let tx = client.transaction().await?;
    tx.execute("SELECT pg_advisory_xact_lock(hashtextextended('manbitna.reviewer.school', 0))", &[]).await?;
    let demo: bool = tx.query_one("SELECT to_regclass('public.demo_template') IS NOT NULL", &[]).await?.get(0);
    if demo {
        return Err("this database has the demo migrations: the reviewer school is for production only".into());
    }
    let present: bool = tx.query_one("SELECT EXISTS (SELECT FROM public.schools WHERE id = $1)", &[&SCHOOL]).await?.get(0);
    let (outcome, director_account) = if present {
        let existing: Uuid = tx
            .query_opt(
                "SELECT account_id FROM public.memberships \
                  WHERE school_id = $1 AND role = 'director' AND status = 'active' AND account_id IS NOT NULL \
                  ORDER BY created_at, id \
                  LIMIT 1",
                &[&SCHOOL],
            )
            .await?
            .ok_or("the existing reviewer school has no active director account")?
            .get(0);
        (ReviewerOutcome::AlreadyThere, existing)
    } else {
        let r = build();
        let director_account = r
            .memberships
            .iter()
            .find(|m| m.id == r.director)
            .and_then(|m| m.account)
            .ok_or("the template's director has no account")?;
        write(&tx, &r).await?;
        tx.execute("UPDATE public.schools SET slug = $2, status = 'active' WHERE id = $1", &[&SCHOOL, &REVIEWER_SLUG]).await?;
        (ReviewerOutcome::Written, director_account)
    };
    tx.execute(
        "UPDATE public.accounts SET email = $2::text::citext WHERE id = $1 AND email IS DISTINCT FROM $2::text::citext",
        &[&director_account, &email],
    )
    .await?;
    tx.commit().await?;
    Ok(outcome)
}

fn ts(date: NaiveDate, time: &str) -> String {
    format!("{date}T{time}Z")
}

async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let school = SCHOOL;
    school::write_school(tx, r).await?;

    // Accounts, people, roles and grants.
    for a in &r.accounts {
        tx.execute("INSERT INTO public.accounts (id, email) VALUES ($1, $2::text::citext)", &[&a.id, &a.email]).await?;
    }
    let p_ids: Vec<Uuid> = r.persons.iter().map(|p| p.id).collect();
    let p_ar: Vec<&str> = r.persons.iter().map(|p| p.name_ar.as_str()).collect();
    let p_latin: Vec<&str> = r.persons.iter().map(|p| p.name_latin.as_str()).collect();
    let p_search: Vec<String> = r.persons.iter().map(|p| db::persons::name_search(Some(&p.name_ar), Some(&p.name_latin))).collect();
    let p_form: Vec<Option<&str>> = r.persons.iter().map(|p| p.form_of_address).collect();
    tx.execute(
        "INSERT INTO public.persons (id, school_id, name_ar, name_latin, name_search, form_of_address) \
         SELECT p.id, $1, p.ar, p.latin, p.search, p.form FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[]) AS p(id, ar, latin, search, form)",
        &[&school, &p_ids, &p_ar, &p_latin, &p_search, &p_form],
    )
    .await?;
    for m in &r.memberships {
        tx.execute(
            "INSERT INTO public.memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, $6::text::membership_status, $7, $8)",
            &[&m.id, &school, &m.person, &m.account, &m.role, &m.status, &day(2026, 8, 15), &m.created_by],
        )
        .await?;
    }
    for g in &r.grants {
        tx.execute(
            "INSERT INTO public.permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
             VALUES (app.uuid_v7(), $1, $2, $3::text::permission, $4, $5)",
            &[&school, &g.membership, &g.permission, &g.granted_by, &g.reason],
        )
        .await?;
    }
    if let Some((id, membership, email, token)) = &r.invitation {
        tx.execute(
            "INSERT INTO public.invitations (id, school_id, membership_id, email, token_hash, created_at, expires_at, created_by, sent_at) \
             VALUES ($1, $2, $3, $4::text::citext, $5, $6::text::timestamptz, $7::text::timestamptz, $8, $6::text::timestamptz)",
            &[id, &school, membership, email, &token_hash(token), &ts(ANCHOR - chrono::Duration::days(3), "09:00:00"),
              &ts(ANCHOR + chrono::Duration::days(8), "09:00:00"), &r.director],
        )
        .await?;
    }

    school::write_calendar(tx, r).await?;
    people::write(tx, r).await?;
    families::write(tx, r).await?;
    groups::write(tx, r).await?;
    timetable::write(tx, r).await?;
    personas::write(tx, r).await?;
    profile_photos::write(tx, r).await?;
    // 061 teachers on paper (written before attendance so 060 FR-026's photo-read register can link to sheet #2).
    paper::write(tx, &r.paper).await?;
    // Feature 004: the registers need the sessions the timetable materialised, and the template's system context.
    attendance::write(tx, r).await?;
    inbox::write(tx, r).await?;
    tuition::write(tx, r).await?;
    inventory::write(tx, r).await?;
    suggestions::write(tx, r).await?;
    conversations::write(tx, r).await?;
    progress::write(tx, r).await?;
    // 039 exceptional session
    extra_sessions::write(tx, r).await?;
    // 038 guardian presence request: last, on top of the inbox, families and the cancelled session.
    presence::write(tx, r).await?;
    // After presence, whose group request belongs to the latest cancelled session.
    session_cancel::write(tx, r).await?;
    // 040 behaviour notes
    behaviour::write(tx, r).await?;
    // 046 data views
    data_views::write(tx, r).await?;
    // Feature 047
    activities::write(tx, r).await?;
    // Feature 049
    insurance::write(tx, r).await?;
    // Feature 059: after the registers and the personas.
    pupil_absences::write(tx, r).await?;
    voice_lessons::write(tx).await?;
    tx.execute(
        "INSERT INTO notification_center_entries
          (school_id, recipient_membership_id, event_kind, occurrence_id, target_id, occurred_at)
         SELECT school_id, $2::uuid, 'suggestion_submitted', id, id, sent_at
         FROM suggestions WHERE school_id = $1
         UNION ALL
         SELECT school_id, $2, 'behaviour_note', id, id, sent_at
         FROM behaviour_notes WHERE school_id = $1 AND audience <> 'guardians'
         UNION ALL
         SELECT school_id, $2, 'cover_work', id, id, reported_at
         FROM teacher_absences WHERE school_id = $1 AND status <> 'withdrawn'
         UNION ALL
         SELECT school_id, $2, 'presence_escalation', id, request_id, at
         FROM presence_request_events WHERE school_id = $1 AND kind = 'escalated'
         UNION ALL
         SELECT school_id, $2, 'extra_session', id, session_id, at
         FROM extra_session_events WHERE school_id = $1 AND kind IN ('added', 'edited', 'cancelled')
         UNION ALL
         SELECT school_id, $2, 'pupil_absence', id, student_id, created_at
         FROM pupil_absence_notices WHERE school_id = $1 AND channel IN ('app', 'web')",
        &[&SCHOOL, &r.director],
    ).await?;
    tx.execute(
        "INSERT INTO notification_center_reads (school_id, recipient_membership_id, alert_id)
         SELECT school_id, recipient_membership_id, id FROM notification_center_entries
          WHERE school_id = $1 ORDER BY occurred_at, id LIMIT 1",
        &[&SCHOOL],
    ).await?;
    write_audit(tx, r).await?;
    Ok(())
}

async fn write_audit(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let director_account = r.memberships.iter().find(|m| m.id == r.director).and_then(|m| m.account);
    for a in &r.audit {
        let when = ts(ANCHOR - chrono::Duration::days(a.days_before), "08:30:00");
        tx.execute(
            "INSERT INTO public.audit_events (id, school_id, occurred_at, actor_kind, actor_account_id, actor_membership_id, \
                 action, entity_type, entity_id, request_id) \
             VALUES ($1, $2, $3::text::timestamptz, 'user', $4, $5, $6, $7, $8, $9)",
            &[&a.id, &SCHOOL, &when, &director_account, &r.director, &a.action, &a.entity_type, &a.entity_id, &a.id],
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_template_is_built_the_same_way_every_time() {
        let a = build();
        let b = build();
        assert_eq!(a.persons.len(), b.persons.len());
        assert!(a.persons.iter().zip(&b.persons).all(|(x, y)| x.id == y.id && x.name_ar == y.name_ar && x.name_latin == y.name_latin));
        assert!(a.students.iter().zip(&b.students).all(|(x, y)| x.dob == y.dob && x.number == y.number));
        assert!(a.slots.iter().zip(&b.slots).all(|(x, y)| x.id == y.id && x.weekday == y.weekday && x.start == y.start));
    }

    #[test]
    fn the_anchor_week_is_a_sunday_in_week_13_of_term_1() {
        use chrono::Datelike;
        assert_eq!(ANCHOR.weekday(), chrono::Weekday::Sun);
        assert_eq!((ANCHOR - TERM_1.0).num_days() / 7 + 1, 13);
        assert!(TERM_1.0 <= ANCHOR && ANCHOR < TERM_1.1);
        for (from, to) in [TERM_1, TERM_2, TERM_3, WINTER_BREAK, SPRING_BREAK] {
            assert_eq!(from.weekday(), chrono::Weekday::Sun, "{from}");
            assert_eq!(to.weekday(), chrono::Weekday::Sun, "{to}");
        }
        assert_eq!(YEAR_START.weekday(), chrono::Weekday::Sun);
        assert!(TERM_1.1 == TERM_2.0 && TERM_2.1 == TERM_3.0 && TERM_3.1 < YEAR_END);
    }

    #[test]
    fn the_content_matches_data_model_md() {
        let r = build();
        assert_eq!(r.staff.len(), 12, "12 staff");
        assert_eq!(r.staff.iter().filter(|s| s.kind == "external").count(), 1);
        assert_eq!(r.staff.iter().filter(|s| s.kind == "occasional").count(), 1);
        assert!(r.staff.iter().all(|s| !s.windows.is_empty()), "each with availability");
        assert_eq!(r.students.len(), 100, "about 100 students");
        assert_eq!(r.students.iter().filter(|s| s.status == "applicant").count(), 3, "3 applicants");
        assert_eq!(r.students.iter().filter(|s| s.status == "withdrawn").count(), 1, "a withdrawn student");
        assert_eq!(r.students.iter().filter(|s| s.adult).count(), 1, "an adult learner");
        assert!((55..=62).contains(&r.families), "about 60 families: {}", r.families);
        assert_eq!(r.groups.len(), 8, "8 groups");
        assert_eq!(r.programmes.len(), 3);
        assert_eq!(r.rooms.len(), 6);
        assert_eq!(r.terms.len(), 3);
        assert_eq!(r.personas.len(), 7);
        let full = r.groups.iter().filter(|g| {
            let members = r.enrolments.iter().filter(|e| e.group == g.id && e.ends_on.is_none()).count();
            i32::try_from(members).unwrap() == g.capacity
        });
        assert_eq!(full.count(), 1, "one group at capacity");
        assert!(r.numbers.iter().any(|n| !n.verified), "unverified numbers");
        assert!(r.links.iter().any(|l| l.ends_on.is_some() && l.ends_on > Some(ANCHOR)), "a pending link change");
    }

    #[test]
    fn every_id_is_distinct_and_every_reference_resolves() {
        let r = build();
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        ids.extend(r.persons.iter().map(|p| p.id));
        ids.extend(r.accounts.iter().map(|a| a.id));
        ids.extend(r.memberships.iter().map(|m| m.id));
        ids.extend(r.staff.iter().map(|s| s.id));
        ids.extend(r.students.iter().map(|s| s.id));
        ids.extend(r.guardians.iter().map(|g| g.id));
        ids.extend(r.links.iter().map(|l| l.id));
        ids.extend(r.groups.iter().map(|g| g.id));
        ids.extend(r.enrolments.iter().map(|e| e.id));
        ids.extend(r.slots.iter().map(|s| s.id));
        for id in &ids {
            assert!(seen.insert(*id), "duplicate id {id}");
        }
        let persons: HashSet<Uuid> = r.persons.iter().map(|p| p.id).collect();
        assert!(r.students.iter().all(|s| persons.contains(&s.person)));
        assert!(r.guardians.iter().all(|g| persons.contains(&g.person)));
        assert!(r.staff.iter().all(|s| persons.contains(&s.person)));
        assert!(r.memberships.iter().all(|m| persons.contains(&m.person)));
        let students: HashSet<Uuid> = r.students.iter().map(|s| s.id).collect();
        let guardians: HashSet<Uuid> = r.guardians.iter().map(|g| g.id).collect();
        assert!(r.links.iter().all(|l| students.contains(&l.student) && guardians.contains(&l.guardian)));
        let groups: HashSet<Uuid> = r.groups.iter().map(|g| g.id).collect();
        assert!(r.enrolments.iter().all(|e| groups.contains(&e.group) && students.contains(&e.student)));
        let staff: HashSet<Uuid> = r.staff.iter().map(|s| s.id).collect();
        assert!(r.groups.iter().all(|g| staff.contains(&g.teacher)));
        assert!(r.slots.iter().all(|s| groups.contains(&s.group) && staff.contains(&s.teacher)));
    }

    #[test]
    fn every_adult_has_a_form_of_address_that_matches_the_first_name_and_a_child_has_none() {
        let r = build();
        let adults: HashSet<Uuid> = r
            .staff
            .iter()
            .map(|s| s.person)
            .chain(r.guardians.iter().map(|g| g.person))
            .chain(r.students.iter().filter(|s| s.adult).map(|s| s.person))
            .chain(r.persons.iter().filter(|p| people::OUTSIDE.iter().any(|x| x.latin == p.name_latin)).map(|p| p.id))
            .collect();
        for p in &r.persons {
            if !adults.contains(&p.id) {
                assert_eq!(p.form_of_address, None, "a child: {}", p.name_latin);
                continue;
            }
            let first = p.name_ar.split(' ').next().unwrap_or_default();
            let expected = if names::FEMALE_GIVEN.iter().any(|n| n.0 == first) {
                Some("f")
            } else if names::MALE_GIVEN.iter().any(|n| n.0 == first) {
                Some("m")
            } else {
                None
            };
            // A name of the lists fixes the form; the other adults (the fixed staff and the adult learner) have their own.
            assert!(p.form_of_address.is_some_and(|f| expected.is_none_or(|e| e == f)), "{} {:?}", p.name_latin, p.form_of_address);
        }
        let director = r.memberships.iter().find(|m| m.id == r.director).map(|m| m.person).and_then(|id| r.persons.iter().find(|p| p.id == id));
        assert_eq!(director.and_then(|p| p.form_of_address), Some("f"));
    }

    #[test]
    fn the_weeks_around_the_anchor_leave_exactly_three_registers_unsent_last_week() {
        let r = build();
        let group_by_id = |id: Uuid| r.groups.iter().position(|g| g.id == id).unwrap();
        // Last week's group-days with a slot, minus the registers written, minus the cancelled session.
        let last = ANCHOR - chrono::Duration::days(7);
        let mut owed = Vec::new();
        for slot in &r.slots {
            let date = last + chrono::Duration::days(i64::from(slot.weekday % 7));
            let first = r.slots.iter().filter(|s| s.group == slot.group && s.weekday == slot.weekday).map(|s| s.start).min();
            if first != Some(slot.start) {
                continue;
            }
            let written = r.attendance.registers.iter().any(|reg| r.groups[reg.group].id == slot.group && reg.date == date);
            let cancelled = r.attendance.decisions.iter().any(|d| d.kind == "cancelled" && r.groups[d.group].id == slot.group && d.date == date);
            if !written && !cancelled {
                owed.push((group_by_id(slot.group), date));
            }
        }
        assert_eq!(owed.len(), 3, "{owed:?}");
        // And the one contract that ends inside the 120 days after the anchor ends on day 60.
        let inside: Vec<_> = r.staff.iter().filter_map(|s| s.ends_on).filter(|e| *e > ANCHOR && *e <= ANCHOR + chrono::Duration::days(120)).collect();
        assert_eq!(inside, vec![ANCHOR + chrono::Duration::days(60)]);
    }

    #[test]
    fn no_real_address_or_number_appears() {
        let r = build();
        assert!(r.accounts.iter().all(|a| a.email.ends_with("@demo.manbitna.invalid")));
        // Numbers are in the fictional ranges of the fixtures: 0555/0770 style mobiles with a run of zeros.
        assert!(r.numbers.iter().all(|n| n.e164.starts_with("+213555") && n.e164.len() == 13), "{:?}", r.numbers.iter().find(|n| !n.e164.starts_with("+213555")));
    }

    #[test]
    fn no_two_slots_of_a_group_a_room_or_a_teacher_overlap() {
        let r = build();
        for (i, a) in r.slots.iter().enumerate() {
            for b in &r.slots[i + 1..] {
                if a.weekday != b.weekday || !(a.start < b.end && b.start < a.end) {
                    continue;
                }
                assert!(a.group != b.group, "group clash {a:?} {b:?}");
                assert!(a.room != b.room, "room clash {a:?} {b:?}");
                assert!(a.teacher != b.teacher, "teacher clash {a:?} {b:?}");
            }
        }
    }
}
