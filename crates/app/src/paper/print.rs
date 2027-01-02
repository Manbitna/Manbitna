//! The week's sheets as one PDF, for the web and the API alike.

use askama::Template;
use chrono::NaiveDate;
use db::context::Request;
use db::paper::{self, Filter};
use domain::paper::{Event, Kind, rows_per_page};
use i18n::Translator;
use uuid::Uuid;

use super::{Planned, code, extras, plan_attendance, recitation, sheet_for, week_of};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Problem, ProblemCode, uuid_v7};
use crate::pdf::{self, Head};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::web::progress::passage_text;
use crate::web::attendance_ui::now_utc;

/// One document (research R4): what renders inside the browser's own limits.
pub(crate) const MAX_PAGES: usize = 30;

/// One printed row: the pupil's number and name; empty rows are left for late arrivals. The last
/// three are a recitation sheet's: blank where the pupil has no unit or nothing is owed.
#[derive(Default)]
struct FormPage {
    slip: bool,
    teacher: String,
    qr: String,
}

/// The unnumbered forms and optional extra sheets of a teacher (061 US5, US6).
#[derive(Clone, Debug, Default)]
pub struct Forms {
    pub slips: bool,
    pub requests: bool,
    pub exercises: Vec<Uuid>,
    pub term: Vec<Uuid>,
    pub availability: bool,
}

#[derive(Default)]
struct PupilRow {
    number: String,
    name: String,
    owed: String,
    new: String,
    review: String,
    /// Handed-in flags matching `SheetPage.exercises` (already received = true).
    handed_in: Vec<bool>,
}

struct SheetPage {
    kind: &'static str,
    title: String,
    how: String,
    number: String,
    teacher: String,
    group: String,
    dates: String,
    page: String,
    qr: String,
    days: Vec<(String, String)>,
    rows: Vec<PupilRow>,
    /// Exercise column headers (up to 5 titles) for `exercises` sheets.
    exercises: Vec<String>,
    /// Nine labels for `term` sheets.
    labels: Vec<String>,
    /// Weekday names for `availability` sheets.
    avail_days: Vec<String>,
    /// Hour labels (`08`..`19`) for `availability` sheets.
    avail_hours: Vec<String>,
}

#[derive(Template)]
#[template(path = "print/attendance.html")]
struct AttendanceDocument {
    head: Head,
    tr: Translator,
    pages: Vec<SheetPage>,
    forms: Vec<FormPage>,
    /// The seven learning units, as a start sheet names its columns.
    units: Vec<String>,
}

/// The square code as an inline image.
fn qr_image(link: &str) -> Result<String, qrcodegen::DataTooLong> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use std::fmt::Write as _;
    let qr = crate::check_in::card_qr(link)?;
    let side = qr.size() + 8;
    let mut svg = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {side} {side}' shape-rendering='crispEdges'><rect width='100%' height='100%' fill='white'/><path d='");
    for y in 0..qr.size() {
        for x in 0..qr.size() {
            if qr.get_module(x, y) {
                let _ = write!(svg, "M{} {}h1v1h-1z", x + 4, y + 4);
            }
        }
    }
    svg.push_str("'/></svg>");
    Ok(format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg)))
}

/// What would be printed: every chosen paper teacher's plans, and the optional sheets of the
/// groups named. No teacher named means all of them.
async fn plans(
    req: &Request<'_>,
    config: &Config,
    day: NaiveDate,
    wanted: &[Uuid],
    memorise: &[Uuid],
    forms: &Forms,
) -> db::Result<Vec<(paper::Teacher, Planned)>> {
    let week = week_of(day);
    let mut out = Vec::new();
    for teacher in paper::teachers(&req.tx, req.actor.school.today).await? {
        if if wanted.is_empty() { teacher.on_paper } else { wanted.contains(&teacher.staff_id) } {
            let mut mine = plan_attendance(req, teacher.staff_id, week, now_utc(config)).await?;
            if !memorise.is_empty() {
                mine.extend(recitation::plan(req, teacher.staff_id, week, memorise, now_utc(config)).await?);
            }
            if !forms.exercises.is_empty() {
                mine.extend(extras::plan_exercises(req, teacher.staff_id, week, &forms.exercises).await?);
            }
            if !forms.term.is_empty() {
                mine.extend(extras::plan_term(req, teacher.staff_id, week, &forms.term).await?);
            }
            if forms.availability {
                mine.push(extras::plan_availability(req, teacher.staff_id, week).await?);
            }
            for planned in mine {
                out.push((teacher.clone(), planned));
            }
        }
    }
    Ok(out)
}

fn pages_of(planned: &Planned) -> usize {
    planned.students.len().max(1).div_ceil(rows_per_page(planned.kind))
}

pub async fn count(req: &Request<'_>, config: &Config, day: NaiveDate, wanted: &[Uuid], memorise: &[Uuid], forms: &Forms) -> db::Result<usize> {
    Ok(preview(req, config, day, wanted, memorise, forms).await?.0)
}

/// What a print would hold without making it: the pages, and the chosen teachers who get no numbered sheet.
pub async fn preview(req: &Request<'_>, config: &Config, day: NaiveDate, wanted: &[Uuid], memorise: &[Uuid], forms: &Forms) -> db::Result<(usize, Vec<String>)> {
    let teachers = paper::teachers(&req.tx, req.actor.school.today).await?;
    let formed: Vec<_> = teachers.iter().filter(|t| if wanted.is_empty() { t.on_paper } else { wanted.contains(&t.staff_id) }).collect();
    let planned = plans(req, config, day, wanted, memorise, forms).await?;
    let sheets: usize = planned.iter().map(|(_, p)| pages_of(p)).sum();
    let left_out = formed.iter().filter(|t| !planned.iter().any(|(p, _)| p.staff_id == t.staff_id)).map(|t| t.name.clone()).collect();
    Ok((sheets + formed.len() * (usize::from(forms.slips) + usize::from(forms.requests)), left_out))
}

/// Makes the sheets and renders them; the request is committed only when the document exists.
#[allow(clippy::too_many_arguments)]
pub async fn week(
    auth: &Auth,
    req: Request<'_>,
    config: &Config,
    services: &Services,
    day: NaiveDate,
    wanted: &[Uuid],
    memorise: &[Uuid],
    forms: Forms,
) -> Result<Vec<u8>, Problem> {
    let week = week_of(day);
    let secret = &services.settings.check_in_secret;
    let planned = plans(&req, config, day, wanted, memorise, &forms).await.map_err(|e| auth.internal(e))?;
    let total: usize = planned.iter().map(|(_, p)| pages_of(p)).sum();
    let teachers = paper::teachers(&req.tx, req.actor.school.today).await.map_err(|e| auth.internal(e))?;
    let formed: Vec<&paper::Teacher> = teachers.iter().filter(|t| if wanted.is_empty() { t.on_paper } else { wanted.contains(&t.staff_id) }).collect();
    let form_pages = formed.len() * (usize::from(forms.slips) + usize::from(forms.requests));
    let total = total + form_pages;
    if secret.is_empty() || total == 0 || total > MAX_PAGES {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    pdf::mark(&req).await.map_err(|e| auth.internal(e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let origin = services.settings.app_origin.for_school(&req.actor.school.slug);
    let existing = paper::sheets(&req.tx, Filter { starts_on: Some(week.0), ..Filter::default() }).await.map_err(|e| auth.internal(e))?;
    let avail_days: Vec<String> = extras::AVAIL_DAYS.iter().map(|d| tr.t(&format!("weekday-{d}"))).collect();
    let avail_hours: Vec<String> = extras::AVAIL_HOURS.map(|h| fmt.digits(&format!("{h:02}"))).collect();
    let mut pages = Vec::new();
    let mut printed = Vec::new();
    for (teacher, planned) in &planned {
        let (id, number) = sheet_for(&req, planned, week, &existing, uuid_v7((config.now_ms)())).await.map_err(|e| auth.internal(e))?;
        printed.push((id, number));
        let total = pages_of(planned);
        let per_page = rows_per_page(planned.kind);
        let mut exercise_titles = Vec::new();
        let mut received_set = std::collections::HashSet::new();
        let mut ex_ids = Vec::new();
        if planned.kind == Kind::Exercises
            && let Some(group) = planned.group_id
        {
            let group_ex = db::progress::exercises(&req.tx, group).await.map_err(|e| auth.internal(e))?;
            ex_ids = planned
                .extra
                .get("exercises")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                .collect();
            for eid in &ex_ids {
                exercise_titles.push(group_ex.iter().find(|e| e.root_id == *eid).map_or_else(String::new, |e| e.title.clone()));
            }
            for pair in db::progress::received_of(&req.tx, &ex_ids).await.map_err(|e| auth.internal(e))? {
                received_set.insert(pair);
            }
        }
        let mut labels = Vec::new();
        if planned.kind == Kind::Term {
            labels = planned
                .extra
                .get("labels")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
        }
        let padded_ex_count = if planned.kind == Kind::Exercises { extras::MAX_PRINTED_EXERCISES } else { 0 };
        while exercise_titles.len() < padded_ex_count {
            exercise_titles.push(String::new());
        }
        for index in 0..total {
            let mut rows: Vec<PupilRow> = planned
                .students
                .iter()
                .enumerate()
                .skip(index * per_page)
                .take(per_page)
                .map(|(i, s)| {
                    let shown = recitation::printed_in(&planned.rows, s.student_id);
                    let mut handed_in: Vec<bool> = ex_ids.iter().map(|eid| received_set.contains(&(*eid, s.student_id))).collect();
                    while handed_in.len() < padded_ex_count {
                        handed_in.push(false);
                    }
                    PupilRow {
                        number: fmt.digits(&(i + 1).to_string()),
                        name: s.name.clone(),
                        owed: shown.owed.map_or_else(String::new, |(_, n)| fmt.digits(&n.to_string())),
                        new: shown.new.map_or_else(String::new, |p| passage_text(tr, &fmt, p)),
                        review: shown.review.map_or_else(String::new, |p| passage_text(tr, &fmt, p)),
                        handed_in,
                    }
                })
                .collect();
            if planned.kind != Kind::Availability {
                rows.extend((rows.len()..per_page).map(|_| PupilRow {
                    handed_in: vec![false; padded_ex_count],
                    ..PupilRow::default()
                }));
            }
            let (kind, title, how) = match planned.kind {
                Kind::Recitation => ("recitation", "paper-sheet-recitation", "paper-how-recitation"),
                Kind::Start => ("start", "paper-sheet-start", "paper-how-start"),
                Kind::Exercises => ("exercises", "paper-sheet-exercises", "paper-how-exercises"),
                Kind::Term => ("term", "paper-sheet-term", "paper-how-term"),
                Kind::Availability => ("availability", "paper-sheet-availability", "paper-how-availability"),
                Kind::Attendance => ("attendance", "paper-sheet-attendance", "paper-how-attendance"),
            };
            let target = code::Target::Sheet { id, layout: domain::paper::LAYOUT, page: u8::try_from(index + 1).unwrap_or(u8::MAX) };
            pages.push(SheetPage {
                kind,
                title: tr.t(title),
                how: tr.t(how),
                number: format!("{number:04}"),
                teacher: teacher.name.clone(),
                group: planned.group_label.clone(),
                dates: format!("{} – {}", fmt.date(week.0), fmt.date(week.1)),
                page: if total > 1 { fmt.digits(&format!("{} / {total}", index + 1)) } else { String::new() },
                qr: qr_image(&code::link(&origin, secret, req.actor.school_id, target)).map_err(|e| auth.internal(e))?,
                days: planned.sessions.iter().map(|s| (fmt.date(s.date), fmt.digits(&s.start.format("%H:%M").to_string()))).collect(),
                rows,
                exercises: exercise_titles.clone(),
                labels: labels.clone(),
                avail_days: avail_days.clone(),
                avail_hours: avail_hours.clone(),
            });
        }
    }
    let mut extra = Vec::new();
    for teacher in formed {
        for (wanted, slip, form) in [(forms.slips, true, 1), (forms.requests, false, 2)] {
            if wanted {
                let target = code::Target::Form { staff: teacher.staff_id, form };
                let qr = qr_image(&code::link(&origin, secret, req.actor.school_id, target)).map_err(|e| auth.internal(e))?;
                extra.push(FormPage { slip, teacher: teacher.name.clone(), qr });
            }
        }
    }
    let units = domain::progress::Unit::ALL.map(|u| tr.t(&format!("progress-unit-choice-{}", u.as_str()))).to_vec();
    let document = AttendanceDocument { head: pdf::head(&req, services).await, tr, pages, forms: extra, units };
    let html = document.render().map_err(|e| auth.internal(e))?;
    let bytes = match pdf::render(&req, services, &html).await {
        Ok(bytes) => bytes,
        Err(error) => {
            // No sheet is made for a document that does not exist.
            pdf::undo(&req).await.map_err(|e| auth.internal(e))?;
            return Err(pdf::refuse(auth, req, error).await);
        }
    };
    let events: Vec<_> = printed.iter().map(|(id, _)| (uuid_v7((config.now_ms)()), *id, Event::Printed)).collect();
    paper::record(&req, &events).await.map_err(|e| auth.internal(e))?;
    for (id, number) in &printed {
        paper::audit_sheet(&req, paper::actions::PRINTED, *id, *number).await.map_err(|e| auth.internal(e))?;
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn layout_v1_contract_matches_assets_and_print_template() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let contract = std::fs::read(root.join("specs/060-sheet-photo-reading/contracts/layout_v1.json")).expect("layout_v1.json contract");
        let android = std::fs::read(root.join("android/app/src/main/assets/layout_v1.json")).expect("android layout_v1.json");
        let ios = std::fs::read(root.join("ios/Manbitna/Resources/layout_v1.json")).expect("ios layout_v1.json");
        let web = std::fs::read(root.join("static/data/layout_v1.json")).expect("web layout_v1.json");
        assert_eq!(contract, android, "android layout_v1.json must match contract verbatim");
        assert_eq!(contract, ios, "ios layout_v1.json must match contract verbatim");
        assert_eq!(contract, web, "web layout_v1.json must match contract verbatim");

        let json: serde_json::Value = serde_json::from_slice(&contract).expect("valid layout_v1.json");
        assert_eq!(json["version"].as_u64(), Some(u64::from(domain::paper::LAYOUT)));
        assert_eq!(json["corner_marks"]["size_mm"].as_f64(), Some(5.0));
        assert_eq!(json["corner_marks"]["inset_mm"].as_f64(), Some(5.0));

        let att = &json["sheets"]["attendance"];
        assert_eq!(att["page_width_mm"].as_f64(), Some(210.0));
        assert_eq!(att["page_height_mm"].as_f64(), Some(297.0));
        let table = &att["table"];
        assert_eq!(table["top_mm"].as_f64(), Some(64.0));
        assert_eq!(table["width_mm"].as_f64(), Some(184.0));
        assert_eq!(table["header_height_mm"].as_f64(), Some(18.0));
        assert_eq!(table["row_height_mm"].as_f64(), Some(9.2));
        assert_eq!(table["rows_per_page"].as_u64(), Some(rows_per_page(Kind::Attendance) as u64));
        assert_eq!(table["fixed_columns_from_right_mm"]["number"].as_f64(), Some(8.0));
        assert_eq!(table["fixed_columns_from_right_mm"]["name"].as_f64(), Some(42.0));
        assert_eq!(table["circle_diameter_mm"].as_f64(), Some(6.0));

        let template = std::fs::read_to_string(root.join("crates/app/templates/print/attendance.html")).expect("attendance.html");
        for needle in [
            "size:A4;margin:0",
            ".g th,.g td{line-height:1.2}",
            "width:210mm;height:297mm",
            "width:5mm;height:5mm;background:#000",
            "top:5mm;left:5mm",
            "top:64mm;left:13mm;width:184mm;table-layout:fixed",
            "thead{height:18mm}",
            "tbody td{height:9.2mm;padding:0}",
            ".n{width:8mm}",
            ".nm{width:42mm",
            "width:6mm;height:6mm",
            ".land .g.rec{position:absolute;top:60mm;left:13mm;width:271mm;table-layout:fixed}",
            ".land .g.rec tbody td{height:9.6mm;padding:0}",
            ".land .g.st{position:absolute;top:60mm;left:13mm;width:271mm;table-layout:fixed}",
            ".land .g.st tbody td{height:6mm;padding:0}",
            ".land .g.st .o{width:5.2mm;height:5.2mm}",
            ".land .g.ex{position:absolute;top:60mm;left:13mm;width:271mm;table-layout:fixed}",
            ".land .g.ex thead{height:18mm}.land .g.ex tbody td{height:8.5mm;padding:0}",
            ".ex-new{position:absolute;top:183mm;left:13mm;width:271mm",
            ".g.tm{position:absolute;top:64mm;left:13mm;width:184mm;table-layout:fixed}",
            ".g.tm thead{height:24mm}.g.tm th{font-size:8pt;padding:.4mm .6mm}.g.tm tbody td{height:28mm;padding:0}",
            ".g.av{position:absolute;top:64mm;left:13mm;width:184mm;table-layout:fixed}",
            ".g.av thead{height:16mm}.g.av th{font-size:9pt}.g.av tbody td{height:16mm;padding:0}",
        ] {
            assert!(template.contains(needle), "attendance.html missing locked layout rule: {needle}");
        }

        for (key, pw, ph, top, width, header_h, row_h, rows_pp, circle_d, cols) in [
            ("recitation", 297.0, 210.0, 60.0, 271.0, 18.0, 9.6, 12u64, 6.0, 17usize),
            ("start", 297.0, 210.0, 60.0, 271.0, 18.0, 6.0, 20u64, 5.2, 12usize),
            ("exercises", 297.0, 210.0, 60.0, 271.0, 18.0, 8.5, 12u64, 6.0, 7usize),
            ("term", 210.0, 297.0, 64.0, 184.0, 24.0, 28.0, 6u64, 5.6, 14usize),
            ("availability", 210.0, 297.0, 64.0, 184.0, 16.0, 16.0, 7u64, 6.0, 13usize),
        ] {
            let s = &json["sheets"][key];
            assert_eq!(s["page_width_mm"].as_f64(), Some(pw), "{key} page_width_mm");
            assert_eq!(s["page_height_mm"].as_f64(), Some(ph), "{key} page_height_mm");
            let t = &s["table"];
            assert_eq!(t["top_mm"].as_f64(), Some(top), "{key} top_mm");
            assert_eq!(t["width_mm"].as_f64(), Some(width), "{key} width_mm");
            assert_eq!(t["header_height_mm"].as_f64(), Some(header_h), "{key} header_height_mm");
            assert_eq!(t["row_height_mm"].as_f64(), Some(row_h), "{key} row_height_mm");
            assert_eq!(t["rows_per_page"].as_u64(), Some(rows_pp), "{key} rows_per_page");
            assert_eq!(t["circle_diameter_mm"].as_f64(), Some(circle_d), "{key} circle_diameter_mm");
            let arr = t["columns_rtl"].as_array().expect("columns_rtl");
            assert_eq!(arr.len(), cols, "{key} columns_rtl len");
            let sum: f64 = arr.iter().map(|c| c["width_mm"].as_f64().unwrap()).sum();
            assert!((sum - width).abs() < 1e-6, "{key} column widths sum {sum}");
        }
    }
}
