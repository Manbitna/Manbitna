//! The week's sheets as one PDF, for the web and the API alike.

use askama::Template;
use chrono::NaiveDate;
use db::context::Request;
use db::paper::{self, Filter};
use domain::paper::{Event, Kind, rows_per_page};
use i18n::Translator;
use uuid::Uuid;

use super::{Planned, code, plan_attendance, recitation, sheet_for, week_of};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Problem, ProblemCode, uuid_v7};
use crate::pdf::{self, Head};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::web::progress::passage_text;
use crate::web::attendance_ui::now_utc;

/// One document (research R4): what renders inside the browser's own limits.
const MAX_PAGES: usize = 30;

/// One printed row: the pupil's number and name; empty rows are left for late arrivals. The last
/// three are a recitation sheet's: blank where the pupil has no unit or nothing is owed.
#[derive(Default)]
struct FormPage {
    slip: bool,
    teacher: String,
    qr: String,
}

/// The unnumbered forms of a teacher (061 US6): behaviour slips, and requests to the office.
#[derive(Clone, Copy, Debug, Default)]
pub struct Forms {
    pub slips: bool,
    pub requests: bool,
}

#[derive(Default)]
struct PupilRow {
    number: String,
    name: String,
    owed: String,
    new: String,
    review: String,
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

/// What would be printed: every chosen paper teacher's plans, and the memorisation sheets of the
/// groups named. No teacher named means all of them.
async fn plans(req: &Request<'_>, config: &Config, day: NaiveDate, wanted: &[Uuid], memorise: &[Uuid]) -> db::Result<Vec<(paper::Teacher, Planned)>> {
    let week = week_of(day);
    let mut out = Vec::new();
    for teacher in paper::teachers(&req.tx, req.actor.school.today).await? {
        if teacher.on_paper && (wanted.is_empty() || wanted.contains(&teacher.staff_id)) {
            let mut mine = plan_attendance(req, teacher.staff_id, week, now_utc(config)).await?;
            if !memorise.is_empty() {
                mine.extend(recitation::plan(req, teacher.staff_id, week, memorise, now_utc(config)).await?);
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

pub async fn count(req: &Request<'_>, config: &Config, day: NaiveDate, wanted: &[Uuid], memorise: &[Uuid], forms: Forms) -> db::Result<usize> {
    let teachers = paper::teachers(&req.tx, req.actor.school.today).await?;
    let formed = teachers.iter().filter(|t| if wanted.is_empty() { t.on_paper } else { wanted.contains(&t.staff_id) }).count();
    let sheets: usize = plans(req, config, day, wanted, memorise).await?.iter().map(|(_, p)| pages_of(p)).sum();
    Ok(sheets + formed * (usize::from(forms.slips) + usize::from(forms.requests)))
}

/// Makes the sheets and renders them; the request is committed only when the document exists.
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
    let planned = plans(&req, config, day, wanted, memorise).await.map_err(|e| auth.internal(e))?;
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
    let mut pages = Vec::new();
    let mut printed = Vec::new();
    for (teacher, planned) in &planned {
        let (id, number) = sheet_for(&req, planned, week, &existing, uuid_v7((config.now_ms)())).await.map_err(|e| auth.internal(e))?;
        printed.push((id, number));
        let total = pages_of(planned);
        let per_page = rows_per_page(planned.kind);
        for index in 0..total {
            let mut rows: Vec<PupilRow> = planned
                .students
                .iter()
                .enumerate()
                .skip(index * per_page)
                .take(per_page)
                .map(|(i, s)| {
                    let shown = recitation::printed_in(&planned.rows, s.student_id);
                    PupilRow {
                        number: fmt.digits(&(i + 1).to_string()),
                        name: s.name.clone(),
                        owed: shown.owed.map_or_else(String::new, |(_, n)| fmt.digits(&n.to_string())),
                        new: shown.new.map_or_else(String::new, |p| passage_text(tr, &fmt, p)),
                        review: shown.review.map_or_else(String::new, |p| passage_text(tr, &fmt, p)),
                    }
                })
                .collect();
            rows.extend((rows.len()..per_page).map(|_| PupilRow::default()));
            let (kind, title, how) = match planned.kind {
                Kind::Recitation => ("recitation", "paper-sheet-recitation", "paper-how-recitation"),
                Kind::Start => ("start", "paper-sheet-start", "paper-how-start"),
                _ => ("attendance", "paper-sheet-attendance", "paper-how-attendance"),
            };
            let target = code::Target::Sheet { id, layout: domain::paper::LAYOUT, page: u8::try_from(index + 1).unwrap_or(u8::MAX) };
            pages.push(SheetPage {
                kind,
                title: tr.t(title),
                how: tr.t(how),
                number: format!("{number:04}"),
                teacher: teacher.name.clone(),
                group: planned.sessions.first().map(|s| s.group_label.clone()).unwrap_or_default(),
                dates: format!("{} – {}", fmt.date(week.0), fmt.date(week.1)),
                page: if total > 1 { fmt.digits(&format!("{} / {total}", index + 1)) } else { String::new() },
                qr: qr_image(&code::link(&origin, secret, req.actor.school_id, target)).map_err(|e| auth.internal(e))?,
                days: planned.sessions.iter().map(|s| (fmt.date(s.date), fmt.digits(&s.start.format("%H:%M").to_string()))).collect(),
                rows,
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
