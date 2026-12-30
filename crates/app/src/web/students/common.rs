//! What the student pages share (feature 002): paths, the policy check, the page chrome, the
//! guardian form section and the way a refusal or an advisory finding is shown.
//!
//! The pages read a request into the inputs of `crate::students`, call its functions and render
//! with the 009 components. Every word comes from the Fluent catalog (`tr.t(...)`).

use std::collections::BTreeMap;

use arabic::digits::localise_digits;
use db::context::{Actor, Request};
use db::students::Findings;
use domain::Action;
use domain::students::{ContactLanguage, Relationship, VerificationDocument};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::students::{Code, Errors, GUARDIAN_SLOTS, GuardianInput, guardian_path};
use crate::ui_forms::{Choice, DateCfg};
use crate::render::SchoolFormat;

/// `/s/{slug}/{role}/students`.
pub fn base_path(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/students", actor.role.as_str()))
}

/// `/s/{slug}/{role}/students/{id}`.
pub fn record_path(actor: &Actor, student_id: Uuid) -> String {
    format!("{}/{student_id}", base_path(actor))
}

/// The office's home, where a page's back arrow goes until the directory exists.
pub fn home_path(actor: &Actor) -> String {
    crate::page::home_path(&actor.school.slug, actor.role)
}

/// 403 unless the policy allows `action` on the school.
pub fn allow(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// The weekdays, month names and digits of the school for the date picker (ISO weekdays 1 to 7
/// become JavaScript's 0 to 6, Sunday first).
pub fn date_cfg(actor: &Actor, tr: Translator) -> DateCfg {
    let s = &actor.school;
    let weekend: Vec<i16> = s.weekend_days.iter().map(|d| d % 7).collect();
    let first_day = weekend
        .iter()
        .copied()
        .find(|d| !weekend.contains(&((d + 1) % 7)))
        .map_or(0, |d| ((d + 1) % 7) as u8);
    DateCfg {
        weekend: weekend.iter().map(i16::to_string).collect::<Vec<_>>().join(","),
        first_day,
        calendar: match s.calendar_display.as_str() {
            "hijri" => "hijri",
            "both" => "both",
            _ => "gregory",
        },
        month_locale: match s.month_names.as_str() {
            "maghreb" => "ar-DZ",
            "egyptian" => "ar-EG",
            _ => "ar-SA",
        }
        .to_string(),
        digits: if s.digit_system == "arab" { "arab" } else { "latn" },
        open_label: tr.t("date-open"),
        prev_label: tr.t("date-prev-month"),
        next_label: tr.t("date-next-month"),
        close_label: tr.t("action-close"),
        to_label: tr.t("date-to"),
    }
}

/// The layout and the header of a page of this feature, for the caller's school and language.
pub async fn chrome(req: &Request<'_>, auth: &Auth, title: &str) -> Result<(Translator, Layout, Shell), Problem> {
    let tr = translator_for_actor(&req.actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let shell = Shell::new(&req.actor, tr, &memberships, auth.school_host.as_ref());
    Ok((tr, layout_for_actor(&req.actor, tr, title), shell.at(&auth.path)))
}

// ---------------------------------------------------------------------------------------------
// Field messages

/// The localised message per field path of a refused form.
#[derive(Clone, Debug, Default)]
pub struct FormErrors(BTreeMap<String, String>);

impl FormErrors {
    pub fn from_errors(errors: &Errors, tr: Translator) -> FormErrors {
        FormErrors(errors.iter().map(|(path, key)| (path.clone(), tr.t(key))).collect())
    }

    pub fn put(&mut self, path: impl Into<String>, text: String) {
        self.0.insert(path.into(), text);
    }

    /// The message of a field, or an empty string (the components' "no error").
    pub fn get(&self, path: &str) -> String {
        self.0.get(path).cloned().unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

// ---------------------------------------------------------------------------------------------
// The group of a form (FR-024, 003 FR-010a)

pub struct GroupOption {
    pub value: String,
    pub label: String,
    /// Choosing it shows the override reason at once.
    pub full: bool,
}

/// The group select of the enrolment form, the approval dialog, the bulk add and the transfer, with the
/// places left in each choice and the reason a full group needs.
#[derive(Default)]
pub struct GroupField {
    /// The posted field: `group_id`, or `to_group_id` for a transfer.
    pub name: &'static str,
    pub uid: String,
    pub label: String,
    /// The first option: «بلا مجموعة», or "choose" when a group is required.
    pub none: String,
    pub required: bool,
    /// The line under an optional field.
    pub help: String,
    pub options: Vec<GroupOption>,
    pub value: String,
    pub reason: String,
    pub error: String,
    pub reason_error: String,
}

impl GroupField {
    pub fn new(tr: Translator, groups: &[db::groups::GroupRow], pick: &crate::groups::GroupPick, errors: &FormErrors) -> GroupField {
        GroupField {
            name: "group_id",
            uid: String::new(),
            label: tr.t("students-field-group"),
            none: tr.t("students-filter-no-group"),
            required: false,
            help: tr.t("students-group-help"),
            options: groups
                .iter()
                .map(|g| GroupOption { value: g.id.to_string(), label: crate::groups::choice_label(tr, g, groups), full: crate::groups::is_full(g) })
                .collect(),
            value: pick.group_id.clone(),
            reason: pick.capacity_override_reason.clone(),
            error: errors.get("group_id"),
            reason_error: errors.get("capacity_override_reason"),
        }
    }

    /// The same field where the group is what the form is for.
    pub fn required(mut self, tr: Translator) -> GroupField {
        self.required = true;
        self.label = tr.t("students-col-group");
        self.none = tr.t("groups-choose");
        self.help = String::new();
        self
    }
}

/// What a form posted about its group.
pub fn read_pick(form: &Form) -> crate::groups::GroupPick {
    crate::groups::GroupPick { group_id: form.text("group_id"), capacity_override_reason: form.text("capacity_override_reason") }
}

/// The message of a full group, next to the reason it needs.
pub fn full_error(tr: Translator) -> FormErrors {
    let mut errors = FormErrors::default();
    errors.put("capacity_override_reason", tr.t("problem-capacity-exceeded"));
    errors
}

// ---------------------------------------------------------------------------------------------
// The guardian section of a form

/// One guardian section of the enrolment form and of the add-guardian page, with the values
/// and the messages it was left with. The names of its fields are `g{i}_…`.
#[derive(Clone, Debug, Default)]
pub struct GuardianBlock {
    pub index: usize,
    pub title: String,
    pub guardian_id: String,
    pub person_id: String,
    /// Non-empty when the guardian is chosen (an existing guardian or a person): the name fields
    /// are not shown, the note is.
    pub note: String,
    pub name_ar: String,
    pub name_latin: String,
    pub email: String,
    pub no_invitation: bool,
    pub offer_invitation: bool,
    pub search_action: String,
    pub phone: String,
    pub language: String,
    pub relationship: String,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
    pub verify: bool,
    pub document: String,
    pub relationships: Vec<Choice>,
    pub languages: Vec<Choice>,
    pub documents: Vec<Choice>,
    /// Whether the phone field exists (the caller holds `contact_visibility`).
    pub with_phone: bool,
    pub errors: FormErrors,
}

impl GuardianBlock {
    /// The name of the form field `field` of this section.
    pub fn f(&self, field: &str) -> String {
        format!("g{}_{field}", self.index)
    }

    /// The message of `field`, or empty.
    pub fn err(&self, field: &str) -> String {
        self.errors.get(&guardian_path(self.index, field))
    }
}

/// The options of the relationship select (not `self`), with a first empty choice.
pub fn relationship_choices(tr: Translator) -> Vec<Choice> {
    let mut list = vec![Choice::new("", tr.t("action-choose"))];
    list.extend(Relationship::ALL.iter().filter(|r| r.is_for_a_guardian()).map(|r| Choice::new(r.as_str(), tr.t(r.message_key()))));
    list
}

pub fn language_choices(tr: Translator) -> Vec<Choice> {
    ContactLanguage::ALL.iter().map(|l| Choice::new(l.as_str(), tr.t(&format!("contact-language-{}", l.as_str())))).collect()
}

pub fn document_choices(tr: Translator) -> Vec<Choice> {
    VerificationDocument::ALL.iter().map(|d| Choice::new(d.as_str(), tr.t(d.message_key()))).collect()
}

/// An empty section `i`: the receives-attendance box on by default (data-model.md, FR-005).
pub fn empty_block(i: usize, tr: Translator, with_phone: bool, digits_number: bool) -> GuardianBlock {
    let _ = digits_number;
    GuardianBlock {
        index: i,
        title: tr.t_args("guardians-section-n", &Args::new().num("number", (i + 1) as i64)),
        language: "ar".into(),
        receives_attendance: true,
        relationships: relationship_choices(tr),
        languages: language_choices(tr),
        documents: document_choices(tr),
        with_phone,
        ..GuardianBlock::default()
    }
}

/// Reads section `i` of a submitted form.
pub fn read_guardian(form: &Form, i: usize) -> GuardianInput {
    let f = |field: &str| form.text(&format!("g{i}_{field}"));
    let id = |field: &str| Uuid::parse_str(&f(field)).ok();
    GuardianInput {
        guardian_id: id("guardian_id"),
        person_id: id("person_id"),
        name_ar: f("name_ar"),
        name_latin: f("name_latin"),
        email: f("email"),
        send_invitation: form.get(&format!("g{i}_send_invitation")).is_some() && !f("email").trim().is_empty(),
        phone: f("phone"),
        language: f("language"),
        relationship: f("relationship"),
        priority: None,
        receives_attendance: form.get(&format!("g{i}_attendance")).is_some(),
        can_see_charges: form.get(&format!("g{i}_charges")).is_some(),
        is_payer: form.get(&format!("g{i}_payer")).is_some(),
        verification: if form.get(&format!("g{i}_verify")).is_some() { f("document") } else { String::new() },
        starts_on: String::new(),
    }
}

/// Reads every section of a submitted enrolment form.
pub fn read_guardians(form: &Form) -> Vec<GuardianInput> {
    (0..GUARDIAN_SLOTS).map(|i| read_guardian(form, i)).collect()
}

/// A section as the person left it, with the note of a chosen guardian.
pub fn block_of(i: usize, input: &GuardianInput, note: String, tr: Translator, with_phone: bool) -> GuardianBlock {
    GuardianBlock {
        guardian_id: input.guardian_id.map(|g| g.to_string()).unwrap_or_default(),
        person_id: input.person_id.map(|p| p.to_string()).unwrap_or_default(),
        note,
        name_ar: input.name_ar.clone(),
        name_latin: input.name_latin.clone(),
        email: input.email.clone(),
        no_invitation: !input.email.trim().is_empty() && !input.send_invitation,
        phone: input.phone.clone(),
        language: if input.language.is_empty() { "ar".into() } else { input.language.clone() },
        relationship: input.relationship.clone(),
        receives_attendance: input.receives_attendance,
        can_see_charges: input.can_see_charges,
        is_payer: input.is_payer,
        verify: !input.verification.is_empty(),
        document: input.verification.clone(),
        ..empty_block(i, tr, with_phone, false)
    }
}

/// The note of a chosen guardian or person ("وليّ أمر مسجّل: فاطمة"), looked up before anything
/// is written so a refused form can show it again.
pub async fn chosen_note(req: &Request<'_>, input: &GuardianInput, tr: Translator) -> db::Result<String> {
    if input.guardian_id.is_none() && input.person_id.is_none() {
        return Ok(String::new());
    }
    let names = db::guardians::names_of(&req.tx, input.guardian_id, input.person_id).await?;
    let name = names.map(|(ar, latin)| display_name(ar.as_deref(), latin.as_deref())).unwrap_or_default();
    let key = if input.guardian_id.is_some() { "guardians-existing-note" } else { "guardians-person-note" };
    Ok(tr.t_args(key, &Args::new().str("name", name)))
}

// ---------------------------------------------------------------------------------------------
// Advisory findings

/// One match of a conflict banner: a student, or a guardian who holds the number.
#[derive(Clone, Debug, Default)]
pub struct MatchLine {
    pub primary: String,
    pub secondary: String,
    pub href: String,
    /// For a guardian who holds the typed number: the value and the words of the button that links them
    /// instead of creating a second person (FR-025).
    pub link: String,
    pub link_label: String,
}

/// «الأبناء: …»: at most three names, then how many more; what tells two people of one name apart.
pub fn children_line(tr: Translator, names: &[String], count: i64) -> String {
    if names.is_empty() {
        return tr.t("guardians-no-children");
    }
    let mut list = names.join("، ");
    let more = count - names.len() as i64;
    if more > 0 {
        list = format!("{list} {}", tr.t_args("guardians-children-more", &Args::new().num("count", more)));
    }
    tr.t_args("guardians-children-names", &Args::new().str("names", list))
}

/// Reads the button «هي نفس الشخص، اربطها» of a number conflict (`link_guardian`, `section:guardian`):
/// that section is linked to the existing guardian, and what was typed about a new person is dropped.
pub fn link_existing(form: &Form, guardians: &mut [GuardianInput]) {
    let posted = form.text("link_guardian");
    let Some((slot, id)) = posted.split_once(':') else { return };
    let (Ok(slot), Ok(id)) = (slot.parse::<usize>(), Uuid::parse_str(id)) else { return };
    if let Some(g) = guardians.get_mut(slot) {
        *g = GuardianInput {
            guardian_id: Some(id),
            relationship: std::mem::take(&mut g.relationship),
            receives_attendance: g.receives_attendance,
            can_see_charges: g.can_see_charges,
            is_payer: g.is_payer,
            verification: std::mem::take(&mut g.verification),
            ..GuardianInput::default()
        };
    }
}

/// The conflict banner of a form: what was found and the boxes that confirm it.
#[derive(Clone, Debug, Default)]
pub struct ConflictView {
    pub duplicates: Vec<MatchLine>,
    pub phones: Vec<MatchLine>,
    pub needs_distinct: bool,
    pub needs_phone: bool,
}

/// The grammatical gender of a relationship («الأم», «الأب»).
pub fn relationship_gender(value: &str) -> i18n::Gender {
    match Relationship::parse(value) {
        Some(Relationship::Mother | Relationship::Grandmother | Relationship::Aunt) => i18n::Gender::Female,
        _ => i18n::Gender::Male,
    }
}

/// `guardians` are the sections as submitted: the link button agrees with the relationship typed there.
pub fn conflict_view(findings: &Findings, guardians: &[GuardianInput], actor: &Actor, tr: Translator) -> ConflictView {
    let fmt = SchoolFormat::new(&actor.school, tr);
    ConflictView {
        duplicates: findings
            .duplicates
            .iter()
            .map(|m| MatchLine {
                primary: display_name(m.name_ar.as_deref(), m.name_latin.as_deref()),
                secondary: format!("{} · {}", localise_digits(&m.school_number, tr.digits), fmt.date(m.date_of_birth)),
                href: record_path(actor, m.student_id),
                ..MatchLine::default()
            })
            .collect(),
        phones: findings
            .phones
            .iter()
            .map(|m| MatchLine {
                primary: display_name(m.name_ar.as_deref(), m.name_latin.as_deref()),
                secondary: children_line(tr, &m.children, m.children.len() as i64),
                link: format!("{}:{}", m.section, m.guardian_id),
                link_label: tr.t_args("students-link-same-person", &Args::new().gender(relationship_gender(guardians.get(m.section).map_or("", |g| g.relationship.trim())))),
                ..MatchLine::default()
            })
            .collect(),
        needs_distinct: !findings.duplicates.is_empty(),
        needs_phone: !findings.phones.is_empty(),
    }
}

/// The text of a refusal with a code, for the banner of a form.
pub fn code_text(code: Code, tr: Translator) -> String {
    tr.t(code.title_key())
}

/// The warnings a redirect carries (`?warn=`), as the messages they stand for. Anything unknown is
/// dropped.
pub fn warning_texts(list: &str, tr: Translator) -> Vec<String> {
    list.split(',')
        .filter_map(|w| match w {
            "dob_implausible" => Some("students-warning-dob"),
            "email_in_use" => Some("students-warning-email"),
            "phone_unchanged" => Some("students-warning-phone"),
            _ => None,
        })
        .map(|key| tr.t(key))
        .collect()
}

/// The `?warn=` value for the warnings of a write.
pub fn warn_param(warnings: &[&str]) -> String {
    warnings.join(",")
}
