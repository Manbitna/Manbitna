//! Feature 013 FR-001–FR-007: the shared renderer is semantic and independent of the editing island.
use app::assets;
use app::ui::{GridDay, GridSlot, WeekGrid};
use arabic::DigitSystem;
use askama::Template;
use i18n::{Lang, Translator};

#[derive(Template)]
#[template(
    source = "{% import \"components/week_grid.html\" as wg %}{% call wg::week_grid(grid) %}{% endcall %}",
    ext = "html"
)]
struct Fixture {
    tr: Translator,
    grid: WeekGrid,
}

#[test]
fn every_day_has_a_semantic_header_and_saturday_is_not_lost() {
    let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
    let mut grid = WeekGrid {
        label: tr.t("timetable-grid-label"),
        selected_day: 6,
        hours: 4,
        from_hour: 8,
        ..WeekGrid::default()
    };
    grid.days = WeekGrid::weekdays(&[5, 6])
        .into_iter()
        .map(|weekday| GridDay {
            weekday,
            name: tr.t(&format!("weekday-{weekday}")),
            is_today: weekday == 6,
            slots: if weekday == 6 {
                vec![GridSlot {
                    title: "العربية للمبتدئين".into(),
                    start: "08:00".into(),
                    end: "09:00".into(),
                    time: "08:00–09:00".into(),
                    href: "/session".into(),
                    classes: WeekGrid::place(480, 540),
                    ..GridSlot::default()
                }]
            } else {
                vec![]
            },
            ..GridDay::default()
        })
        .collect();
    let html = Fixture { tr, grid }.render().unwrap();
    assert!(html.contains("<table class=\"wg\""));
    assert_eq!(html.matches("scope=\"col\"").count(), 7);
    assert!(html.contains("aria-current=\"date\""));
    assert!(html.contains("العربية للمبتدئين"));
    assert!(!html.contains("day-list"));
    assert!(!html.contains("style="));
}
