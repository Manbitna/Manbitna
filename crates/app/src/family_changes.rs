//! The change cards of a guardian's Home (064 FR-032 to FR-032b), one for each linked child, for the web page and
//! the phones.

use db::context::Request;
use db::timetable_changes::family::{self, Item};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::render::SchoolFormat;

/// openapi `FamilyCard`.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub student_id: Uuid,
    pub child_name: String,
    pub items: Vec<Line>,
    /// Changes beyond the three shown.
    pub more: usize,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub source: String,
    pub id: Uuid,
    pub group: String,
    pub now: String,
    pub scope: &'static str,
    pub session_id: Uuid,
    /// The lesson's day, for the link to its week; not part of the contract.
    #[serde(skip)]
    pub week: chrono::NaiveDate,
    /// `from` as the web card words it.
    #[serde(skip)]
    pub from_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

fn line(i: &Item, tr: Translator, fmt: &SchoolFormat) -> Line {
    let time = |t: chrono::NaiveTime| fmt.digits(&t.format("%H:%M").to_string());
    let mut now = format!("{} {}", fmt.session_day(i.date), time(i.start));
    if i.cancelled {
        now = tr.t_args("change-card-cancelled", &Args::new().str("when", now));
    }
    let before = match (i.old_weekday, i.old_date, i.old_start) {
        _ if i.cancelled => None,
        (Some(day), _, Some(at)) => Some(format!("{} {}", tr.t(&format!("weekday-{day}")), time(at))),
        (None, Some(date), Some(at)) if (date, at) != (i.date, i.start) => Some(format!("{} {}", fmt.session_day(date), time(at))),
        _ => None,
    };
    Line {
        source: i.source.clone(),
        id: i.source_id,
        group: i.group.clone(),
        now,
        scope: if i.weekly_from.is_some() { "weekly" } else { "once" },
        session_id: i.session_id,
        week: i.date,
        from_label: i.weekly_from.map(|d| fmt.session_day(d)).unwrap_or_default(),
        before,
        room: (!i.cancelled).then(|| i.room.clone()).flatten(),
        from: i.weekly_from.map(|d| d.to_string()),
    }
}

/// The cards to show now, nearest change first.
pub async fn cards(req: &Request<'_>, tr: Translator) -> db::Result<Vec<Card>> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut cards: Vec<Card> = Vec::new();
    for i in family::told(req).await? {
        if !domain::timetable_change::card_visible(i.now, i.told_at, i.date.and_time(i.start), i.date.and_time(i.end)) {
            continue;
        }
        if cards.last().is_none_or(|c| c.student_id != i.student_id) {
            cards.push(Card { student_id: i.student_id, child_name: i.child_name.clone(), items: Vec::new(), more: 0 });
        }
        let card = cards.last_mut().expect("pushed above");
        if card.items.len() < 3 {
            card.items.push(line(&i, tr, &fmt));
        } else {
            card.more += 1;
        }
    }
    Ok(cards)
}
