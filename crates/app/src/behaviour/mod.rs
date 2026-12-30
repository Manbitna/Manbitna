//! Behaviour notes (feature 040): what the web pages, the JSON API and the MCP tools share. The
//! wording of kinds and presets per pupil (research §5: the server words, the clients show), the
//! refusal codes, the family copy's neutral item line, the director's CSV and the two
//! «يحتاج انتباهك» card types (FR-044).

use db::behaviour::{Kind, NoteRow, Refusal};
use i18n::{Args, Gender, Lang, Translator};
use uuid::Uuid;

use crate::http::ProblemCode;

/// The pupil's recorded sex as a Fluent gender (FR-007).
pub fn gender(sex: &str) -> Gender {
    if sex == "female" { Gender::Female } else { Gender::Male }
}

/// The word of a kind (FR-005); the icon is [`Kind::icon`].
pub fn kind_word(tr: Translator, kind: Kind) -> String {
    tr.t(&format!("behaviour-kind-{}", kind.code()))
}

/// Fluent key of a preset (`praise.helped_classmate` -> `behaviour-motive-praise-helped-classmate`).
pub fn motive_key(key: &str) -> String {
    format!("behaviour-motive-{}", key.replace(['.', '_'], "-"))
}

/// A preset worded for the pupil (FR-007).
pub fn motive_word(tr: Translator, key: &str, sex: &str) -> String {
    tr.t_args(&motive_key(key), &Args::new().gender(gender(sex)))
}

/// The worded presets of a kind for one pupil, in product order, «أخرى» last: `(key, label)`.
pub fn motive_choices(tr: Translator, kind: Kind, sex: &str) -> Vec<(&'static str, String)> {
    kind.motives().iter().map(|k| (*k, motive_word(tr, k, sex))).collect()
}

/// The motives as the family reads them: worded, «أخرى» left out (FR-011).
pub fn family_motives(tr: Translator, motives: &[String], sex: &str) -> Vec<String> {
    domain::behaviour::family_motives(motives).map(|m| motive_word(tr, m, sex)).collect()
}

/// Who signs a note for its family: the role held when writing it, worded for the person (FR-046).
pub fn signature(tr: Translator, role: &str, form: Option<&str>, name: &str) -> String {
    let key = if role == domain::Role::Director.as_str() { "behaviour-family-from-director" } else { "behaviour-family-from" };
    tr.t_args(key, &Args::new().gender(person_gender(form)).str("name", name.to_owned()))
}

/// The line a family reads instead of a withdrawn note: the role of the person who withdrew it (FR-046).
pub fn withdrawn_line(tr: Translator, role: &str, form: Option<&str>) -> String {
    let key = if role == domain::Role::Director.as_str() { "behaviour-family-withdrawn-director" } else { "behaviour-family-withdrawn" };
    tr.t_args(key, &Args::new().gender(person_gender(form)))
}

/// A form of address (`f`, `m`, unset: masculine) as a Fluent gender.
pub fn person_gender(form: Option<&str>) -> Gender {
    if form == Some("f") { Gender::Female } else { Gender::Male }
}

/// The lock-screen alert a family gets, as the preview says it (FR-031): the school by its name, nothing else.
pub fn push_line(tr: Translator, actor: &db::context::Actor) -> String {
    let school = crate::page::display_name_for(tr.lang, Some(&actor.school.name_ar), actor.school.name_latin.as_deref());
    tr.t_args("behaviour-compose-push-line", &Args::new().str("school", school))
}

/// The neutral first line of each family copy, in the school's default language: the 005 lists show
/// it as the item's title, so it never names the pupil, the kind or the text (FR-031).
pub fn item_body(actor: &db::context::Actor) -> String {
    let lang = Lang::parse(&actor.school.default_language).unwrap_or(Lang::DEFAULT);
    Translator::new(lang, arabic::DigitSystem::Latn).t("behaviour-family-item-body")
}

/// The problem code and the Fluent message the forms show for a refusal.
pub fn refusal(r: &Refusal) -> (ProblemCode, Option<&'static str>) {
    match r {
        Refusal::Missing => (ProblemCode::NotFound, None),
        Refusal::Forbidden => (ProblemCode::Forbidden, Some("behaviour-error-reach")),
        Refusal::Invalid("motives") => (ProblemCode::ValidationFailed, Some("behaviour-error-motives")),
        Refusal::Invalid("body") => (ProblemCode::ValidationFailed, Some("behaviour-error-body")),
        Refusal::Invalid("reason") | Refusal::Invalid("directionWord") | Refusal::Invalid("text") => {
            (ProblemCode::ValidationFailed, Some("behaviour-error-reason"))
        }
        Refusal::Invalid("purpose") => (ProblemCode::ValidationFailed, Some("behaviour-error-purpose")),
        Refusal::Invalid(_) | Refusal::PupilsUnconfirmed => (ProblemCode::ValidationFailed, None),
        Refusal::WindowClosed => (ProblemCode::StaleRevision, Some("behaviour-error-window")),
        Refusal::Withdrawn => (ProblemCode::StaleRevision, Some("behaviour-error-withdrawn")),
        Refusal::Stale => (ProblemCode::StaleRevision, Some("behaviour-error-stale")),
        Refusal::TooMany => (ProblemCode::ValidationFailed, Some("behaviour-error-too-many")),
        Refusal::Db(_) => (ProblemCode::Internal, None),
    }
}

/// Announces after the commit: the 005 alert intents (one batched queue call, FR-043) and the staff
/// alerts (the sweep picks up any the queue misses).
pub async fn announce(queue: Option<&crate::jobs::EventsQueue>, school_id: Uuid, intents: Vec<Uuid>, staff: Vec<Uuid>) {
    crate::inbox::delivery::announce_all(queue, school_id, intents).await;
    crate::inbox::delivery::announce_staff(queue, school_id, staff).await;
}

/// 040 FR-035: inside a guardian's 005 acknowledgement or reply, alert a behaviour note's author
/// (`db::behaviour::alerts::family_answered`); the ids go to [`announce`] after the commit.
pub async fn family_answered(req: &db::context::Request<'_>, notice: Option<Uuid>, thread: Option<Uuid>) -> db::Result<Vec<Uuid>> {
    db::behaviour::alerts::family_answered(req, notice, thread).await.map_err(|e| match e {
        Refusal::Db(e) => e,
        _ => db::Error::Data("behaviour family alert refused".into()),
    })
}

/// The idempotency keys of a send (`now_ms` = the request's clock).
pub fn keys(now_ms: u64) -> db::behaviour::send::Keys {
    db::behaviour::send::Keys {
        draft: crate::http::uuid_v7(now_ms),
        publish: crate::http::uuid_v7(now_ms),
        batch: crate::http::uuid_v7(now_ms),
    }
}

/// The director's export as CSV (FR-031a): a confidentiality line first, then one row per note with
/// the current version, worded for each pupil. Cells are quoted; a cell that starts with `=`, `+`,
/// `-` or `@` gets a leading apostrophe so a spreadsheet never runs it.
pub fn export_csv(tr: Translator, rows: &[NoteRow]) -> String {
    let cell = |s: &str| {
        let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_owned() };
        format!("\"{}\"", s.replace('"', "\"\""))
    };
    let mut out = String::from('\u{feff}');
    out.push_str(&cell(&tr.t("behaviour-export-confidential")));
    out.push('\n');
    let header = [
        "behaviour-col-date", "behaviour-col-pupil", "behaviour-col-kind", "behaviour-col-motives", "behaviour-compose-text",
        "behaviour-col-author", "behaviour-col-state",
    ];
    out.push_str(&header.iter().map(|k| cell(&tr.t(k))).collect::<Vec<_>>().join(","));
    out.push('\n');
    for r in rows {
        let motives: Vec<String> = r.motives.iter().map(|m| motive_word(tr, m, &r.pupil.sex)).collect();
        let state = if r.withdrawn {
            tr.t("behaviour-state-withdrawn")
        } else if r.version > 1 {
            tr.t("behaviour-state-corrected")
        } else {
            tr.t("behaviour-state-sent")
        };
        let line = [
            r.sent_at.format("%Y-%m-%d %H:%M").to_string(),
            r.pupil.name.clone(),
            kind_word(tr, r.kind),
            motives.join(" · "),
            r.body.clone().unwrap_or_default(),
            r.author_name.clone(),
            state,
        ];
        out.push_str(&line.iter().map(|s| cell(s)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

/// The note's link for a director or the author, on the web (`/s/{slug}/{role}/behaviour-notes/{id}`).
pub fn web_href(slug: &str, role: domain::Role, id: Uuid) -> String {
    format!("/s/{slug}/{}/behaviour-notes/{id}", role.as_str())
}

/// The two card types of FR-044 in «يحتاج انتباهك»: an incident to the direction nobody acknowledged,
/// and a follow-up date that has come. Directors only; a card shows the pupil and who or when,
/// never the text or the motives.
pub struct AttentionCards;

pub const CARD_INCIDENT: &str = "behaviour_incident";
pub const CARD_FOLLOW_UP: &str = "behaviour_follow_up";
/// The clients' route key for "open the note".
pub const CARD_ROUTE: &str = "behaviour_note";

impl crate::homes::AttentionProvider for AttentionCards {
    fn cards<'a, 'b>(
        &'a self,
        req: &'a db::context::Request<'b>,
        tr: Translator,
    ) -> crate::http::BoxFuture<'a, db::Result<Vec<crate::homes::AttentionCard>>> {
        Box::pin(async move {
            if req.actor.role != domain::Role::Director {
                return Ok(Vec::new());
            }
            let rows = db::behaviour::read::attention(req).await.map_err(|e| match e {
                Refusal::Db(e) => e,
                _ => db::Error::Data("behaviour attention refused".into()),
            })?;
            let today = req.actor.school.today;
            let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
            let mut cards = Vec::new();
            for r in rows {
                let href = web_href(&req.actor.school.slug, req.actor.role, r.id);
                let action = |label: String| crate::homes::AttentionAction {
                    label,
                    route: CARD_ROUTE.into(),
                    id: Some(r.id.to_string()),
                    presentation: crate::homes::Presentation::Page,
                    href: href.clone(),
                };
                if domain::behaviour::incident_card(r.card()) {
                    cards.push(crate::homes::AttentionCard {
                        id: format!("{CARD_INCIDENT}:{}", r.id),
                        kind: CARD_INCIDENT.into(),
                        word: tr.t("behaviour-card-incident"),
                        title: r.pupil.name.clone(),
                        status: tr.t_args(
                            "behaviour-card-incident-status",
                            &Args::new().str("author", r.author_name.clone()).str("time", fmt.datetime(r.sent_at)),
                        ),
                        action: action(tr.t("behaviour-card-open")),
                        urgent: false,
                        escalated: false,
                        since: r.sent_at,
                    });
                }
                if domain::behaviour::follow_up_card(r.card(), today)
                    && let Some(on) = r.follow_up_on
                {
                    cards.push(crate::homes::AttentionCard {
                        id: format!("{CARD_FOLLOW_UP}:{}", r.id),
                        kind: CARD_FOLLOW_UP.into(),
                        word: tr.t("behaviour-card-follow-up"),
                        title: r.pupil.name.clone(),
                        status: tr.t_args("behaviour-card-follow-up-status", &Args::new().str("date", fmt.date(on))),
                        action: action(tr.t("behaviour-card-open")),
                        urgent: false,
                        escalated: false,
                        since: on.and_hms_opt(0, 0, 0).map(|d| d.and_utc()).unwrap_or(r.sent_at),
                    });
                }
            }
            Ok(cards)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arabic::DigitSystem;

    #[test]
    fn every_preset_is_worded_in_every_language_and_sex() {
        for lang in Lang::ALL {
            let tr = Translator::new(lang, DigitSystem::Latn);
            for kind in Kind::ALL {
                assert!(!kind_word(tr, kind).starts_with("behaviour-"), "{lang:?} {kind:?}");
                for sex in ["male", "female"] {
                    for (key, label) in motive_choices(tr, kind, sex) {
                        assert!(!label.is_empty() && !label.starts_with("behaviour-"), "{lang:?} {key} {sex}");
                    }
                }
            }
        }
        let ar = Translator::new(Lang::Ar, DigitSystem::Latn);
        assert_eq!(motive_word(ar, "praise.helped_classmate", "female"), "ساعدت زميلتها");
        assert_eq!(motive_word(ar, "praise.helped_classmate", "male"), "ساعد زميله");
        assert_eq!(family_motives(ar, &["praise.tidy".into(), "praise.other".into()], "male"), vec!["رتّب مكانه".to_string()]);
    }

    #[test]
    fn the_csv_starts_with_the_confidentiality_line_and_neutralises_formulas() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let csv = export_csv(tr, &[]);
        assert!(csv.lines().next().unwrap().contains("سرّي"));
        let row = NoteRow {
            id: Uuid::nil(),
            pupil: db::behaviour::Pupil { id: Uuid::nil(), name: "=cmd".into(), sex: "male".into() },
            author_membership_id: Uuid::nil(),
            author_name: "a".into(),
            author_form: None,
            author_role: "teacher".into(),
            group_id: None,
            group_label: None,
            session_ref: None,
            audience: db::behaviour::Audience::Direction,
            sent_at: chrono::Utc::now(),
            version: 1,
            kind: Kind::Praise,
            motives: vec!["praise.tidy".into()],
            body: Some("نص \"مقتبس\"".into()),
            direction_acknowledged: false,
            read_by_direction: false,
            forwarded: false,
            withdrawn: false,
            follow_up_on: None,
            notice_id: None,
            family: Default::default(),
            unread: false,
            staff_messages: 0,
        };
        let csv = export_csv(tr, &[row]);
        assert!(csv.contains("\"'=cmd\"") && csv.contains("\"\"مقتبس\"\""));
    }
}
