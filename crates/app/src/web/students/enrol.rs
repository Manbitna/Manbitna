//! Enrol a student with their guardians, web (feature 002 T038; FR-001, FR-005, FR-006; US1).
//!
//! The directory opens one form with inline student and guardian suggestions. The POST preserves
//! the existing duplicate and shared-contact confirmations. Guardian invitations are recorded
//! with the enrolment and submitted to the school's email port after commit.
//!
//! Director and administrator only (`Action::WriteStudents`). The phone field exists only for a
//! caller who holds `contact_visibility`.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use domain::Action;
use domain::students::{Sex, StudentStatus};
use i18n::Translator;
use uuid::Uuid;

use super::common::{
    ConflictView, FormErrors, GroupField, GuardianBlock, allow, base_path, block_of, children_line, chosen_note, chrome, code_text, conflict_view, date_cfg,
    empty_block, full_error, link_existing, read_guardians, read_pick, record_path, warn_param,
};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::students::{Code, EnrolInput, EnrolOutcome, GUARDIAN_SLOTS, GuardianInput, status_word};
use crate::ui::HeaderAction;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::{no_store, render, see_other};
use crate::render::SchoolFormat;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students";
    Router::new().route(base, post(create)).route(&format!("{base}/new"), get(new_form))
}

// ---------------------------------------------------------------------------------------------
// Views

/// A student hit of "search before you add".
pub struct HitStudent {
    pub name: String,
    pub secondary: String,
    pub status: String,
    pub href: String,
    /// "إعادة تسجيل" for an archived student (FR-018), or empty.
    pub action_label: String,
    pub action_href: String,
}

/// A person who could be a guardian: an existing guardian, or someone else of the school.
pub struct HitPerson {
    pub person_id: Uuid,
    pub guardian_id: Option<Uuid>,
    pub name: String,
    pub secondary: String,
    pub href: String,
}

pub struct SearchHits {
    pub students: Vec<HitStudent>,
    pub people: Vec<HitPerson>,
}

/// The student fields as the person left them.
#[derive(Default, Clone)]
pub struct StudentForm {
    pub submission_id: String,
    pub name_ar: String,
    pub name_latin: String,
    pub sex: String,
    pub date_of_birth: String,
    pub school_number: String,
    pub adult_learner: bool,
    pub status: String,
    pub group: crate::groups::GroupPick,
}

#[derive(Template)]
#[template(path = "students/new.html")]
#[allow(dead_code)]
struct NewPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    action: String,
    search_action: String,
    guardian_slot: Option<usize>,
    q: String,
    hits: Option<SearchHits>,
    form: StudentForm,
    errors: FormErrors,
    guardians: Vec<GuardianBlock>,
    /// Which spare guardian sections are open: they hold something, or an error.
    g2_open: bool,
    g3_open: bool,
    gf: GroupField,
    /// A portrait was sent with the refused form: a file input cannot be filled again.
    photo_again: bool,
    conflict: Option<ConflictView>,
    sexes: Vec<Choice>,
    statuses: Vec<Choice>,
    date_cfg: DateCfg,
}

/// Why the form is shown again, beside its errors.
#[derive(Default)]
struct Again {
    conflict: Option<ConflictView>,
    problem: Option<String>,
    photo: bool,
}

#[derive(Template)]
#[template(path = "students/_new_results.html")]
struct NewResults {
    tr: Translator,
    hits: Option<SearchHits>,
    guardian_slot: Option<usize>,
}

fn sex_choices(tr: Translator) -> Vec<Choice> {
    Sex::ALL.iter().map(|s| Choice::new(s.as_str(), tr.t(&format!("sex-{}", s.as_str())))).collect()
}

fn status_choices(tr: Translator) -> Vec<Choice> {
    [StudentStatus::Enrolled, StudentStatus::Applicant]
        .iter()
        .map(|s| Choice::new(s.as_str(), status_word(tr, *s, Sex::Male)))
        .collect()
}

fn guardian_has_values(g: &GuardianBlock) -> bool {
    !g.guardian_id.is_empty()
        || !g.person_id.is_empty()
        || !g.note.is_empty()
        || !g.name_ar.is_empty()
        || !g.name_latin.is_empty()
        || !g.email.is_empty()
        || !g.phone.is_empty()
        || (!g.language.is_empty() && g.language != "ar")
        || !g.relationship.is_empty()
        || !g.receives_attendance
        || g.can_see_charges
        || g.is_payer
        || g.verify
        || !g.document.is_empty()
        || !g.errors.is_empty()
}

/// The results of "search before you add": students first (archived ones included), then the
/// people who could be a guardian (names and roles only).
async fn search(req: &Request<'_>, tr: Translator, q: &str, students_only: bool, guardians_only: bool) -> db::Result<Option<SearchHits>> {
    if q.trim().is_empty() {
        return Ok(None);
    }
    let actor = &req.actor;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let students = if guardians_only { Vec::new() } else { db::students::search_brief(&req.tx, q, 10).await? };
    let people = if students_only {
        Vec::new()
    } else {
        db::guardians::candidates(&req.tx, q, crate::students::today(req).await?, 10).await?
    };
    let base = base_path(actor);
    Ok(Some(SearchHits {
        students: students
            .iter()
            .map(|s| HitStudent {
                name: crate::students::brief_name(s),
                secondary: format!("{} · {}", arabic::digits::localise_digits(&s.school_number, tr.digits), fmt.date(s.date_of_birth)),
                status: status_word(tr, s.status, s.sex),
                href: record_path(actor, s.student_id),
                action_label: if s.status.is_archived() {
                    tr.t_args("students-reenrol-action", &i18n::Args::new().gender(if s.sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male }))
                } else {
                    String::new()
                },
                action_href: if s.status.is_archived() { format!("{}/status?to=enrolled", record_path(actor, s.student_id)) } else { String::new() },
            })
            .collect(),
        people: people
            .iter()
            .map(|p| {
                let name = display_name(p.name_ar.as_deref(), p.name_latin.as_deref());
                let roles = p.roles.iter().filter_map(|r| domain::Role::parse(r)).map(|r| tr.t(r.message_key())).collect::<Vec<_>>().join("، ");
                let mut secondary = Vec::new();
                if p.guardian_id.is_some() {
                    secondary.push(children_line(tr, &p.children_names, p.children));
                } else {
                    secondary.push(tr.t("guardians-same-person"));
                }
                if !roles.is_empty() {
                    secondary.push(roles);
                }
                let href = match p.guardian_id {
                    Some(g) => format!("{base}/new?guardian_id={g}"),
                    None => format!("{base}/new?person_id={}", p.person_id),
                };
                HitPerson { person_id: p.person_id, guardian_id: p.guardian_id, name, secondary: secondary.join(" · "), href }
            })
            .collect(),
    }))
}

// ---------------------------------------------------------------------------------------------
// Handlers

async fn new_form(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let by_name = query.contains_key("name_ar");
    let guardian_slot = (0..GUARDIAN_SLOTS).find(|i| query.contains_key(&format!("g{i}_name_ar")));
    let q = query.get("q").or_else(|| query.get("name_ar"))
        .or_else(|| guardian_slot.and_then(|i| query.get(&format!("g{i}_name_ar"))))
        .cloned().unwrap_or_default();
    let hits = if (by_name || guardian_slot.is_some()) && q.trim().chars().count() < 2 {
        None
    } else {
        search(&req, tr, &q, by_name, guardian_slot.is_some()).await.map_err(|e| auth.internal(e))?
    };
    if headers.contains_key("hx-request") {
        let html = NewResults { tr, hits, guardian_slot };
        return Ok(no_store(render(StatusCode::OK, &html, &headers)?));
    }

    // A guardian or a person chosen in the search is kept as a hidden id in the first section.
    let with_phone = crate::page::may(&req.actor, Action::ChangeContactNumber);
    let mut inputs: Vec<GuardianInput> = Vec::new();
    for id in [query.get("guardian_id"), query.get("person_id")].into_iter().flatten() {
        if let Ok(id) = Uuid::parse_str(id) {
            let mut g = GuardianInput { receives_attendance: true, ..GuardianInput::default() };
            if query.get("guardian_id").is_some_and(|v| *v == id.to_string()) {
                g.guardian_id = Some(id);
            } else {
                g.person_id = Some(id);
            }
            inputs.push(g);
        }
    }
    let mut guardians = Vec::new();
    for i in 0..GUARDIAN_SLOTS {
        match inputs.get(i) {
            Some(g) => {
                let note = chosen_note(&req, g, tr).await.map_err(|e| auth.internal(e))?;
                guardians.push(block_of(i, g, note, tr, with_phone));
            }
            None => guardians.push(empty_block(i, tr, with_phone, false)),
        }
    }
    let form = StudentForm { submission_id: auth.request_id.to_string(), sex: String::new(), status: "enrolled".into(), ..StudentForm::default() };
    let page = build(&req, &auth, tr, &q, hits, form, FormErrors::default(), guardians, Again::default()).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

#[allow(clippy::too_many_arguments)]
async fn build(
    req: &Request<'_>,
    auth: &Auth,
    tr: Translator,
    q: &str,
    hits: Option<SearchHits>,
    form: StudentForm,
    errors: FormErrors,
    mut guardians: Vec<GuardianBlock>,
    again: Again,
) -> Result<NewPage, Problem> {
    let actor = &req.actor;
    let (tr, layout, shell) = chrome(req, auth, &tr.t("students-new-title")).await?;
    let can_invite = crate::page::may(actor, Action::ManageInvitations);
    for g in &mut guardians {
        g.offer_invitation = can_invite;
        g.search_action = format!("{}/new", base_path(actor));
        for field in ["name_ar", "name_latin", "email", "phone", "language", "relationship", "verification", "starts_on"] {
            let path = crate::students::guardian_path(g.index, field);
            let message = errors.get(&path);
            if !message.is_empty() {
                g.errors.put(path, message);
            }
        }
    }
    let open = |i: usize| guardians.get(i).is_some_and(guardian_has_values);
    let (g2_open, g3_open) = (open(1), open(2));
    let groups = crate::groups::open_groups(req).await.map_err(|e| auth.internal(e))?;
    let gf = GroupField::new(tr, &groups, &form.group, &errors);
    Ok(NewPage {
        layout,
        tr,
        shell,
        title: tr.t("students-new-title"),
        no_actions: Vec::new(),
        back_href: base_path(actor),
        problem: again.problem,
        photo_again: again.photo,
        gf,
        action: base_path(actor),
        search_action: format!("{}/new", base_path(actor)),
        guardian_slot: None,
        q: q.to_string(),
        hits,
        form,
        errors,
        guardians,
        g2_open,
        g3_open,
        conflict: again.conflict,
        sexes: sex_choices(tr),
        statuses: status_choices(tr),
        date_cfg: date_cfg(actor, tr),
    })
}

fn read_student(form: &Form) -> EnrolInput {
    EnrolInput {
        name_ar: form.text("name_ar"),
        name_latin: form.text("name_latin"),
        sex: form.text("sex"),
        date_of_birth: form.text("date_of_birth"),
        school_number: form.text("school_number"),
        adult_learner: form.get("adult_learner").is_some(),
        status: form.text("status"),
        enrolled_on: String::new(),
        group: read_pick(form),
        guardians: {
            let mut guardians = read_guardians(form);
            link_existing(form, &mut guardians);
            guardians
        },
        distinct_from: Vec::new(),
        all_distinct: form.get("confirm_distinct").is_some(),
        shared_phone: form.get("confirm_phone").is_some(),
    }
}

async fn create(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let (form, photo) = crate::profile_photos::form(&headers, &body, &auth)?;
    let input = read_student(&form);
    let inviting = input.guardians.iter().any(|g| g.send_invitation);
    if inviting {
        allow(&auth, &req.actor, Action::ManageInvitations)?;
    }
    let submission = Uuid::parse_str(&form.text("submission_id")).ok();
    let id = submission.map(|key| crate::people::scoped_submission_id(&req.actor, b"student-enrolment", key));
    if let Some(id) = id
        && db::students::lock_enrolment_submission(&req, id).await.map_err(|e| auth.internal(e))?
    {
        let notice = if inviting { "students-invite-replayed" } else { "students-created" };
        return Ok(see_other(&format!("{}?notice={notice}", record_path(&req.actor, id))));
    }
    let with_phone = crate::page::may(&req.actor, Action::ChangeContactNumber);

    // What a refused form needs to show again is read before anything is written: the names of the
    // chosen guardians.
    let mut notes = Vec::new();
    for g in &input.guardians {
        notes.push(chosen_note(&req, g, tr).await.map_err(|e| auth.internal(e))?);
    }

    let now_ms = (config.now_ms)();
    let outcome = crate::students::enrol(&req, &input, now_ms, id).await.map_err(|e| auth.internal(e))?;
    let student_form = StudentForm {
        submission_id: submission.unwrap_or(auth.request_id).to_string(),
        name_ar: input.name_ar.clone(),
        name_latin: input.name_latin.clone(),
        sex: input.sex.clone(),
        date_of_birth: input.date_of_birth.clone(),
        school_number: input.school_number.clone(),
        adult_learner: input.adult_learner,
        status: if input.status.is_empty() { "enrolled".into() } else { input.status.clone() },
        group: input.group.clone(),
    };
    let sent_photo = photo.is_some();
    let again = |conflict, problem| Again { conflict, problem, photo: sent_photo };
    let blocks = || -> Vec<GuardianBlock> {
        input.guardians.iter().enumerate().map(|(i, g)| block_of(i, g, notes[i].clone(), tr, with_phone)).collect()
    };
    match outcome {
        EnrolOutcome::Created { enrolled, warnings } => {
            let sent = match crate::students::guardian_invitations(&req, &auth, &input.guardians, &enrolled,
                &services.settings.app_origin, now_ms).await
            {
                Ok(sent) => sent,
                Err(problem) if !problem.errors.is_empty() => {
                    req.rollback().await.map_err(|e| auth.internal(e))?;
                    let req = auth.begin(&mut conn).await?;
                    let mut errors = FormErrors::default();
                    for (field, message) in problem.errors {
                        errors.put(&field, message);
                    }
                    let page = build(&req, &auth, tr, "", None, student_form, errors, blocks(), again(None, None)).await?;
                    return Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?));
                }
                Err(problem) => return Err(problem),
            };
            if let Some(photo) = photo {
                crate::profile_photos::set(&req, &auth, &services, enrolled.person_id, photo,
                    db::profile_photos::Change::Enrolment, now_ms).await?;
            }
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            let notice = match crate::people::dispatch_created(&db, &services.invitations, sent, now_ms).await {
                Some("submitted") => "students-invite-submitted",
                Some("held") => "students-invite-held",
                Some(_) => "students-invite-unconfirmed",
                None => "students-created",
            };
            let mut to = format!("{}?notice={notice}", record_path(&actor, enrolled.student_id));
            if !warnings.is_empty() {
                to.push_str(&format!("&warn={}", warn_param(&warnings)));
            }
            Ok(see_other(&to))
        }
        EnrolOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        EnrolOutcome::GroupFull(_) => {
            // The student was written before the group refused: nothing of it stays.
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            let page = build(&req, &auth, tr, "", None, student_form, full_error(tr), blocks(), again(None, None)).await?;
            Ok(no_store(render(StatusCode::CONFLICT, &page, &HeaderMap::new())?))
        }
        EnrolOutcome::Invalid(errors) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            let errors = FormErrors::from_errors(&errors, tr);
            let page = build(&req, &auth, tr, "", None, student_form, errors, blocks(), again(None, None)).await?;
            Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?))
        }
        EnrolOutcome::Problem(code) => {
            let mut errors = FormErrors::default();
            let problem = if code == Code::SchoolNumberTaken {
                errors.put("school_number", code_text(code, tr));
                None
            } else {
                Some(code_text(code, tr))
            };
            let page = build(&req, &auth, tr, "", None, student_form, errors, blocks(), again(None, problem)).await?;
            Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
        }
        EnrolOutcome::Conflict(findings) => {
            let view = conflict_view(&findings, &input.guardians, &req.actor, tr);
            let code = Code::of_findings(&findings);
            let page = build(&req, &auth, tr, "", None, student_form, FormErrors::default(), blocks(), again(Some(view), None)).await?;
            Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GuardianBlock, guardian_has_values};

    fn empty_guardian() -> GuardianBlock {
        GuardianBlock { index: 2, language: "ar".into(), receives_attendance: true, ..GuardianBlock::default() }
    }

    #[test]
    fn default_language_and_attendance_do_not_open_an_empty_guardian() {
        assert!(!guardian_has_values(&empty_guardian()));
    }

    #[test]
    fn entered_fields_and_changed_flags_open_the_guardian() {
        let empty = empty_guardian();
        for filled in [
            GuardianBlock { name_ar: "وليّ تجريبي".into(), ..empty.clone() },
            GuardianBlock { name_latin: "Fictional guardian".into(), ..empty.clone() },
            GuardianBlock { email: "guardian@example.test".into(), ..empty.clone() },
            GuardianBlock { phone: "0555 00 00 00".into(), ..empty.clone() },
            GuardianBlock { guardian_id: "chosen-guardian".into(), ..empty.clone() },
            GuardianBlock { person_id: "chosen-person".into(), ..empty.clone() },
            GuardianBlock { note: "Chosen guardian".into(), ..empty.clone() },
            GuardianBlock { relationship: "father".into(), ..empty.clone() },
            GuardianBlock { language: "fr".into(), ..empty.clone() },
            GuardianBlock { receives_attendance: false, ..empty.clone() },
            GuardianBlock { can_see_charges: true, ..empty.clone() },
            GuardianBlock { is_payer: true, ..empty.clone() },
            GuardianBlock { verify: true, ..empty.clone() },
            GuardianBlock { document: "id_card".into(), ..empty },
        ] {
            assert!(guardian_has_values(&filled));
        }
    }

    #[test]
    fn a_guardian_error_opens_the_disclosure_without_field_values() {
        let mut g = empty_guardian();
        g.errors.put("guardians.2.email", "Invalid email".into());
        assert!(guardian_has_values(&g));
    }
}
