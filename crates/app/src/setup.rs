//! The setup checklist of a new school (008 FR-011) and the message of a form that needs a record that
//! does not exist yet (FR-012). The Home and `HomeSummary.setup` are built from the same steps.

use db::context::{Actor, Request};
use db::setup::Recorded;
use domain::Action;
use i18n::{Args, Translator};
use serde_json::{Value, json};

use crate::page::may;
use crate::school_host::school_path;

/// One step: what it is, whether the school's records say it is done, and where it is completed.
pub struct Step {
    pub id: &'static str,
    pub label: String,
    pub done: bool,
    pub optional: bool,
    /// The form that completes it; empty for someone who may not use it.
    pub href: String,
    /// A second way to complete it: `(label, address)`.
    pub other: Option<(String, String)>,
    /// The apps' screen, or `None` when the step is done on the web only.
    screen: Option<&'static str>,
}

pub struct Setup {
    pub title: String,
    /// «2 من 7», of the required steps.
    pub progress: String,
    pub steps: Vec<Step>,
}

fn root(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()))
}

/// The checklist of an office member's Home, while a required step is missing. Finance officers and
/// everyone else never have one.
pub async fn of(req: &Request<'_>, tr: Translator) -> db::Result<Option<Setup>> {
    if !req.actor.role.is_office() {
        return Ok(None);
    }
    Ok(checklist(&req.actor, &db::setup::recorded(&req.tx, req.actor.school.today).await?, tr))
}

fn checklist(actor: &Actor, has: &Recorded, tr: Translator) -> Option<Setup> {
    let root = root(actor);
    let school = db::settings::settings_of(&actor.school);
    let contact = [&school.contact_phone, &school.contact_email, &school.contact_address].into_iter().flatten().any(|v| !v.trim().is_empty());
    let step = |id, key: &str, done, screen, action, path: &str| Step {
        id,
        label: tr.t(key),
        done,
        optional: false,
        href: if may(actor, action) { format!("{root}/{path}") } else { String::new() },
        other: None,
        screen,
    };
    let mut steps = vec![
        step("details", "setup-step-details", contact && !school.weekend_days.is_empty(), Some("school_settings"), Action::ManageSettings, "admin/settings"),
        step("year", "setup-step-year", has.year, Some("academic_years"), Action::ManageCalendar, "office/calendar?tab=years#new-year"),
        step("programme", "setup-step-programme", has.programme, Some("programmes"), Action::ManageProgrammes, "office/calendar?tab=programmes#new-programme"),
        Step { optional: true, ..step("rooms", "setup-step-rooms", has.room, Some("rooms"), Action::ManageRooms, "office/calendar?tab=rooms#new-room") },
        step("teacher", "setup-step-teacher", has.teacher, Some("new_staff"), Action::ManageStaff, "office/staff/new"),
        step("group", "setup-step-group", has.group, Some("groups"), Action::ManageGroups, "office/groups#new-group"),
        Step {
            other: may(actor, Action::ImportStudents).then(|| (tr.t("setup-import"), format!("{root}/students/import"))),
            ..step("students", "setup-step-students", has.student, Some("enrol_student"), Action::WriteStudents, "students/new")
        },
        step("timetable", "setup-step-timetable", has.timetable, Some("timetables"), Action::ManageTimetable, "office/timetables"),
    ];
    if may(actor, Action::ViewTuition) {
        steps.push(Step { optional: true, ..step("fees", "setup-step-fees", has.fee_schedule, None, Action::RecordTuition, "finance/tuition/schedules#new-schedule") });
    }
    let required = steps.iter().filter(|s| !s.optional);
    let (total, done) = (required.clone().count(), required.filter(|s| s.done).count());
    (done < total).then(|| Setup {
        title: tr.t("setup-title"),
        progress: tr.t_args("setup-progress", &Args::new().num("done", done as i64).num("total", total as i64)),
        steps,
    })
}

/// 012 openapi `HomeSummary.setup`.
pub fn json(setup: &Setup) -> Value {
    let steps = setup.steps.iter().map(|s| {
        // The apps open a screen, never the web's own dialog.
        let path = s.href.split('#').next().unwrap_or_default();
        let target = s.screen.filter(|_| !path.is_empty()).map(|screen| json!({ "screen": screen, "id": null, "query": {}, "webPath": path }));
        json!({ "id": s.id, "label": s.label, "done": s.done, "optional": s.optional, "webOnly": s.screen.is_none(), "target": target })
    });
    Value::Array(steps.collect())
}

/// A record a form needs before it can be filled in.
#[derive(Clone, Copy)]
pub enum Needs {
    Year,
    Programme,
    Group,
    FeeSchedule,
}

/// What the form shows in its place: which record is missing and, for someone who may create it, where.
pub struct Missing {
    pub text: String,
    pub action: String,
    pub href: String,
}

pub fn missing(actor: &Actor, tr: Translator, needs: Needs) -> Missing {
    let (id, may_create, path) = match needs {
        Needs::Year => ("year", Action::ManageCalendar, "office/calendar?tab=years#new-year"),
        Needs::Programme => ("programme", Action::ManageProgrammes, "office/calendar?tab=programmes#new-programme"),
        Needs::Group => ("group", Action::ManageGroups, "office/groups#new-group"),
        Needs::FeeSchedule => ("fee-schedule", Action::RecordTuition, "finance/tuition/schedules#new-schedule"),
    };
    let allowed = may(actor, may_create);
    let or_none = |text: String| if allowed { text } else { String::new() };
    Missing {
        text: tr.t(&format!("missing-{id}")),
        action: or_none(tr.t(&format!("missing-{id}-add"))),
        href: or_none(format!("{}/{path}", root(actor))),
    }
}
