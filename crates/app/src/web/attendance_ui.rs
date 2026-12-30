//! View helpers shared by the attendance pages of feature 004 (T037; research R5; web-routes.md
//! "Conventions specific to 004"): the wording of the four marks, with the school's own renaming.
//!
//! Every page and fragment that shows a mark takes its words from here, so the register control (#14), the
//! status chips (#24), the call sheet and the family view all say the same thing, and a school that
//! renames «غائب» to its own word changes it everywhere at once (FR-013). The meaning of a mark never
//! changes with its wording.

use axum::http::header::{self, HeaderValue};
use axum::response::Response;
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use db::context::{Actor, Request};
use domain::absence::{AbsenceStatus, DeskState, local_to_utc};
use domain::attendance::{Label, Mark, MarkLabels};
use domain::{Action, Decision, Resource, can_with};
use i18n::Translator;

use crate::page::member;
use crate::ui::AttendanceWords;
use crate::{Config, Relationships};

/// Evaluates a feature 004 policy action against the request's transaction relationships (never cached).
pub async fn allow_action(req: &Request<'_>, action: Action, resource: &Resource, today: NaiveDate) -> bool {
    let actor = domain::Actor::Member(member(&req.actor));
    let rel = Relationships::new(&req.tx);
    crate::obs::decided(action, can_with(&actor, action, resource, &rel, today).await) == Decision::Allow
}

pub fn now_utc(config: &Config) -> DateTime<Utc> {
    let ms = (config.now_ms)() as i64;
    Utc.timestamp_millis_opt(ms).single().unwrap_or_else(Utc::now)
}

pub fn school_today(actor: &Actor, now: DateTime<Utc>) -> NaiveDate {
    let tz: chrono_tz::Tz = actor.school.timezone.parse().unwrap_or(chrono_tz::UTC);
    now.with_timezone(&tz).date_naive()
}

/// What a register row says of a pupil beside the marks: in an activity (047 FR-025), announced absent by the
/// family (059 FR-007, never why).
pub fn roster_flags(tr: Translator, e: &db::registers::RosterEntry) -> String {
    [(e.activity, "activities-register-mark"), (e.announced, "absence-notice-register-mark")]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, key)| tr.t(key))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// 004 pages carry `Cache-Control: private, no-store` (web-routes.md "Conventions specific to 004").
pub fn private_no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response
}

/// Parses an RFC 3339 instant or an HTML `datetime-local` (`YYYY-MM-DDTHH:MM`) in the school's timezone.
pub fn parse_school_datetime(raw: &str, tz_name: &str) -> Option<DateTime<Utc>> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    let tz: chrono_tz::Tz = tz_name.parse().unwrap_or(chrono_tz::UTC);
    let naive = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .ok()?;
    Some(local_to_utc(tz, naive.date(), naive.time()))
}

/// Older, already-open forms still submit a single `datetime-local` value.
pub fn date_time_input(form: &crate::forms::Form, name: &str) -> String {
    let date = form.text(name);
    match form.get(&format!("{name}_time")) {
        Some(time) => format!("{date}T{}", time.trim()),
        None => date,
    }
}

/// The whole of `day` as the two values of an absence form: its midnight and the next.
pub fn whole_day(day: NaiveDate) -> (String, String) {
    (format!("{day}T00:00"), format!("{}T00:00", day.succ_opt().unwrap_or(day)))
}

/// The dates the shortcuts of an absence form set.
pub struct AbsenceDays {
    pub today: NaiveDate,
    pub tomorrow: NaiveDate,
}

impl AbsenceDays {
    pub fn new(today: NaiveDate) -> Self {
        Self { today, tomorrow: today.succ_opt().unwrap_or(today) }
    }
}

/// The day a shortcut of the form asked for, or `None` when the form itself was sent.
pub fn day_asked(form: &crate::forms::Form) -> Option<NaiveDate> {
    form.get("day").and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
}

pub fn format_datetime_local(dt: DateTime<Utc>, tz_name: &str) -> String {
    let tz: chrono_tz::Tz = tz_name.parse().unwrap_or(chrono_tz::UTC);
    dt.with_timezone(&tz).format("%Y-%m-%dT%H:%M").to_string()
}

pub fn absence_status_chip(status: AbsenceStatus) -> &'static str {
    match status {
        AbsenceStatus::Reported => "att-chip--warn",
        AbsenceStatus::Confirmed => "att-chip--ok",
        AbsenceStatus::Withdrawn => "",
    }
}

pub fn desk_state_chip(state: DeskState) -> &'static str {
    match state {
        DeskState::PendingConfirmation | DeskState::Pending => "att-chip--warn",
        DeskState::Assigned => "att-chip--ok",
        DeskState::Cancelled => "",
        DeskState::Uncovered => "att-chip--danger",
    }
}

/// The words of one mark: the school's own text when it renamed the mark, else the Fluent message
/// (`mark-present`, `mark-absent`, `mark-late`, `mark-excused`).
pub fn mark_label(tr: &Translator, labels: &MarkLabels, mark: Mark) -> String {
    match labels.label(mark) {
        Label::Custom(text) => text.to_string(),
        Label::Standard(key) => tr.t(key),
    }
}

/// The words of the attendance control #14. The control's `excused` segment is the short word (بعذر)
/// unless the school renamed the mark, in which case its own word is used there too; the status chip and
/// every other place use [`mark_label`].
pub fn attendance_words(tr: &Translator, labels: &MarkLabels) -> AttendanceWords {
    let short_excused = match labels.label(Mark::Excused) {
        Label::Custom(text) => text.to_string(),
        Label::Standard(_) => tr.t("mark-excused-short"),
    };
    AttendanceWords {
        present: mark_label(tr, labels, Mark::Present),
        absent: mark_label(tr, labels, Mark::Absent),
        late: mark_label(tr, labels, Mark::Late),
        excused: short_excused,
        unmarked: tr.t("mark-unmarked"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arabic::DigitSystem;
    use i18n::Lang;

    fn ar() -> Translator {
        Translator::new(Lang::Ar, DigitSystem::Latn)
    }

    #[test]
    fn the_standard_wording_comes_from_the_catalog_in_every_language() {
        let standard = MarkLabels::standard();
        for lang in [Lang::Ar, Lang::Fr, Lang::En] {
            let tr = Translator::new(lang, DigitSystem::Latn);
            for mark in Mark::ALL {
                let text = mark_label(&tr, &standard, mark);
                assert!(!text.is_empty() && text != mark.message_key(), "{lang:?} {mark:?}: `{text}`");
            }
        }
        assert_eq!(mark_label(&ar(), &standard, Mark::Absent), "غائب");
        assert_eq!(mark_label(&ar(), &standard, Mark::Excused), "غائب بعذر");
    }

    #[test]
    fn a_school_wording_replaces_the_standard_one_for_that_mark_only() {
        let labels = MarkLabels::from_pairs([("absent", "متغيّب"), ("excused", "معذور")]).unwrap();
        assert_eq!(mark_label(&ar(), &labels, Mark::Absent), "متغيّب");
        assert_eq!(mark_label(&ar(), &labels, Mark::Present), "حاضر", "the others keep the standard wording");
        let words = attendance_words(&ar(), &labels);
        assert_eq!(words.absent, "متغيّب");
        assert_eq!(words.excused, "معذور", "the school's word is used in the control too");
        assert_eq!(words.present, "حاضر");
    }

    #[test]
    fn the_control_uses_the_short_excused_word_unless_the_school_renamed_it() {
        let words = attendance_words(&ar(), &MarkLabels::standard());
        assert_eq!(words.excused, "بعذر");
        assert_eq!(words.unmarked, "لم يُسجَّل");
        assert_eq!((words.present.as_str(), words.late.as_str()), ("حاضر", "متأخر"));
    }
}
