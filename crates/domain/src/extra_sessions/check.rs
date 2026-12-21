//! The availability check, as the viewer sees it (FR-008 to FR-013; research R4).
//!
//! `app.extra_session_check` returns one row per finding with the office's words. [`view`] turns them
//! into lines for the viewer. A teacher (FR-013, FR-036) never learns who holds a taken room, which
//! session another teacher or her pupils are in: those lines lose their names, and the pupils named are
//! only the ones of the checked group, which she is assigned to (the caller refuses the check otherwise).
//! The office sees every name. The same function serves the web fragment, the save, the API and MCP, so
//! the channels cannot disagree.
//!
//! Hard blocks (FR-011): the teacher, the group or the chosen room has another session; the date is
//! outside the window or on a published holiday or closure (FR-008, FR-009). Warnings (FR-012): pupils
//! with another session, a time outside the teacher's declared availability, the weekly rest day, a day
//! the programme does not teach. With no room chosen no room check runs, and an info line says so.

use uuid::Uuid;

/// A finding as the SQL function returns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: String,
    pub severity: String,
    pub ref_id: Option<Uuid>,
    /// Group label, pupil name, exception label or room name.
    pub name: Option<String>,
    /// Teacher name of the other session, or the other group of a pupil.
    pub detail: Option<String>,
}

/// Who reads the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewer {
    /// A teacher checking for herself: redacted (FR-013).
    Teacher,
    /// The director or an administrator: every name.
    Office,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Block,
    Warn,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Block => "block",
            Severity::Warn => "warn",
            Severity::Info => "info",
        }
    }
}

/// One line of the check: a finding kind, its field, the Fluent id and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The openapi `kind` (`teacher_busy`, `room_taken`, …, `no_room`).
    pub kind: &'static str,
    pub severity: Severity,
    /// The form field the line belongs to (`date`, `time`, `room`, `teacher`, `group`).
    pub field: &'static str,
    pub key: &'static str,
    pub args: Vec<(&'static str, String)>,
    /// Names of the viewer's own pupils, for a pupil warning.
    pub pupils: Vec<String>,
}

/// The check for one viewer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// Blocks first, then warnings, then the info line.
    pub lines: Vec<Line>,
    pub free_rooms: Vec<(Uuid, String)>,
}

impl View {
    /// Whether a hard block stops the save.
    pub fn blocked(&self) -> bool {
        self.lines.iter().any(|l| l.severity == Severity::Block)
    }

    /// The kinds of the blocks, for logs and stable error answers.
    pub fn block_kinds(&self) -> Vec<&'static str> {
        self.lines.iter().filter(|l| l.severity == Severity::Block).map(|l| l.kind).collect()
    }
}

/// What the form asked, for the words of the lines.
#[derive(Clone, Debug, Default)]
pub struct Asked<'a> {
    /// The chosen room's name, `None` for «بلا غرفة».
    pub room: Option<&'a str>,
    /// The chosen teacher's name (office only).
    pub teacher: Option<&'a str>,
    pub group: &'a str,
}

/// Joins names the Arabic way («، »).
pub fn join(names: &[String]) -> String {
    names.join("، ")
}

/// The viewer's lines for `findings`.
pub fn view(findings: &[Finding], viewer: Viewer, asked: &Asked<'_>) -> View {
    let office = viewer == Viewer::Office;
    let mut out = View::default();
    let mut pupils: Vec<String> = Vec::new();
    let mut pupil_groups: Vec<String> = Vec::new();
    let mut seen_kinds: Vec<&str> = Vec::new();
    let name = |f: &Finding| f.name.clone().unwrap_or_default();
    let detail = |f: &Finding| f.detail.clone().unwrap_or_default();
    for f in findings {
        let kind = f.kind.as_str();
        if kind == "free_room" {
            if let Some(id) = f.ref_id {
                out.free_rooms.push((id, name(f)));
            }
            continue;
        }
        if kind == "pupil_overlap" {
            pupils.push(name(f));
            if let Some(g) = &f.detail
                && !pupil_groups.contains(g)
            {
                pupil_groups.push(g.clone());
            }
            continue;
        }
        // One line per kind: the first finding speaks for the others (two sessions in a taken room).
        if seen_kinds.contains(&kind) {
            continue;
        }
        seen_kinds.push(kind);
        let line = |kind, severity, field, key, args: Vec<(&'static str, String)>| Line { kind, severity, field, key, args, pupils: Vec::new() };
        let l = match kind {
            "outside_window" => line("outside_window", Severity::Block, "date", "extra-check-outside-window", vec![]),
            "holiday" => line("holiday", Severity::Block, "date", "extra-check-holiday", vec![("label", name(f))]),
            "teacher_busy" if office => line(
                "teacher_busy",
                Severity::Block,
                "teacher",
                "extra-check-teacher-busy",
                vec![("teacher", asked.teacher.map_or_else(|| detail(f), str::to_string)), ("group", name(f))],
            ),
            "teacher_busy" => line("teacher_busy", Severity::Block, "time", "extra-check-teacher-busy-self", vec![]),
            "group_busy" => line("group_busy", Severity::Block, "time", "extra-check-group-busy", vec![("group", asked.group.to_string())]),
            "room_taken" if office => line(
                "room_taken",
                Severity::Block,
                "room",
                "extra-check-room-taken",
                vec![("room", asked.room.unwrap_or_default().to_string()), ("group", name(f)), ("teacher", detail(f))],
            ),
            "room_taken" => line(
                "room_taken",
                Severity::Block,
                "room",
                "extra-check-room-taken-self",
                vec![("room", asked.room.unwrap_or_default().to_string())],
            ),
            "outside_availability" => line("outside_availability", Severity::Warn, "time", "extra-check-outside-availability", vec![]),
            "rest_day" => line("rest_day", Severity::Warn, "date", "extra-check-rest-day", vec![]),
            "programme_day_off" => line("programme_day_off", Severity::Warn, "date", "extra-check-programme-day-off", vec![]),
            // An unknown kind from a newer function is not shown rather than guessed.
            _ => continue,
        };
        out.lines.push(l);
    }
    if !pupils.is_empty() {
        let mut l = if office {
            Line {
                kind: "pupil_overlap",
                severity: Severity::Warn,
                field: "time",
                key: "extra-check-pupils",
                args: vec![("names", join(&pupils)), ("groups", join(&pupil_groups))],
                pupils: Vec::new(),
            }
        } else {
            Line {
                kind: "pupil_overlap",
                severity: Severity::Warn,
                field: "time",
                key: "extra-check-pupils-self",
                args: vec![("names", join(&pupils))],
                pupils: Vec::new(),
            }
        };
        l.pupils = pupils;
        out.lines.push(l);
    }
    if asked.room.is_none() {
        out.lines.push(Line { kind: "no_room", severity: Severity::Info, field: "room", key: "extra-check-no-room", args: vec![], pupils: Vec::new() });
    }
    out.lines.sort_by_key(|l| l.severity);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(kind: &str, severity: &str, name: Option<&str>, detail: Option<&str>) -> Finding {
        Finding {
            kind: kind.into(),
            severity: severity.into(),
            ref_id: Some(Uuid::from_u128(kind.len() as u128)),
            name: name.map(Into::into),
            detail: detail.map(Into::into),
        }
    }

    fn asked(room: Option<&'static str>) -> Asked<'static> {
        Asked { room, teacher: Some("أمينة بوزيد"), group: "الأولى أ" }
    }

    fn text(v: &View) -> String {
        v.lines.iter().flat_map(|l| l.args.iter().map(|(_, a)| a.clone()).chain(l.pupils.clone())).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn blocks_and_warnings_follow_the_finding_kind() {
        let findings = vec![
            f("rest_day", "warn", None, None),
            f("teacher_busy", "block", Some("الثانية ب"), Some("أمينة بوزيد")),
            f("group_busy", "block", Some("الأولى أ"), Some("هند راشدي")),
            f("holiday", "block", Some("عطلة الشتاء"), Some("holiday")),
            f("outside_window", "block", None, None),
            f("outside_availability", "warn", None, None),
            f("programme_day_off", "warn", None, None),
        ];
        let v = view(&findings, Viewer::Office, &asked(Some("غرفة 5")));
        assert!(v.blocked());
        let kinds: Vec<_> = v.lines.iter().map(|l| (l.kind, l.severity)).collect();
        for k in ["teacher_busy", "group_busy", "holiday", "outside_window"] {
            assert!(kinds.contains(&(k, Severity::Block)), "{k}");
        }
        for k in ["rest_day", "outside_availability", "programme_day_off"] {
            assert!(kinds.contains(&(k, Severity::Warn)), "{k}");
        }
        // Blocks come first.
        assert_eq!(v.lines[0].severity, Severity::Block);
        assert_eq!(v.lines.last().unwrap().severity, Severity::Warn);
    }

    #[test]
    fn warnings_alone_never_block() {
        let findings = vec![f("rest_day", "warn", None, None), f("pupil_overlap", "warn", Some("ياسين عثماني"), Some("حلقة القرآن"))];
        let v = view(&findings, Viewer::Teacher, &asked(None));
        assert!(!v.blocked());
        assert!(v.lines.iter().any(|l| l.kind == "no_room" && l.severity == Severity::Info));
    }

    #[test]
    fn a_teacher_never_learns_who_holds_the_room_or_where_her_pupils_are() {
        let findings = vec![
            f("room_taken", "block", Some("الثالثة أ"), Some("سعيد قدّور")),
            f("teacher_busy", "block", Some("الثانية ب"), Some("أمينة بوزيد")),
            f("pupil_overlap", "warn", Some("ياسين عثماني"), Some("حلقة القرآن")),
            f("pupil_overlap", "warn", Some("ملاك سعدي"), Some("حلقة القرآن")),
            f("free_room", "info", Some("غرفة 2"), None),
        ];
        let teacher = view(&findings, Viewer::Teacher, &asked(Some("غرفة 5")));
        let words = text(&teacher);
        for hidden in ["الثالثة أ", "سعيد قدّور", "حلقة القرآن", "الثانية ب"] {
            assert!(!words.contains(hidden), "teacher saw {hidden}: {words}");
        }
        assert!(words.contains("غرفة 5"));
        let pupils = teacher.lines.iter().find(|l| l.kind == "pupil_overlap").unwrap();
        assert_eq!(pupils.key, "extra-check-pupils-self");
        assert_eq!(pupils.pupils, vec!["ياسين عثماني".to_string(), "ملاك سعدي".into()]);
        assert_eq!(teacher.free_rooms.len(), 1);

        let office = view(&findings, Viewer::Office, &asked(Some("غرفة 5")));
        let words = text(&office);
        for shown in ["الثالثة أ", "سعيد قدّور", "حلقة القرآن"] {
            assert!(words.contains(shown), "office missed {shown}");
        }
    }

    #[test]
    fn one_line_per_kind_and_unknown_kinds_are_left_out() {
        let findings = vec![
            f("room_taken", "block", Some("أ"), None),
            f("room_taken", "block", Some("ب"), None),
            f("future_kind", "block", None, None),
        ];
        let v = view(&findings, Viewer::Office, &asked(Some("غرفة 1")));
        assert_eq!(v.lines.len(), 1);
        assert_eq!(v.block_kinds(), vec!["room_taken"]);
    }

    #[test]
    fn a_second_school_reads_the_same_lines() {
        // The rest day comes from each school's own weekend in SQL; the line is the same for any school.
        let v = view(&[f("rest_day", "warn", None, None)], Viewer::Office, &asked(Some("قاعة 1")));
        assert_eq!(v.lines[0].key, "extra-check-rest-day");
    }
}
