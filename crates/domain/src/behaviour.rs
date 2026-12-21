//! Student behaviour notes (feature 040): kinds, the fixed motive presets, text rules, the author's
//! correction window and the two «يحتاج انتباهك» card rules. Pure; the database enforces the same
//! lengths with CHECK constraints.

use chrono::NaiveDate;

/// FR-005. Praise is offered first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Praise,
    Concern,
    Incident,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Praise, Kind::Concern, Kind::Incident];

    pub const fn code(self) -> &'static str {
        match self {
            Kind::Praise => "praise",
            Kind::Concern => "concern",
            Kind::Incident => "incident",
        }
    }

    pub fn parse(code: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.code() == code)
    }

    /// The existing sprite icon shown with the word (FR-005: never colour alone).
    pub const fn icon(self) -> &'static str {
        match self {
            Kind::Praise => "thumbs-up",
            Kind::Concern => "circle-alert",
            Kind::Incident => "triangle-alert",
        }
    }

    /// The preset motive keys of the kind, «أخرى» last (FR-006). Fixed by the product.
    pub const fn motives(self) -> &'static [&'static str] {
        match self {
            Kind::Praise => &["praise.helped_classmate", "praise.participated", "praise.memorised", "praise.tidy", "praise.other"],
            Kind::Concern => &["concern.talking", "concern.no_homework", "concern.no_supplies", "concern.distracted", "concern.other"],
            Kind::Incident => &["incident.minor_fight", "incident.damaged_items", "incident.left_without_permission", "incident.other"],
        }
    }

    /// The «أخرى» key of the kind; never shown to the family (FR-011).
    pub fn other(self) -> String {
        format!("{}.other", self.code())
    }
}

/// FR-010: chosen every time, no default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Audience {
    Direction,
    Guardians,
    Both,
}

impl Audience {
    pub const ALL: [Audience; 3] = [Audience::Direction, Audience::Guardians, Audience::Both];

    pub const fn code(self) -> &'static str {
        match self {
            Audience::Direction => "direction",
            Audience::Guardians => "guardians",
            Audience::Both => "both",
        }
    }

    pub fn parse(code: &str) -> Option<Audience> {
        Audience::ALL.into_iter().find(|a| a.code() == code)
    }

    pub const fn includes_guardians(self) -> bool {
        matches!(self, Audience::Guardians | Audience::Both)
    }

    pub const fn includes_direction(self) -> bool {
        matches!(self, Audience::Direction | Audience::Both)
    }
}

pub const BODY_MAX: usize = 280;
pub const REASON_MAX: usize = 280;
pub const STAFF_MESSAGE_MAX: usize = 1000;
pub const EXPORT_MAX: usize = 200;

/// Why a note's content is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentError {
    /// No motive ticked (FR-006).
    NoMotive,
    /// A key that is not a preset of this kind.
    UnknownMotive,
    /// «أخرى» ticked and no text (FR-006).
    OtherNeedsText,
    /// More than 280 characters after trimming (FR-008).
    TooLong,
}

/// Trims `text`; `None` when empty. Lengths count characters, as the database does.
pub fn clean(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned)
}

/// Checks a note's kind, motives and text (FR-006, FR-008) and returns the cleaned text and the
/// motives deduplicated in preset order.
pub fn check_content(kind: Kind, motives: &[String], body: Option<&str>) -> Result<(Vec<String>, Option<String>), ContentError> {
    if motives.is_empty() {
        return Err(ContentError::NoMotive);
    }
    if motives.iter().any(|m| !kind.motives().contains(&m.as_str())) {
        return Err(ContentError::UnknownMotive);
    }
    let ordered: Vec<String> = kind.motives().iter().filter(|p| motives.iter().any(|m| m == *p)).map(|p| p.to_string()).collect();
    let body = clean(body);
    if body.as_ref().is_some_and(|b| b.chars().count() > BODY_MAX) {
        return Err(ContentError::TooLong);
    }
    if ordered.contains(&kind.other()) && body.is_none() {
        return Err(ContentError::OtherNeedsText);
    }
    Ok((ordered, body))
}

/// A required reason or word of at most `max` characters after trimming.
pub fn required_text(text: Option<&str>, max: usize) -> Option<String> {
    clean(text).filter(|t| t.chars().count() <= max)
}

/// The motives a family sees: every preset but «أخرى» (FR-011).
pub fn family_motives(motives: &[String]) -> impl Iterator<Item = &String> {
    motives.iter().filter(|m| !m.ends_with(".other"))
}

/// What the author's correction window depends on (FR-027).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowFacts {
    /// Any guardian acknowledged the current 005 item.
    pub guardian_acknowledged: bool,
    /// A director acknowledged it (`direction_acknowledged`).
    pub direction_acknowledged: bool,
    pub forwarded: bool,
    pub withdrawn: bool,
}

/// The author may correct or withdraw until the first acknowledgement or a forward (FR-027).
pub fn author_window_open(f: WindowFacts) -> bool {
    !(f.guardian_acknowledged || f.direction_acknowledged || f.forwarded || f.withdrawn)
}

/// Facts of one note for the two card types (FR-044).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardFacts {
    pub kind: Kind,
    pub audience: Audience,
    pub direction_acknowledged: bool,
    pub withdrawn: bool,
    /// The latest follow-up date still set (not cleared).
    pub follow_up_on: Option<NaiveDate>,
}

/// «حادثة للإدارة»: an incident to the direction no director has acknowledged, not withdrawn.
pub fn incident_card(f: CardFacts) -> bool {
    f.kind == Kind::Incident && f.audience.includes_direction() && !f.direction_acknowledged && !f.withdrawn
}

/// «متابعة مستحقة»: a follow-up date that has come, not cleared, note not withdrawn.
pub fn follow_up_card(f: CardFacts, today: NaiveDate) -> bool {
    !f.withdrawn && f.follow_up_on.is_some_and(|d| d <= today)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn kinds_and_audiences_round_trip_praise_first() {
        assert_eq!(Kind::ALL[0], Kind::Praise);
        for k in Kind::ALL {
            assert_eq!(Kind::parse(k.code()), Some(k));
            assert_eq!(k.motives().last().copied(), Some(k.other().as_str()));
            assert!(k.motives().iter().all(|m| m.starts_with(&format!("{}.", k.code()))));
        }
        for a in Audience::ALL {
            assert_eq!(Audience::parse(a.code()), Some(a));
        }
        assert_eq!(Kind::parse("x"), None);
        assert!(Audience::Both.includes_direction() && Audience::Both.includes_guardians());
        assert!(!Audience::Direction.includes_guardians() && !Audience::Guardians.includes_direction());
    }

    #[test]
    fn content_rules() {
        use ContentError::*;
        assert_eq!(check_content(Kind::Praise, &[], None), Err(NoMotive));
        assert_eq!(check_content(Kind::Praise, &v(&["concern.talking"]), None), Err(UnknownMotive));
        assert_eq!(check_content(Kind::Concern, &v(&["concern.other"]), Some("   ")), Err(OtherNeedsText));
        assert_eq!(check_content(Kind::Praise, &v(&["praise.tidy"]), Some(&"ا".repeat(281))), Err(TooLong));
        let (m, b) = check_content(Kind::Praise, &v(&["praise.tidy", "praise.helped_classmate", "praise.tidy"]), Some(&format!(" {} ", "ا".repeat(280)))).unwrap();
        assert_eq!(m, v(&["praise.helped_classmate", "praise.tidy"]));
        assert_eq!(b.unwrap().chars().count(), 280);
        assert_eq!(check_content(Kind::Incident, &v(&["incident.other"]), Some("نص")).unwrap().1.as_deref(), Some("نص"));
        assert_eq!(family_motives(&v(&["praise.tidy", "praise.other"])).count(), 1);
    }

    #[test]
    fn reasons_are_required_and_bounded() {
        assert_eq!(required_text(None, REASON_MAX), None);
        assert_eq!(required_text(Some("  "), REASON_MAX), None);
        assert_eq!(required_text(Some(&"x".repeat(281)), REASON_MAX), None);
        assert_eq!(required_text(Some(" سبب "), REASON_MAX).as_deref(), Some("سبب"));
    }

    #[test]
    fn window_closes_on_first_acknowledgement_or_forward() {
        assert!(author_window_open(WindowFacts::default()));
        for f in [
            WindowFacts { guardian_acknowledged: true, ..Default::default() },
            WindowFacts { direction_acknowledged: true, ..Default::default() },
            WindowFacts { forwarded: true, ..Default::default() },
            WindowFacts { withdrawn: true, ..Default::default() },
        ] {
            assert!(!author_window_open(f));
        }
    }

    #[test]
    fn card_rules() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let base = CardFacts { kind: Kind::Incident, audience: Audience::Direction, direction_acknowledged: false, withdrawn: false, follow_up_on: None };
        assert!(incident_card(base));
        assert!(incident_card(CardFacts { audience: Audience::Both, ..base }));
        assert!(!incident_card(CardFacts { audience: Audience::Guardians, ..base }));
        assert!(!incident_card(CardFacts { kind: Kind::Concern, ..base }));
        assert!(!incident_card(CardFacts { direction_acknowledged: true, ..base }));
        assert!(!incident_card(CardFacts { withdrawn: true, ..base }));
        assert!(!follow_up_card(base, day));
        assert!(follow_up_card(CardFacts { follow_up_on: Some(day), kind: Kind::Praise, ..base }, day));
        assert!(!follow_up_card(CardFacts { follow_up_on: day.succ_opt(), ..base }, day));
        assert!(!follow_up_card(CardFacts { follow_up_on: Some(day), withdrawn: true, ..base }, day));
    }
}
