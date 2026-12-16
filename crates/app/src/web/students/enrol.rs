//! Enrol a student with their guardians, web (feature 002 T038; FR-001, FR-005, FR-006; US1).
//!
//! `GET …/students/new` shows "ابحث قبل الإضافة" first (a plain GET search, also served as the htmx
//! fragment when `HX-Request` is present) and then the form; `POST …/students` enrols in one
//! transaction. Advisory findings (a possible duplicate, a number already registered to another
//! guardian) re-render the form with the conflict banner and write nothing; resending with the
//! boxes ticked confirms them. The same rules run for the Android app through
//! `crate::api::students`; both call `crate::students`.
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
    ConflictView, FormErrors, GuardianBlock, allow, base_path, block_of, chosen_note, chrome,
    code_text, conflict_view, date_cfg, empty_block, home_path, read_guardians, record_path,
    warn_param,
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

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students";
    Router::new()
        .route(base, post(create))
        .route(&format!("{base}/new"), get(new_form))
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
    pub name_ar: String,
    pub name_latin: String,
    pub sex: String,
    pub date_of_birth: String,
    pub school_number: String,
    pub adult_learner: bool,
    pub status: String,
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
    q: String,
    hits: Option<SearchHits>,
    form: StudentForm,
    errors: FormErrors,
    guardians: Vec<GuardianBlock>,
    g3_open: bool,
    conflict: Option<ConflictView>,
    sexes: Vec<Choice>,
    statuses: Vec<Choice>,
    date_cfg: DateCfg,
}

#[derive(Template)]
#[template(path = "students/_new_results.html")]
struct NewResults {
    tr: Translator,
    hits: Option<SearchHits>,
}

fn sex_choices(tr: Translator) -> Vec<Choice> {
    Sex::ALL
        .iter()
        .map(|s| Choice::new(s.as_str(), tr.t(&format!("sex-{}", s.as_str()))))
        .collect()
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
async fn search(req: &Request<'_>, tr: Translator, q: &str) -> db::Result<Option<SearchHits>> {
    if q.trim().is_empty() {
        return Ok(None);
    }
    let actor = &req.actor;
    let today = crate::students::today(req).await?;
    let students = db::students::search_brief(&req.tx, q, 10).await?;
    let people = db::guardians::candidates(&req.tx, q, today, 10).await?;
    let base = base_path(actor);
    Ok(Some(SearchHits {
        students: students
            .iter()
            .map(|s| HitStudent {
                name: crate::students::brief_name(s),
                secondary: format!(
                    "{} · {}",
                    arabic::digits::localise_digits(&s.school_number, tr.digits),
                    super::common::day(s.date_of_birth, tr)
                ),
                status: status_word(tr, s.status, s.sex),
                href: record_path(actor, s.student_id),
                action_label: if s.status.is_archived() {
                    tr.t_args(
                        "students-reenrol-action",
                        &i18n::Args::new().gender(if s.sex.is_female() {
                            i18n::Gender::Female
                        } else {
                            i18n::Gender::Male
                        }),
                    )
                } else {
                    String::new()
                },
                action_href: if s.status.is_archived() {
                    format!("{}/status?to=enrolled", record_path(actor, s.student_id))
                } else {
                    String::new()
                },
            })
            .collect(),
        people: people
            .iter()
            .map(|p| {
                let name = display_name(p.name_ar.as_deref(), p.name_latin.as_deref());
                let roles = p
                    .roles
                    .iter()
                    .filter_map(|r| domain::Role::parse(r))
                    .map(|r| tr.t(r.message_key()))
                    .collect::<Vec<_>>()
                    .join("، ");
                let mut secondary = Vec::new();
                if p.guardian_id.is_some() {
                    secondary.push(tr.t_args(
                        "guardians-children-count",
                        &i18n::Args::new().num("count", p.children),
                    ));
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
                HitPerson {
                    name,
                    secondary: secondary.join(" · "),
                    href,
                }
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
    let q = query.get("q").cloned().unwrap_or_default();
    let hits = search(&req, tr, &q).await.map_err(|e| auth.internal(e))?;
    if headers.contains_key("hx-request") {
        let html = NewResults { tr, hits };
        return Ok(no_store(render(StatusCode::OK, &html, &headers)?));
    }

    // A guardian or a person chosen in the search is kept as a hidden id in the first section.
    let with_phone = crate::page::may(&req.actor, Action::ChangeContactNumber);
    let mut inputs: Vec<GuardianInput> = Vec::new();
    for id in [query.get("guardian_id"), query.get("person_id")]
        .into_iter()
        .flatten()
    {
        if let Ok(id) = Uuid::parse_str(id) {
            let mut g = GuardianInput {
                receives_attendance: true,
                ..GuardianInput::default()
            };
            if query
                .get("guardian_id")
                .is_some_and(|v| *v == id.to_string())
            {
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
                let note = chosen_note(&req, g, tr)
                    .await
                    .map_err(|e| auth.internal(e))?;
                guardians.push(block_of(i, g, note, tr, with_phone));
            }
            None => guardians.push(empty_block(i, tr, with_phone, false)),
        }
    }
    let form = StudentForm {
        sex: String::new(),
        status: "enrolled".into(),
        ..StudentForm::default()
    };
    let page = build(
        &req,
        &auth,
        tr,
        &q,
        hits,
        form,
        FormErrors::default(),
        guardians,
        None,
        None,
    )
    .await?;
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
    conflict: Option<ConflictView>,
    problem: Option<String>,
) -> Result<NewPage, Problem> {
    let actor = &req.actor;
    let (tr, layout, shell) = chrome(req, auth, &tr.t("students-new-title")).await?;
    for g in &mut guardians {
        for field in [
            "name_ar",
            "name_latin",
            "email",
            "phone",
            "language",
            "relationship",
            "verification",
            "starts_on",
        ] {
            let path = crate::students::guardian_path(g.index, field);
            let message = errors.get(&path);
            if !message.is_empty() {
                g.errors.put(path, message);
            }
        }
    }
    let g3_open = guardians.get(2).is_some_and(guardian_has_values);
    Ok(NewPage {
        layout,
        tr,
        shell,
        title: tr.t("students-new-title"),
        no_actions: Vec::new(),
        back_href: home_path(actor),
        problem,
        action: base_path(actor),
        search_action: format!("{}/new", base_path(actor)),
        q: q.to_string(),
        hits,
        form,
        errors,
        guardians,
        g3_open,
        conflict,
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
        guardians: read_guardians(form),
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
    let with_phone = crate::page::may(&req.actor, Action::ChangeContactNumber);

    // What a refused form needs to show again is read before anything is written: the names of the
    // chosen guardians.
    let mut notes = Vec::new();
    for g in &input.guardians {
        notes.push(
            chosen_note(&req, g, tr)
                .await
                .map_err(|e| auth.internal(e))?,
        );
    }

    let now_ms = (config.now_ms)();
    let outcome = crate::students::enrol(&req, &input, now_ms)
        .await
        .map_err(|e| auth.internal(e))?;
    let student_form = StudentForm {
        name_ar: input.name_ar.clone(),
        name_latin: input.name_latin.clone(),
        sex: input.sex.clone(),
        date_of_birth: input.date_of_birth.clone(),
        school_number: input.school_number.clone(),
        adult_learner: input.adult_learner,
        status: if input.status.is_empty() {
            "enrolled".into()
        } else {
            input.status.clone()
        },
    };
    let blocks = || -> Vec<GuardianBlock> {
        input
            .guardians
            .iter()
            .enumerate()
            .map(|(i, g)| block_of(i, g, notes[i].clone(), tr, with_phone))
            .collect()
    };
    match outcome {
        EnrolOutcome::Created { enrolled, warnings } => {
            if let Some(photo) = photo {
                crate::profile_photos::set(
                    &req,
                    &auth,
                    &services,
                    enrolled.person_id,
                    photo,
                    db::profile_photos::Change::Enrolment,
                    now_ms,
                )
                .await?;
            }
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            let mut to = format!(
                "{}?notice=students-created",
                record_path(&actor, enrolled.student_id)
            );
            if !warnings.is_empty() {
                to.push_str(&format!("&warn={}", warn_param(&warnings)));
            }
            Ok(see_other(&to))
        }
        EnrolOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        EnrolOutcome::Invalid(errors) => {
            let errors = FormErrors::from_errors(&errors, tr);
            let page = build(
                &req,
                &auth,
                tr,
                "",
                None,
                student_form,
                errors,
                blocks(),
                None,
                None,
            )
            .await?;
            Ok(no_store(render(
                StatusCode::UNPROCESSABLE_ENTITY,
                &page,
                &HeaderMap::new(),
            )?))
        }
        EnrolOutcome::Problem(code) => {
            let mut errors = FormErrors::default();
            let problem = if code == Code::SchoolNumberTaken {
                errors.put("school_number", code_text(code, tr));
                None
            } else {
                Some(code_text(code, tr))
            };
            let page = build(
                &req,
                &auth,
                tr,
                "",
                None,
                student_form,
                errors,
                blocks(),
                None,
                problem,
            )
            .await?;
            Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
        }
        EnrolOutcome::Conflict(findings) => {
            let view = conflict_view(&findings, &req.actor, tr);
            let code = Code::of_findings(&findings);
            let page = build(
                &req,
                &auth,
                tr,
                "",
                None,
                student_form,
                FormErrors::default(),
                blocks(),
                Some(view),
                None,
            )
            .await?;
            Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GuardianBlock, guardian_has_values};

    fn empty_guardian() -> GuardianBlock {
        GuardianBlock {
            index: 2,
            language: "ar".into(),
            receives_attendance: true,
            ..GuardianBlock::default()
        }
    }

    #[test]
    fn default_language_and_attendance_do_not_open_an_empty_guardian() {
        assert!(!guardian_has_values(&empty_guardian()));
    }

    #[test]
    fn entered_fields_and_changed_flags_open_the_guardian() {
        let empty = empty_guardian();
        for filled in [
            GuardianBlock {
                name_ar: "وليّ تجريبي".into(),
                ..empty.clone()
            },
            GuardianBlock {
                name_latin: "Fictional guardian".into(),
                ..empty.clone()
            },
            GuardianBlock {
                email: "guardian@example.test".into(),
                ..empty.clone()
            },
            GuardianBlock {
                phone: "0555 00 00 00".into(),
                ..empty.clone()
            },
            GuardianBlock {
                guardian_id: "chosen-guardian".into(),
                ..empty.clone()
            },
            GuardianBlock {
                person_id: "chosen-person".into(),
                ..empty.clone()
            },
            GuardianBlock {
                note: "Chosen guardian".into(),
                ..empty.clone()
            },
            GuardianBlock {
                relationship: "father".into(),
                ..empty.clone()
            },
            GuardianBlock {
                language: "fr".into(),
                ..empty.clone()
            },
            GuardianBlock {
                receives_attendance: false,
                ..empty.clone()
            },
            GuardianBlock {
                can_see_charges: true,
                ..empty.clone()
            },
            GuardianBlock {
                is_payer: true,
                ..empty.clone()
            },
            GuardianBlock {
                verify: true,
                ..empty.clone()
            },
            GuardianBlock {
                document: "id_card".into(),
                ..empty
            },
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
