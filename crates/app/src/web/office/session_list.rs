//! The rows of today's sessions and of the session search (046 T030): one item builder, so both lists
//! show the same columns, links and ⋯ actions (038 FR-052, FR-057 for cancelling and calling).

use db::timetable::reads::SessionView;
use i18n::Translator;

use crate::data_view::{Action, Row, RowActions};
use crate::queue::{Item, Spec};
use crate::render::SchoolFormat;
use crate::schedule::{self, RegisterInfo};
use crate::ui::Cell;

/// `(key, label, width)` of both lists.
fn columns(tr: Translator) -> Vec<(&'static str, String, u8)> {
    vec![
        ("group", tr.t("ui-col-group"), 0),
        ("time", tr.t("ui-col-time"), 14),
        ("teacher", tr.t("ui-col-teacher"), 18),
        ("room", tr.t("ui-col-room"), 12),
        ("change", tr.t("ui-col-status"), 12),
        ("status", tr.t("office-col-register"), 14),
    ]
}

/// The apps' list of one day.
pub(crate) fn today_spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "today",
        base,
        title_key: "today-title",
        views: vec![
            ("all", tr.t("dv-all")),
            ("late", tr.t("sessions-view-late")),
            ("noteacher", tr.t("sessions-view-no-teacher")),
            ("cancelled", tr.t("sessions-view-cancelled")),
        ],
        filters: vec![
            ("date", tr.t("sessions-filter-date")),
            ("teacher", tr.t("ui-col-teacher")),
            ("room", tr.t("ui-col-room")),
        ],
        columns: columns(tr),
        search_label: Some(tr.t("sessions-search-label")),
        empty: tr.t("today-empty"),
    }
}

/// The web's list of a day or of up to 31 days.
pub(crate) fn day_spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "sessions",
        base,
        title_key: "today-title",
        views: vec![
            ("all", tr.t("dv-all")),
            ("late", tr.t("sessions-view-late")),
            ("noteacher", tr.t("sessions-view-no-teacher")),
            ("cancelled", tr.t("sessions-view-cancelled")),
        ],
        filters: vec![
            ("from", tr.t("sessions-filter-from")),
            ("from_to", tr.t("sessions-filter-to")),
            ("group", tr.t("ui-col-group")),
            ("teacher", tr.t("ui-col-teacher")),
            ("room", tr.t("ui-col-room")),
            ("status", tr.t("ui-col-status")),
        ],
        columns: columns(tr),
        search_label: Some(tr.t("sessions-search-label")),
        empty: tr.t("sessions-empty"),
    }
}

/// Where a list's rows link to.
pub(crate) struct Links<'a> {
    /// `/s/{slug}/{role}`.
    pub root: &'a str,
    /// The list's own address, the return of every page a row opens.
    pub here: &'a str,
}

/// The register of this session is late and somebody can be reminded.
fn remindable(view: &SessionView, register: Option<RegisterInfo>) -> bool {
    register.is_some_and(|i| i.overdue) && view.status != "cancelled" && view.teacher_id.is_some()
}

/// One session as a list item. `replies` is the group request of a cancelled session (038 FR-022).
pub(crate) fn item(
    view: &SessionView,
    tr: Translator,
    fmt: &SchoolFormat,
    links: &Links<'_>,
    register: Option<RegisterInfo>,
    now_local: chrono::NaiveDateTime,
    replies: Option<&(String, String)>,
) -> Item {
    let Links { root, here } = *links;
    let r = schedule::office_row(view, tr, fmt, root, here, register, now_local);
    let cancelled = view.status == "cancelled";
    let late = register.is_some_and(|i| i.overdue) && !cancelled;
    let teacher = if r.teacher.is_empty() {
        if r.needs.is_empty() {
            tr.t("ui-empty-cell")
        } else {
            r.needs.clone()
        }
    } else {
        r.teacher.clone()
    };
    let mut teacher_cell = Cell::plain(teacher.clone());
    if let Some(id) = view.teacher_id {
        teacher_cell.href = format!("{root}/office/staff/{id}/timetable?week={}", view.date);
    }
    let mut room_cell = Cell::plain(if r.room.is_empty() {
        tr.t("ui-empty-cell")
    } else {
        r.room.clone()
    });
    if let Some(id) = view.room_id {
        room_cell.href = format!("{root}/office/rooms/{id}?week={}", view.date);
    }
    let change = if r.chip_label.is_empty() {
        Cell::default()
    } else {
        Cell::chip(r.chip_kind, r.chip_label.clone())
    };
    let started = view.date.and_time(view.start) <= now_local;
    let status = match schedule::register_cell(register.filter(|_| !cancelled), started, tr) {
        (_, label) if label.is_empty() => Cell::default(),
        (kind, label) => Cell::chip(kind, label),
    };
    let mut items = vec![Action::link(
        "calendar-days",
        tr.t("sessions-action-group-week"),
        r.group_href.clone(),
    )];
    // 027 FR-008: a late register can be asked for from its row; the answer is a toast.
    if let Some(info) = register.filter(|_| remindable(view, register)) {
        items.push(Action {
            label: tr.t("home-remind"),
            icon: "bell".into(),
            post: format!("{root}/sessions/{}/register/remind", info.session_id),
            hx: true,
            ..Action::default()
        });
    }
    if r.editable && !r.change_href.is_empty() {
        items.push(Action::link(
            "pencil",
            tr.t("changes-change-session"),
            r.change_href.clone(),
        ));
    }
    match replies {
        Some((label, href)) => {
            items.push(Action::link("message-circle", label.clone(), href.clone()))
        }
        None if !r.call_href.is_empty() => items.push(Action::link(
            "phone",
            tr.t("session-cancel-call"),
            r.call_href.clone(),
        )),
        None => {}
    }
    if !r.cancel_href.is_empty() {
        let mut cancel = Action::link("x", tr.t("session-cancel-action"), r.cancel_href.clone());
        cancel.danger = true;
        items.push(cancel);
    }
    let mut views = vec!["all"];
    if late {
        views.push("late");
    }
    if !cancelled && !r.needs.is_empty() {
        views.push("noteacher");
    }
    if cancelled {
        views.push("cancelled");
    }
    let mut filters = vec![];
    if let Some(id) = view.teacher_id {
        filters.push(("teacher", id.to_string(), r.teacher.clone()));
    }
    if let Some(id) = view.room_id {
        filters.push(("room", id.to_string(), r.room.clone()));
    }
    Item {
        id: view.id,
        views,
        filters,
        search: format!("{} {} {}", r.group, r.teacher, r.room),
        sort: vec![
            ("group", r.group.clone()),
            ("time", format!("{} {}", view.date, view.start)),
            ("teacher", r.teacher.clone()),
        ],
        row: Row {
            name: format!("{} {}", r.group, r.time),
            anchor: format!("row-{}", view.id),
            href: r.open_href.clone(),
            cells: vec![
                Cell::plain(r.group.clone()),
                Cell::ltr_text(r.time.clone()),
                teacher_cell,
                room_cell,
                change,
                status,
            ],
            second: [teacher.as_str(), r.time.as_str(), r.room.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            day: Some((
                fmt.session_day(view.date),
                String::new(),
            )),
            actions: RowActions {
                button: None,
                items,
            },
            testid: "session-row".into(),
            data_state: view.status.clone(),
            ..Row::default()
        },
        ..Item::default()
    }
}

/// One row of the API's list: the session as every other schedule answer has it, plus the words the row
/// shows and what may be done with it.
pub(crate) fn json(item: &Item, view: &SessionView, tr: Translator, register: Option<RegisterInfo>) -> serde_json::Value {
    let chip = |at: usize| {
        item.row
            .cells
            .get(at)
            .map(|c| (c.chip_kind.as_str(), c.chip_label.as_str()))
            .unwrap_or_default()
    };
    let (register_kind, register_label) = chip(5);
    let (change_kind, change_label) = chip(4);
    serde_json::json!({
        "session": schedule::session_json(view, tr),
        "title": view.group_label,
        "second": item.row.second,
        "register_kind": register_kind,
        "register_label": register_label,
        "change_kind": change_kind,
        "change_label": change_label,
        "cancellable": view.editable && view.status != "cancelled",
        "remindable": remindable(view, register),
        // The session to remind for: in daily mode the register belongs to the group's first lesson.
        "register_session_id": register.map(|i| i.session_id),
    })
}
