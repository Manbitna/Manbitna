//! Feature 013 FR-001–FR-007 (amended by 067): the shared `week_axis` renderer is semantic and independent of the editing island.
use app::assets;
use app::schedule::{AxisDay, AxisLesson, WeekAxis};
use app::ui::{GridDay, WeekGrid};
use arabic::DigitSystem;
use askama::Template;
use i18n::{Lang, Translator};

#[derive(Template)]
#[template(source = "{% import \"components/week_grid.html\" as wg %}{% call wg::week_axis(axis) %}{% endcall %}", ext = "html")]
struct Fixture {
    tr: Translator,
    axis: WeekAxis,
}

#[test]
fn every_day_has_a_semantic_header_and_saturday_is_not_lost() {
    let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
    let mut axis = WeekAxis { label: tr.t("timetable-grid-label"), selected_day: 6, lanes: 1, height: "wg-lh4 wg-lm0".into(), ..WeekAxis::default() };
    axis.days = WeekGrid::weekdays(&[5, 6])
        .into_iter()
        .map(|weekday| AxisDay {
            head: GridDay { weekday, name: tr.t(&format!("weekday-{weekday}")), is_today: weekday == 6, ..GridDay::default() },
            lesson_count: usize::from(weekday == 6),
            lessons: if weekday == 6 {
                vec![AxisLesson {
                    id: "s1".into(),
                    group: "العربية للمبتدئين".into(),
                    start: "08:00".into(),
                    end: "09:00".into(),
                    time: "08:00–09:00".into(),
                    href: "/session".into(),
                    classes: WeekGrid::place(0, 60),
                    ..AxisLesson::default()
                }]
            } else {
                vec![]
            },
            ..AxisDay::default()
        })
        .collect();
    let html = Fixture { tr, axis }.render().unwrap();
    assert!(html.contains("<table class=\"wg wg-cal"));
    assert_eq!(html.matches("scope=\"col\"").count(), 7);
    assert!(html.contains("aria-current=\"date\""));
    assert!(html.contains("العربية للمبتدئين"));
    assert!(!html.contains("day-list"));
    assert!(!html.contains("style="));
}
