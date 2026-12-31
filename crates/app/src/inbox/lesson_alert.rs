//! The words of a timetable change's push and email (066 FR-031, FR-033): group, day, time, what moved and who
//! teaches now. No reason and no other pupil's name.

use db::inbox::lesson_alert::LessonAlert;
use i18n::{Args, Translator};

use crate::render::SchoolFormat;

pub fn line(a: &LessonAlert, tr: Translator, fmt: &SchoolFormat) -> String {
    let time = |t: chrono::NaiveTime| fmt.digits(&t.format("%H:%M").to_string());
    let key = match (a.cancelled, a.added) {
        (true, _) => "lesson-alert-cancelled",
        (_, true) => "lesson-alert-added",
        _ => "lesson-alert-changed",
    };
    let mut text = tr.t_args(
        key,
        &Args::new().str("group", a.group.clone()).str("date", fmt.session_day(a.date)).str("start", time(a.start)).str("to", time(a.end)),
    );
    if !a.cancelled {
        if let Some(room) = &a.room {
            text += &tr.t_args("lesson-alert-room", &Args::new().str("room", room.clone()));
        }
        if let Some(teacher) = &a.teacher {
            text += &tr.t_args("lesson-alert-teacher", &Args::new().str("teacher", teacher.clone()));
        }
        let was = match (a.old_weekday, a.old_date, a.old_start) {
            (Some(day), _, Some(at)) => Some(format!("{} {}", tr.t(&format!("weekday-{day}")), time(at))),
            (None, Some(date), Some(at)) if a.weekly_from.is_none() => Some(format!("{} {}", fmt.session_day(date), time(at))),
            _ => None,
        };
        if let Some(was) = was {
            text += &tr.t_args("lesson-alert-was", &Args::new().str("before", was));
        }
    }
    if let Some(from) = a.weekly_from {
        text = tr.t_args("lesson-alert-weekly", &Args::new().str("from", fmt.session_day(from)).str("text", text));
    }
    if a.undone {
        text = tr.t_args("lesson-alert-undone", &Args::new().str("text", text));
    }
    if let Some(child) = &a.child {
        let first = child.split_whitespace().next().unwrap_or(child).to_owned();
        text = tr.t_args("lesson-alert-child", &Args::new().str("child", first).str("text", text));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-031: the moved lesson with its old time, every week, for one child.
    #[test]
    fn a_weekly_move_for_a_child() {
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let at = |h| chrono::NaiveTime::from_hms_opt(h, 0, 0).unwrap();
        let tr = Translator::new(i18n::Lang::parse("ar").unwrap(), arabic::DigitSystem::from_code("latn").unwrap());
        let fmt = SchoolFormat::of(tr, "maghreb", "gregorian", "");
        let alert = LessonAlert {
            child: Some("سلمى الناصري".into()), group: "الأولى أ".into(), date: day(23), start: at(10), end: at(11), weekly_from: Some(day(23)),
            cancelled: false, added: false, undone: false, room: Some("قاعة 3".into()), teacher: None, old_date: None, old_weekday: Some(2), old_start: Some(at(8)),
            month_names: "maghreb".into(), calendar_display: "gregorian".into(),
        };
        let text = line(&alert, tr, &fmt);
        for part in ["سلمى", "الأولى أ", "10:00", "11:00", "قاعة 3", "08:00", "23 ديسمبر"] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("الناصري") && !text.contains("lesson-alert"), "{text}");
    }
}
