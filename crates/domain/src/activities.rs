//! School activities (feature 047; data-model.md "Derived"). Pure: who counts as a participant, the deadline, who reads what and the input rules. Errors are translation keys.

use std::collections::BTreeMap;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

use crate::Role;

pub const MAX_NAME: usize = 120;
pub const MAX_PLACE: usize = 120;
pub const MAX_DESCRIPTION: usize = 2000;
pub const MAX_BRING: usize = 280;
pub const MAX_NOTE: usize = 280;
pub const MAX_REASON: usize = 280;
/// The 005 child-specific item of an invitation (research R1).
pub const ITEM_TYPE: &str = "activity_invitation";

macro_rules! codes {
    ($name:ident { $($variant:ident => $code:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $code),+ }
            }

            pub fn parse(code: &str) -> Option<Self> {
                match code { $($code => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

codes!(State { Draft => "draft", Published => "published", Cancelled => "cancelled", Discarded => "discarded" });
codes!(Answer { Agree => "agree", Decline => "decline" });
codes!(Channel { App => "app", Web => "web", Phone => "phone", Desk => "desk" });
codes!(SupervisorKind { Teacher => "teacher", Staff => "staff", Guardian => "guardian" });

// Which lists an activity is in.
codes!(View { Upcoming => "upcoming", Drafts => "drafts", Past => "past" });

/// Where an activity is listed on `today`, the school's date. A discarded one is nowhere (FR-003).
pub fn view(state: State, day: NaiveDate, today: NaiveDate) -> Option<View> {
    match state {
        State::Discarded => None,
        State::Draft => Some(View::Drafts),
        State::Published | State::Cancelled if day < today => Some(View::Past),
        State::Published | State::Cancelled => Some(View::Upcoming),
    }
}

/// The word shown for the state: a published activity whose day is over is `past`.
pub fn state_word(state: State, day: NaiveDate, today: NaiveDate) -> &'static str {
    match state {
        State::Published if day < today => "past",
        other => other.as_str(),
    }
}

/// Whether a pupil goes (FR-011).
pub fn participant(removed: bool, consent_required: bool, current: Option<Answer>) -> bool {
    !removed && (!consent_required || current == Some(Answer::Agree))
}

/// The facts of an activity that decide who may still answer. Times are the school's wall clock.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub state: State,
    pub day: NaiveDate,
    pub starts: NaiveTime,
    pub ends: NaiveTime,
    pub consent_required: bool,
    pub reply_by: Option<NaiveDate>,
}

/// Whether a guardian may still answer (FR-010): until the deadline, and before the start.
pub fn guardian_can_answer(t: &Timing, now: NaiveDateTime) -> bool {
    t.state == State::Published
        && t.consent_required
        && t.reply_by.is_some_and(|d| now.date() <= d)
        && now < t.day.and_time(t.starts)
}

/// Whether the direction may still record an answer (FR-012): until the activity ends.
pub fn office_can_record(role: Role, t: &Timing, now: NaiveDateTime) -> bool {
    role.is_office() && t.state == State::Published && t.consent_required && now < t.day.and_time(t.ends)
}

/// A supervisor's read access (FR-018): a live row, accepted this round, until the day is over.
pub fn supervisor_reads(removed: bool, accepted: bool, day: NaiveDate, today: NaiveDate) -> bool {
    !removed && accepted && today <= day
}

/// Who reads a guardian's note (FR-014). `supervising` is the kind of an accepted, live supervisor
/// row of the reader on this activity; `own_child` is a guardian reading about their own pupil.
pub fn reads_note(role: Role, supervising: Option<SupervisorKind>, own_child: bool) -> bool {
    role.is_office() || matches!(supervising, Some(SupervisorKind::Teacher | SupervisorKind::Staff)) || own_child
}

/// What was typed in the activity form.
#[derive(Clone, Debug, Default)]
pub struct Raw {
    pub name: String,
    pub place: String,
    pub day: String,
    pub starts: String,
    pub ends: String,
    pub description: String,
    pub bring: String,
    pub consent_required: bool,
    pub reply_by: String,
}

/// The checked form.
#[derive(Clone, Debug)]
pub struct Details {
    pub name: String,
    pub place: String,
    pub day: NaiveDate,
    pub starts: NaiveTime,
    pub ends: NaiveTime,
    pub description: Option<String>,
    pub bring: Option<String>,
    pub consent_required: bool,
    pub reply_by: Option<NaiveDate>,
}

/// Field name to translation key.
pub type Errors = BTreeMap<&'static str, &'static str>;

fn date(raw: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&arabic::digits::fold_digits(raw.trim()), "%Y-%m-%d").ok()
}

fn time(raw: &str) -> Option<NaiveTime> {
    let text = arabic::digits::fold_digits(raw.trim());
    NaiveTime::parse_from_str(&text, "%H:%M").or_else(|_| NaiveTime::parse_from_str(&text, "%H:%M:%S")).ok()
}

fn text(errors: &mut Errors, field: &'static str, raw: &str, max: usize, required: bool, key: &'static str) -> Option<String> {
    let value = raw.replace("\r\n", "\n").trim().to_string();
    let count = value.chars().count();
    if count > max || (required && count == 0) {
        errors.insert(field, key);
        return None;
    }
    (!value.is_empty()).then_some(value)
}

/// Checks a form (FR-002). `today` refuses a date already gone.
pub fn check(raw: &Raw, today: NaiveDate) -> Result<Details, Errors> {
    let mut errors = Errors::new();
    let name = text(&mut errors, "name", &raw.name, MAX_NAME, true, "activities-error-name");
    let place = text(&mut errors, "place", &raw.place, MAX_PLACE, true, "activities-error-place");
    let description = text(&mut errors, "description", &raw.description, MAX_DESCRIPTION, false, "activities-error-description");
    let bring = text(&mut errors, "bring", &raw.bring, MAX_BRING, false, "activities-error-bring");
    let day = date(&raw.day).filter(|d| *d >= today);
    if day.is_none() {
        errors.insert("day", "activities-error-day");
    }
    let starts = time(&raw.starts);
    if starts.is_none() {
        errors.insert("starts", "activities-error-time");
    }
    let ends = time(&raw.ends);
    match (starts, ends) {
        (_, None) => {
            errors.insert("ends", "activities-error-time");
        }
        (Some(s), Some(e)) if e <= s => {
            errors.insert("ends", "activities-error-ends");
        }
        _ => {}
    }
    let reply_by = if raw.consent_required {
        let answer_by = date(&raw.reply_by).filter(|r| day.is_none_or(|d| *r <= d));
        if answer_by.is_none() {
            errors.insert("reply_by", "activities-error-reply-by");
        }
        answer_by
    } else {
        None
    };
    match (name, place, day, starts, ends) {
        (Some(name), Some(place), Some(day), Some(starts), Some(ends)) if errors.is_empty() => Ok(Details {
            name,
            place,
            day,
            starts,
            ends,
            description,
            bring,
            consent_required: raw.consent_required,
            reply_by,
        }),
        _ => Err(errors),
    }
}

/// A guardian's or the office's note: optional, short.
pub fn note(raw: &str) -> Result<Option<String>, &'static str> {
    let value = raw.trim();
    if value.chars().count() > MAX_NOTE {
        return Err("activities-error-note");
    }
    Ok((!value.is_empty()).then(|| value.to_string()))
}

/// Why an activity is cancelled: required (FR-023).
pub fn cancel_reason(raw: &str) -> Result<String, &'static str> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > MAX_REASON {
        return Err("activities-error-reason");
    }
    Ok(value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn raw() -> Raw {
        Raw {
            name: "زيارة".into(),
            place: "الحديقة".into(),
            day: "2026-12-29".into(),
            starts: "٠٩:٠٠".into(),
            ends: "12:30".into(),
            consent_required: true,
            reply_by: "2026-12-27".into(),
            ..Raw::default()
        }
    }

    #[test]
    fn a_good_form_passes_and_folds_arabic_digits() {
        let got = check(&raw(), d(24)).unwrap();
        assert_eq!(got.starts, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        assert_eq!((got.reply_by, got.description), (Some(d(27)), None));
    }

    #[test]
    fn each_wrong_field_is_named() {
        let bad = Raw { name: " ".into(), place: "x".repeat(121), ends: "09:00".into(), reply_by: "2026-12-30".into(), ..raw() };
        let errors = check(&bad, d(24)).unwrap_err();
        assert_eq!(errors.keys().copied().collect::<Vec<_>>(), ["ends", "name", "place", "reply_by"]);
        assert!(check(&raw(), d(30)).unwrap_err().contains_key("day"), "a date already gone");
    }

    #[test]
    fn without_consent_there_is_no_deadline() {
        let got = check(&Raw { consent_required: false, ..raw() }, d(24)).unwrap();
        assert_eq!(got.reply_by, None);
    }

    #[test]
    fn a_participant_needs_an_approval_only_when_one_is_asked() {
        use Answer::*;
        assert!(participant(false, true, Some(Agree)) && !participant(false, true, None));
        assert!(!participant(false, true, Some(Decline)));
        assert!(participant(false, false, None) && !participant(true, false, Some(Agree)));
    }

    #[test]
    fn deadlines_and_access() {
        let t = Timing {
            state: State::Published,
            day: d(29),
            starts: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            ends: NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
            consent_required: true,
            reply_by: Some(d(27)),
        };
        let at = |day, h| d(day).and_hms_opt(h, 0, 0).unwrap();
        assert!(guardian_can_answer(&t, at(27, 23)) && !guardian_can_answer(&t, at(28, 0)));
        assert!(office_can_record(Role::Director, &t, at(29, 11)) && !office_can_record(Role::Director, &t, at(29, 12)));
        assert!(!office_can_record(Role::Teacher, &t, at(24, 9)));
        assert!(!office_can_record(Role::Director, &Timing { consent_required: false, ..t }, at(24, 9)));
        assert!(supervisor_reads(false, true, d(29), d(29)) && !supervisor_reads(false, true, d(29), d(30)));
        assert!(!supervisor_reads(false, false, d(29), d(24)) && !supervisor_reads(true, true, d(29), d(24)));
        assert!(reads_note(Role::Teacher, Some(SupervisorKind::Teacher), false));
        assert!(!reads_note(Role::Guardian, Some(SupervisorKind::Guardian), false));
    }

    #[test]
    fn a_past_published_activity_is_in_the_past_list() {
        assert_eq!(view(State::Published, d(20), d(24)), Some(View::Past));
        assert_eq!(view(State::Draft, d(20), d(24)), Some(View::Drafts));
        assert_eq!(view(State::Discarded, d(29), d(24)), None);
        assert_eq!(state_word(State::Published, d(20), d(24)), "past");
    }
}
