//! Spotlight on the web (044; it replaces the 012 global search page). `GET /s/{slug}/{role}/search`
//! is a page that works without JavaScript; with the `x-fragment` header it answers the results alone,
//! which `static/js/spotlight.js` shows in the palette. Matching, ranking and access are
//! [`crate::spotlight`]'s.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Action;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::forms::url_encode;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, may, translator_for_actor};
use crate::school_host::school_path;
use crate::spotlight::{Params, Part, Row};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/search", get(search))
}

pub struct Item {
    pub row: Row,
    /// Heading drawn above the row, empty for none.
    pub heading: String,
    pub href: String,
    /// The record's tasks, empty when there are none to browse.
    pub browse: String,
    /// An action on the best hit, drawn under it on phones (FR-011).
    pub quick: bool,
}

pub struct Link {
    pub label: String,
    pub href: String,
}

/// A replacement query the palette puts in the field (FR-009): no client reads the typed value.
pub struct Fill {
    pub label: String,
    pub q: String,
    pub href: String,
}

/// A recognised value as a chip: removing it, or one of its choices, starts a new search.
pub struct PartChip {
    pub kind: &'static str,
    /// What the value is («التاريخ»), for screen readers.
    pub kind_label: String,
    pub label: String,
    pub problem: Option<String>,
    pub remove: Fill,
    pub choices: Vec<Fill>,
}

pub struct Results {
    pub items: Vec<Item>,
    pub parts: Vec<PartChip>,
    /// RFC 3339; past it the palette asks again instead of opening a row (FR-013). Empty for none.
    pub valid_until: String,
    /// «عرض الكل», empty when nothing is collapsed.
    pub all_href: String,
    pub count_label: String,
    pub empty: bool,
    /// A part has a problem: its message replaces the no-match state.
    pub blocked: bool,
    pub suggestion: Option<Link>,
    /// The full directories with the same query.
    pub directories: Vec<Link>,
    /// Before typing: phones draw the first four entries as tiles.
    pub idle: bool,
    /// Where «رجوع» goes, empty on the first step.
    pub back_href: String,
}

#[derive(Template)]
#[template(path = "search/page.html")]
struct SearchPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    q: String,
    r: Results,
    no_actions: Vec<crate::ui::HeaderAction>,
}

#[derive(Template)]
#[template(path = "search/_results.html")]
struct SearchResults {
    tr: Translator,
    r: Results,
}

async fn search(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut params = Params::read(&query);
    // Every role of the person in this school (FR-023): a row's link names its role, which switches to it.
    params.all_roles = true;
    // The web knows every page of the menu (051).
    params.places = true;
    params.write = true;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    let tr = translator_for_actor(&actor);
    let hash = auth.token.hash();
    let now = crate::web::attendance_ui::now_utc(&config);
    let fragment = headers.contains_key("x-fragment");
    let memberships = if fragment { Vec::new() } else { db::context::my_memberships(&req.tx, &hash).await.map_err(|e| auth.internal(e))? };
    let pending = crate::spotlight::run_roles(req, &hash, &params, now).await.map_err(|e| auth.internal(e))?;
    let answer = pending.finish(&mut conn, &hash, &params, now).await.map_err(|e| auth.internal(e))?;
    let answer = answer.ok_or_else(|| auth.problem(crate::http::ProblemCode::NotFound))?;

    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let base = format!("{root}/search");
    let q = params.q.clone();
    let collapsed = !params.all && params.task.is_none() && params.record.is_none() && answer.total > answer.rows.len();
    let count = answer.rows.len();
    let best = answer.rows.first().filter(|r| r.best && r.kind_of_row == "record").and_then(|r| r.subject.clone());
    let mut quick_left = 3;
    let items = answer
        .rows
        .into_iter()
        .enumerate()
        .map(|(n, row)| {
            let heading = match n {
                0 if row.best => tr.t("spotlight-best"),
                0 if q.is_empty() && params.task.is_none() && params.record.is_none() => tr.t("spotlight-suggested"),
                1 if !q.is_empty() && params.task.is_none() && params.record.is_none() => tr.t("spotlight-more"),
                _ => String::new(),
            };
            // A step of another role's row stays under that role.
            let acting = row.membership_id.map(|m| format!("&as={m}")).unwrap_or_default();
            let href = match (&row.target, &row.task) {
                (Some(t), _) => t.web_path.clone(),
                (None, Some(task)) => format!("{base}?task={}{acting}", url_encode(task)),
                (None, None) => base.clone(),
            };
            let browse = row.record.as_ref().map(|r| format!("{base}?record={r}{acting}")).unwrap_or_default();
            let quick = n > 0 && quick_left > 0 && row.kind_of_row == "task" && best.is_some() && row.subject == best;
            quick_left -= usize::from(quick);
            Item { row, heading, href, browse, quick }
        })
        .collect();
    let directories = if q.is_empty() {
        Vec::new()
    } else {
        [
            (may(&actor, Action::ListStudents) && actor.role != domain::Role::Teacher, "students-directory-title", "students"),
            (may(&actor, Action::SearchGuardians), "search-guardians", "guardians"),
            (may(&actor, Action::ViewStaffDirectory), "teachers-directory-title", "office/staff"),
        ]
        .into_iter()
        .filter(|(allowed, _, _)| *allowed)
        .map(|(_, label, path)| Link { label: tr.t(label), href: format!("{root}/{path}?q={}", url_encode(&q)) })
        .collect()
    };
    let parts = chips(answer.parts, &base, tr);
    // A value that cannot be used withholds the rows; its problem is what the status line reads out.
    let problems: Vec<&str> = parts.iter().filter_map(|p| p.problem.as_deref()).collect();
    let count_label = format!("{} {}", tr.t("spotlight-count"), arabic::digits::localise_digits(&count.to_string(), tr.digits));
    let r = Results {
        items,
        valid_until: answer.valid_until.map(|t| t.to_rfc3339()).unwrap_or_default(),
        all_href: if collapsed { format!("{base}?all=true&q={}", url_encode(&q)) } else { String::new() },
        count_label: if problems.is_empty() { count_label } else { problems.join(" ") },
        empty: count == 0,
        blocked: !problems.is_empty(),
        parts,
        suggestion: answer.suggestion.map(|s| Link { href: format!("{base}?q={}", url_encode(&s)), label: s }),
        directories,
        idle: q.is_empty() && params.task.is_none() && params.record.is_none(),
        back_href: if params.task.is_some() || params.record.is_some() { base.clone() } else { String::new() },
    };

    let response = if fragment {
        render(StatusCode::OK, &SearchResults { tr, r }, &HeaderMap::new())?
    } else {
        let shell = Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path);
        render(
            StatusCode::OK,
            &SearchPage { layout: layout_for_actor(&actor, tr, tr.t("spotlight-title")), tr, shell, q, r, no_actions: Vec::new() },
            &HeaderMap::new(),
        )?
    };
    Ok(no_store(response))
}

/// The answer's parts as chips; every link is a whole query on the search page (FR-009).
fn chips(parts: Vec<Part>, base: &str, tr: Translator) -> Vec<PartChip> {
    let fill = |label: String, q: String| Fill { href: format!("{base}?q={}", url_encode(&q)), label, q };
    parts
        .into_iter()
        .map(|p| PartChip {
            kind: p.kind,
            kind_label: tr.t(&format!("spotlight-part-kind-{}", p.kind)),
            remove: fill(tr.t_args("spotlight-chip-remove", &i18n::Args::new().str("label", p.label.clone())), p.without),
            choices: p.choices.into_iter().map(|c| fill(c.label, c.q)).collect(),
            label: p.label,
            problem: p.problem,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use askama::Template;
    use i18n::{Lang, Translator};

    use super::*;
    use crate::spotlight::Choice;

    fn results(parts: Vec<PartChip>, valid_until: &str) -> String {
        let tr = Translator::new(Lang::Ar, arabic::DigitSystem::Latn);
        let blocked = parts.iter().any(|p| p.problem.is_some());
        let r = Results {
            items: Vec::new(),
            parts,
            valid_until: valid_until.into(),
            all_href: String::new(),
            count_label: String::new(),
            empty: true,
            blocked,
            suggestion: None,
            directories: Vec::new(),
            idle: false,
            back_href: String::new(),
        };
        SearchResults { tr, r }.render().unwrap()
    }

    #[test]
    fn a_part_is_a_chip_that_can_be_removed_or_replaced() {
        // T026, FR-009, FR-003: the contract's "which year" part (spotlight-date-year.json), right to left.
        let tr = Translator::new(Lang::Ar, arabic::DigitSystem::Latn);
        let part = Part {
            kind: "date",
            label: "2/1".into(),
            problem: Some("أيّ سنة تقصد؟".into()),
            without: "جدول أحمد".into(),
            choices: vec![
                Choice { label: "الجمعة 2 جانفي 2026".into(), q: "جدول أحمد 2026-01-02".into() },
                Choice { label: "السبت 2 جانفي 2027".into(), q: "جدول أحمد 2027-01-02".into() },
            ],
        };
        let html = results(chips(vec![part], "/s/sidr/director/search", tr), "");
        assert!(html.contains(&format!(r#"aria-label="{}""#, tr.t("spotlight-parts"))), "{html}");
        assert!(html.contains(&format!("{}: </span><bdi>2/1</bdi>", tr.t("spotlight-part-kind-date"))), "the value isolated, its kind read out");
        assert!(html.contains(r#"data-q="جدول أحمد""#) && html.contains("search?q=%D8%AC"), "removing it searches without it");
        assert!(html.contains(&tr.t_args("spotlight-chip-remove", &i18n::Args::new().str("label", "2/1"))));
        assert!(html.contains(r#"data-q="جدول أحمد 2027-01-02""#) && html.contains("<bdi>السبت 2 جانفي 2027</bdi>"), "each choice is a query");
        assert!(html.contains(r#"class="fmsg" data-kind="error""#) && html.contains("أيّ سنة تقصد؟"), "the problem is shown");
        assert!(!html.contains(&tr.t("spotlight-none")), "the problem replaces «no results»");
        assert!(!html.contains("data-valid-until"));
    }

    #[test]
    fn a_dated_answer_carries_its_end() {
        // T026, FR-013: past `validUntil` the palette asks again instead of opening a row.
        let tr = Translator::new(Lang::Ar, arabic::DigitSystem::Latn);
        let part = Part { kind: "date", label: "الاثنين 21 ديسمبر 2026".into(), problem: None, without: "غياب مريم".into(), choices: Vec::new() };
        let html = results(chips(vec![part], "/s/sidr/teacher/search", tr), "2026-12-22T23:00:00+00:00");
        assert!(html.contains(r#"data-valid-until="2026-12-22T23:00:00+00:00""#), "{html}");
        assert!(html.contains(&format!(r#"data-stale="{}""#, tr.t("spotlight-stale"))));
        assert!(!html.contains("fmsg") && html.contains(&tr.t("spotlight-none")), "no problem, so the ordinary empty state");
    }
}
