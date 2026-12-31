//! Guardian and student homes, web (feature 001 T060; FR-015, FR-016; web-routes.md "Role homes").
//!
//! `GET /s/{slug}/guardian/` is the child chooser: the children the guardian is linked to today,
//! nobody else's. `GET /s/{slug}/guardian/child/{studentId}` is one child's page; the access policy
//! asks the family `RelationshipProvider` before anything of the child is read, and a child who is
//! not linked answers 403 (quickstart V3). `GET /s/{slug}/student/` shows the student's own record
//! and the sections of the student's home, and nothing about anyone else.
//!
//! `GET /s/{slug}/student/profile` is the student's own record (feature 002 T060): their name, school
//! ID, date of birth and status, and nothing about any guardian. The profile block of both pages is
//! 002's partial `students/_child_profile.html`; a child who is no longer enrolled is shown with the
//! chip «غير مسجّل» and their history only.
//!
//! Both homes are served from `web::home` (which owns `/s/{slug}/{role}/`) through [`guardian_home`]
//! and [`student_home`]; the child page's route is here. The shared decisions are in
//! `crate::family`, which the JSON API uses too.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::family::{Child, Own, Refusal};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, home_path, layout_for_actor, may, translator_for_actor};
use crate::render::SchoolFormat;
use crate::students::status_word;
use crate::ui::{Detail, HeaderAction};
use crate::web::home::{notice_links, recent_notices};
use crate::web::{no_store, render};

pub mod attendance;
pub mod home;
pub mod schedule;
pub mod statement;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/child/{student_id}", get(child))
        .merge(schedule::routes())
        .merge(attendance::routes())
        .merge(statement::routes())
        .route("/s/{slug}/{role}/profile", get(student_profile))
        .route("/s/{slug}/{role}/child/{student_id}/changes/seen", axum::routing::post(seen))
}

/// Whether a student is in current enrolment: `applicant` and `enrolled`. The others are shown with
/// the chip «غير مسجّل» and their history only.
fn is_current(status: domain::students::StudentStatus) -> bool {
    matches!(status, domain::students::StudentStatus::Applicant | domain::students::StudentStatus::Enrolled)
}

/// The status chip of a family view: the status word while enrolled, «غير مسجّل» after.
fn status_chip(tr: Translator, status: domain::students::StudentStatus, sex: domain::students::Sex) -> String {
    if is_current(status) { status_word(tr, status, sex) } else { tr.t("family-not-enrolled") }
}

fn gender_of(female: bool) -> i18n::Gender {
    if female { i18n::Gender::Female } else { i18n::Gender::Male }
}

/// One row of the chooser.
pub struct ChildRow {
    pub name: String,
    pub secondary: String,
    pub href: String,
    pub status: String,
}

/// The family home (012 US3, FR-023, FR-024): a guardian's selected child or a student's own record.
#[derive(Template)]
#[template(path = "homes/guardian.html")]
struct FamilyHome {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    greeting: String,
    sub: String,
    switch_label: String,
    children: Vec<home::ChildTab>,
    family: Option<home::FamilyView>,
    actions: Vec<crate::ui::Stat>,
    notice: Option<crate::web::home::NoticeLink>,
    notices_href: String,
    empty: String,
    // 040 behaviour notes: open notes as Home action cards (040 FR-014).
    behaviour: Vec<crate::web::behaviour::HomeCard>,
    /// 038 FR-018: open urgent presence requests, pinned above the child's day.
    urgent: Vec<crate::web::presence::GuardianCard>,
    /// The other open requests, with what waits for an answer (005 FR-033).
    presence: Vec<crate::web::presence::GuardianCard>,
    voice_cards: Vec<crate::web::voice_lessons::HomeCard>,
    /// 047: the invitations of activities to come that wait for an answer, and the others, one line each.
    activities: Vec<crate::web::activities::family::Card>,
    answered: Vec<crate::web::activities::family::Card>,
    /// 047: the person's own supervisions.
    duties: Vec<crate::web::activities::supervisor::Card>,
    /// 059: «إبلاغ عن غياب» for the selected child; empty without a verified link.
    absence_href: String,
    /// 064 FR-032: the changed lessons of the guardian's children.
    changes: Vec<ChangeCard>,
}

struct ChangeCard {
    card: crate::family_changes::Card,
    /// What «فهمت» posts back: `source:id` of each line.
    items: String,
    seen_href: String,
    week_href: String,
    more: String,
}

async fn seen(auth: Auth, axum::extract::Extension(db): axum::extract::Extension<Db>, Path(p): Path<HashMap<String, String>>, body: axum::body::Bytes) -> Result<Response, Problem> {
    let student = p.get("student_id").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let items: Vec<(String, Uuid)> = crate::forms::Form::parse(&body)
        .text("items")
        .split(' ')
        .filter_map(|i| i.split_once(':').and_then(|(source, id)| Some((source.to_string(), Uuid::parse_str(id).ok()?))))
        .filter(|(source, _)| matches!(source.as_str(), "timetable_change" | "session_cancellation" | "extra_session"))
        .collect();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != domain::Role::Guardian || !db::timetable_changes::family::dismiss(&req, student, &items).await.map_err(|e| auth.internal(e))? {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let home = home_path(&req.actor.school.slug, req.actor.role);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(axum::response::IntoResponse::into_response(axum::response::Redirect::to(&home))))
}

#[derive(Template)]
#[template(path = "family/child.html")]
#[allow(dead_code)]
struct ChildPage {
    photo: Option<String>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    school_number: String,
    status_label: String,
    relationship: String,
    profile_title: String,
    details: Vec<Detail>,
    /// A student who is no longer enrolled: the profile and the history, nothing current.
    history_only: bool,
    history_note: String,
    /// The child's week (feature 003 US6): a link to `…/child/{id}/schedule`.
    schedule_title: String,
    schedule_open: String,
    schedule_href: String,
    show_attendance: bool,
    /// The latest released marks and where the rest is.
    attendance: Vec<crate::web::home::RegisterLink>,
    attendance_href: String,
    /// The latest announcements about this child.
    notices: Vec<crate::web::home::NoticeLink>,
    notices_href: String,
    show_statement: bool,
    statement_title: String,
    statement_empty: String,
    statement_columns: Vec<crate::ui::Column>,
    statement_rows: Vec<crate::ui::TableRow>,
    /// 038 FR-019: «طلبات المدرسة», this child's requests, open first then past.
    // 040 behaviour notes: «ملاحظات المعلّمين» under «طلبات المدرسة» (040 FR-015).
    behaviour: Vec<crate::web::behaviour::FamilyRow>,
    presence: Vec<crate::web::presence::GuardianCard>,
    voice_cards: Vec<crate::web::voice_lessons::HomeCard>,
    /// 047 FR-009: «الأنشطة», this child's invitations, past ones included.
    activities: Vec<crate::web::activities::family::Card>,
    /// 059: «إبلاغات الغياب», the ones not over, latest days first; `None` without a verified link.
    absences: Option<Vec<crate::web::pupil_absences::Item>>,
    absences_href: String,
    absence_new_href: String,
}

/// The guardian's home (012 US3): the children as a switcher and the selected child's day. `child`
/// is the `?child=` query, honoured only for a child linked to the guardian today (T061) and then remembered
/// for the other family pages (012 FR-023). The request is committed here.
pub async fn guardian_home(auth: &Auth, req: Request<'_>, child: Option<&str>, headers: &HeaderMap, now: chrono::DateTime<chrono::Utc>, config: &Config) -> Result<Response, Problem> {
    let actor = req.actor.clone();
    let today = actor.school.today;
    let linked = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
    let memberships =
        db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let tr = translator_for_actor(&actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let notice_rows = recent_notices(&req, tr).await.map_err(|e| crate::inbox::problem(auth, e))?;
    let root = home_path(&actor.school.slug, actor.role);
    let chosen = home::selected(&linked, child, home::last_child(headers, &actor));
    let mut family = None;
    if let Some(id) = chosen
        && let Ok(c) = crate::family::load_child(&req, id).await.map_err(|e| auth.internal(e))?
    {
        let (entries, sessions) = child_day(&req, id, db::timetable::reads::Reach::Guardian, c.attendance, today).await.map_err(|e| auth.internal(e))?;
        let name = display_name(c.record.name_ar.as_deref(), c.record.name_latin.as_deref());
        let mut v = home::view(name, &c.record.school_number, format!("{root}child/{id}"), c.attendance, &entries, &sessions, today, &actor.school.weekend_days, c.record.sex.is_female(), &fmt, tr);
        if !is_current(c.record.status) {
            v.note = tr.t("family-not-enrolled");
        }
        v.progress_href = crate::web::progress::href(&actor.school.slug, actor.role, id);
        family = Some(v);
    }
    let enquiry_child = enquiry_for(&req, auth, chosen).await?;
    let names: Vec<(Uuid, String)> = linked.iter().map(|c| (c.student_id, display_name(c.name_ar.as_deref(), c.name_latin.as_deref()))).collect();
    let presence = crate::web::presence::guardian_cards(&req, tr, None, &names).await.map_err(|e| auth.internal(e))?;
    let activities = crate::web::activities::family::cards(&req, tr, None, &names, true, now.timestamp_millis() as u64).await.map_err(|e| auth.internal(e))?;
    let duties = crate::web::activities::supervisor::cards(&req, tr, now.timestamp_millis() as u64).await.map_err(|e| auth.internal(e))?;
    // 040 behaviour notes: the open notes' Home cards (FR-014).
    let behaviour = crate::web::behaviour::home_cards(&req, tr, &names).await.unwrap_or_default();
    // 006: the statement link, also for someone billed who is no longer anyone's payer today.
    let changes = crate::family_changes::cards(&req, tr).await.map_err(|e| auth.internal(e))?;
    let changes = changes
        .into_iter()
        .map(|card| {
            let child = format!("{}child/{}", home_path(&actor.school.slug, actor.role), card.student_id);
            ChangeCard {
                items: card.items.iter().map(|l| format!("{}:{}", l.source, l.id)).collect::<Vec<_>>().join(" "),
                seen_href: format!("{child}/changes/seen"),
                week_href: card.items.first().map(|l| format!("{child}/schedule?week={}", l.week)).unwrap_or_default(),
                more: match card.more {
                    0 => String::new(),
                    n => tr.t_args("change-card-more", &Args::new().num("count", n as i64)),
                },
                card,
            }
        })
        .collect();
    let pays = linked.iter().any(|c| c.is_payer)
        || db::tuition::reads::has_account(&req.tx, actor.person_id).await.map_err(|e| auth.internal(e))?;
    let voice_cards = crate::web::voice_lessons::cards(&req, auth, chosen, config).await?;
    // 059 FR-001: only through a verified link.
    let absence_href = match chosen {
        Some(id) if crate::pupil_absences::offered(&req, id).await => {
            crate::page::with_return(&format!("{}?new=1", crate::web::pupil_absences::path(&actor, id)), &format!("{root}?child={id}"))
        }
        _ => String::new(),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;

    let children = linked
        .iter()
        .map(|c| home::ChildTab {
            name: display_name(c.name_ar.as_deref(), c.name_latin.as_deref()),
            note: domain::students::StudentStatus::parse(&c.status)
                .filter(|s| !is_current(*s))
                .map(|_| tr.t("family-not-enrolled"))
                .unwrap_or_default(),
            href: format!("{root}?child={}", c.student_id),
            selected: Some(c.student_id) == chosen,
        })
        .collect::<Vec<_>>();
    let person = crate::page::display_name_for(tr.lang, actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
    let sub = format!(
        "{} · {}",
        crate::page::role_title(tr, actor.role, actor.form_of_address.as_deref()),
        children.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join("، ")
    );
    let response = page(changes, auth, &actor, tr, &memberships, person, if children.is_empty() { String::new() } else { sub }, children, family, enquiry_child, notice_rows, tr.t("empty-child-chooser"), now, pays, presence, voice_cards, behaviour, activities, duties, absence_href)?;
    Ok(match (child, chosen) {
        (Some(_), Some(id)) => home::remember_child(response, &actor, id),
        _ => response,
    })
}

async fn enquiry_for(req: &Request<'_>, auth: &Auth, child: Option<Uuid>) -> Result<Option<Uuid>, Problem> {
    let Some(child) = child else { return Ok(None) };
    let allowed = db::inbox::question_children(req).await.map_err(|e| crate::inbox::problem(auth, e))?;
    Ok(allowed.iter().any(|c| c.id == child).then_some(child))
}

/// The released marks of the child's week (when the link or the student receives attendance) and
/// the sessions from today onward, each through its own guarded read.
async fn child_day(
    req: &Request<'_>,
    student: Uuid,
    reach: db::timetable::reads::Reach,
    receives_attendance: bool,
    today: chrono::NaiveDate,
) -> db::Result<(Vec<db::registers::FamilyEntry>, Vec<db::timetable::reads::SessionView>)> {
    let week = home::school_week(today, &req.actor.school.weekend_days);
    let from = week.first().copied().unwrap_or(today);
    let entries = if receives_attendance {
        db::registers::family_attendance(&req.tx, student, from, today + chrono::Duration::days(1)).await?.map(|v| v.entries).unwrap_or_default()
    } else {
        Vec::new()
    };
    let sessions = db::timetable::reads::family_week(
        &req.tx,
        req.actor.person_id,
        reach,
        student,
        today,
        today,
        today + chrono::Duration::days(8),
    )
    .await?
    .map(|w| w.sessions)
    .unwrap_or_default();
    Ok((entries, sessions))
}

#[allow(clippy::too_many_arguments)]
fn page(
    changes: Vec<ChangeCard>,
    auth: &Auth,
    actor: &db::context::Actor,
    tr: Translator,
    memberships: &[db::context::MembershipChoice],
    person: String,
    sub: String,
    children: Vec<home::ChildTab>,
    family: Option<home::FamilyView>,
    enquiry_child: Option<Uuid>,
    notices: Vec<crate::web::home::NoticeLink>,
    empty: String,
    now: chrono::DateTime<chrono::Utc>,
    pays: bool,
    presence: Vec<crate::web::presence::GuardianCard>,
    voice_cards: Vec<crate::web::voice_lessons::HomeCard>,
    behaviour: Vec<crate::web::behaviour::HomeCard>, // 040 behaviour notes
    activities: Vec<crate::web::activities::family::Card>, // 047
    duties: Vec<crate::web::activities::supervisor::Card>,
    absence_href: String, // 059
) -> Result<Response, Problem> {
    let fmt = SchoolFormat::new(&actor.school, tr);
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let (urgent, presence) = presence.into_iter().partition(|c| c.urgent);
    let (activities, answered) = activities.into_iter().partition(|c| c.ask);
    let page = FamilyHome {
        layout: layout_for_actor(actor, tr, tr.t("home-title")),
        shell: Shell::new(actor, tr, memberships, auth.school_host.as_ref()).at(&auth.path),
        greeting: tr.t_args(crate::homes::greeting_key(&fmt, now), &Args::new().str("name", person)),
        sub,
        switch_label: tr.t("section-child-chooser"),
        children,
        family,
        actions: {
            let mut list = if may(actor, domain::Action::ViewInbox) { home::actions(actor.school.contact_phone.as_deref(), &root, enquiry_child, tr) } else { Vec::new() };
            // 006: a payer reaches the statement from the home.
            if pays {
                list.push(crate::ui::Stat { kind: "wallet".into(), label: tr.t("tuition-statement-title"), value: format!("{root}/statement") });
            }
            list
        },
        notice: notices.into_iter().next(),
        notices_href: format!("{root}/inbox"),
        empty,
        urgent,
        presence,
        voice_cards,
        behaviour,
        activities,
        answered,
        duties,
        absence_href,
        changes,
        tr,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The student's (and adult learner's) home: the guardian layout for their own record (FR-024). The
/// request is committed here.
pub async fn student_home(auth: &Auth, req: Request<'_>, now: chrono::DateTime<chrono::Utc>, config: &Config) -> Result<Response, Problem> {
    let actor = req.actor.clone();
    let today = actor.school.today;
    let own = crate::family::load_own(&req).await.map_err(|e| auth.internal(e))?;
    let memberships =
        db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let tr = translator_for_actor(&actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let notices = recent_notices(&req, tr).await.map_err(|e| crate::inbox::problem(auth, e))?;
    let mut family = None;
    if let Some(Own { record, .. }) = &own {
        let (entries, sessions) = child_day(&req, record.student_id, db::timetable::reads::Reach::Student, true, today).await.map_err(|e| auth.internal(e))?;
        let name = display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
        let profile = format!("{}profile", home_path(&actor.school.slug, actor.role));
        let mut v = home::view(name, &record.school_number, profile, true, &entries, &sessions, today, &actor.school.weekend_days, record.sex.is_female(), &fmt, tr);
        v.progress_href = crate::web::progress::href(&actor.school.slug, actor.role, record.student_id);
        family = Some(v);
    }
    let enquiry_child = enquiry_for(&req, auth, own.as_ref().map(|o| o.record.student_id)).await?;
    let voice_cards = crate::web::voice_lessons::cards(&req, auth, own.as_ref().map(|o| o.record.student_id), config).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let person = crate::page::display_name_for(tr.lang, actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
    page(Vec::new(), auth, &actor, tr, &memberships, person, String::new(), Vec::new(), family, enquiry_child, notices, tr.t("home-no-access"), now, false, Vec::new(), voice_cards, Vec::new(), Vec::new(), Vec::new(), String::new())
}

/// The details list of a student record, for the family pages.
fn details(tr: Translator, fmt: &SchoolFormat, record: &db::students::Record, birth_sex: bool) -> Vec<Detail> {
    let mut rows = vec![Detail {
        label: tr.t("students-detail-school-number"),
        value: arabic::digits::localise_digits(&record.school_number, tr.digits),
        ltr: true,
    }];
    // The page's header says the name; only a second spelling is a fact of its own.
    if let Some(latin) = record.name_latin.as_deref().filter(|_| record.name_ar.is_some()) {
        rows.push(Detail { label: tr.t("students-detail-latin"), value: latin.to_string(), ltr: true });
    }
    if birth_sex {
        rows.push(Detail {
            label: tr.t("students-detail-sex"),
            value: tr.t(&format!("sex-{}", record.sex.as_str())),
            ltr: false,
        });
        rows.push(Detail {
            label: tr.t("students-detail-dob"),
            value: fmt.date(record.date_of_birth),
            ltr: false,
        });
    }
    rows.push(Detail {
        label: tr.t("students-detail-status"),
        value: format!(
            "{} · {}",
            status_word(tr, record.status, record.sex),
            tr.t_args("students-status-since", &Args::new().str("date", fmt.date(record.status_since)))
        ),
        ltr: false,
    });
    rows
}


async fn child(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = params
        .get("student_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let loaded = crate::family::load_child(&req, student_id).await.map_err(|e| auth.internal(e))?;
    let Child { record, birth_sex, statement, attendance, relationship, .. } = match loaded {
        Ok(child) => child,
        Err(Refusal::Forbidden) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(Refusal::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
    };
    let actor = req.actor.clone();
    let memberships =
        db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let (statement_columns, statement_rows) = if statement { statement::child_charges(&req, &auth, student_id).await? } else { Default::default() };
    let photo = crate::profile_photos::photo_url_of(&actor, crate::profile_photos::Subject::Student(student_id), record.photo.map(|(revision, _)| revision));
    let presence = crate::web::presence::guardian_cards(&req, translator_for_actor(&actor), Some(student_id), &[]).await.map_err(|e| auth.internal(e))?;
    let activities = crate::web::activities::family::cards(&req, translator_for_actor(&actor), Some(student_id), &[], false, (config.now_ms)()).await.map_err(|e| auth.internal(e))?;
    // 040 behaviour notes (FR-015)
    let behaviour = crate::web::behaviour::family_rows(&req, translator_for_actor(&actor), student_id).await.unwrap_or_default();
    let voice_cards = crate::web::voice_lessons::cards(&req, &auth, Some(student_id), &config).await?;
    let history_only = !is_current(record.status);
    let show_attendance = attendance && !history_only;
    let marks = if show_attendance { attendance::latest(&req, student_id, actor.school.today).await.map_err(|e| auth.internal(e))? } else { Vec::new() };
    let notices = if history_only {
        Vec::new()
    } else {
        notice_links(&req, db::inbox::NoticeView::Received, Some(student_id), NOTICES, translator_for_actor(&actor)).await.map_err(|e| crate::inbox::problem(&auth, e))?
    };
    // 059: the reports still to come or running; the page holds the others too.
    let absences_href = crate::web::pupil_absences::path(&actor, student_id);
    let absences = if crate::pupil_absences::offered(&req, student_id).await {
        let mut list = db::pupil_absences::of_student(&req.tx, student_id).await.map_err(|e| auth.internal(e))?;
        list.retain(|n| crate::pupil_absences::state(n, actor.school.today) == "active");
        Some(crate::web::pupil_absences::items(&req, translator_for_actor(&actor), &list, &absences_href, &auth.path))
    } else {
        None
    };
    req.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let name = display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    let relationship_word = relationship
        .as_ref()
        .and_then(|c| domain::students::Relationship::parse(&c.relationship))
        .map(|r| tr.t_args(r.message_key(), &Args::new().gender(gender_of(record.sex.is_female()))))
        .unwrap_or_default();
    let root = home_path(&actor.school.slug, actor.role);
    let page = ChildPage {
        photo,
        layout: layout_for_actor(&actor, tr, &name),
        tr,
        shell: Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: name,
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        back_label: tr.t("action-back"),
        school_number: arabic::digits::localise_digits(&record.school_number, tr.digits),
        status_label: status_chip(tr, record.status, record.sex),
        relationship: relationship_word,
        profile_title: tr.t("family-profile-title"),
        details: details(tr, &SchoolFormat::new(&actor.school, tr), &record, birth_sex),
        history_only,
        history_note: tr.t("family-child-history-only"),
        schedule_title: tr.t("schedule-family-title"),
        schedule_open: tr.t("schedule-week-link"),
        schedule_href: format!("{}child/{}/schedule", home_path(&actor.school.slug, actor.role), student_id),
        show_attendance,
        attendance: marks,
        attendance_href: format!("{root}child/{student_id}/attendance"),
        notices,
        notices_href: format!("{root}inbox?child={student_id}"),
        show_statement: statement,
        statement_title: tr.t("section-child-statement"),
        statement_empty: tr.t("empty-child-statement"),
        statement_columns,
        statement_rows,
        presence,
        voice_cards,
        activities,
        behaviour,
        absences,
        absence_new_href: crate::page::with_return(&format!("{absences_href}?new=1"), &auth.path),
        absences_href,
    };
    let response = no_store(render(StatusCode::OK, &page, &HeaderMap::new())?);
    Ok(home::remember_child(response, &actor, student_id))
}

/// The announcements a child's page lists before «الرسائل».
const NOTICES: i64 = 3;

#[derive(Template)]
#[template(path = "family/student_profile.html")]
#[allow(dead_code)]
struct StudentProfilePage {
    photo: Option<String>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    school_number: String,
    status_label: String,
    relationship: String,
    profile_title: String,
    details: Vec<Detail>,
    history_only: bool,
    history_note: String,
}

/// `GET /s/{slug}/student/profile`: the student's own record. 403 for any other role, and for a
/// student whose person has no record; nothing about a guardian is read.
async fn student_profile(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let Some(Own { record, birth_sex, .. }) = crate::family::load_own(&req).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let actor = req.actor.clone();
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let photo = crate::profile_photos::photo_url_of(&actor, crate::profile_photos::Subject::Student(record.student_id), record.photo.map(|(revision, _)| revision));
    req.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let name = display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    let page = StudentProfilePage {
        photo,
        layout: layout_for_actor(&actor, tr, &name),
        tr,
        shell: Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: name,
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        back_label: tr.t("action-back"),
        school_number: arabic::digits::localise_digits(&record.school_number, tr.digits),
        status_label: status_chip(tr, record.status, record.sex),
        relationship: String::new(),
        profile_title: tr.t("student-record-title"),
        details: details(tr, &SchoolFormat::new(&actor.school, tr), &record, birth_sex),
        history_only: !is_current(record.status),
        history_note: tr.t("family-child-history-only"),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
