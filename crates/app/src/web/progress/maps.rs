//! The two Qur'an maps, the learning unit and the licences (feature 029, slice 2; FR-006, FR-014 to
//! FR-019). Both maps are server-rendered: every control is a link or a plain form, and the page keeps
//! the hizb and the passage when switching maps (FR-015). A preview (`unit`, `size`) is only a query
//! parameter and is never stored.

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State as AppState};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::{Extension, Router};
use axum::routing::{get, post};
use db::context::Request;
use db::progress::{self, Entry};
use domain::progress::{self as rules, Coverage, Evidence, Interval, Preference, Repetition, State, Totals, Unit, warsh};
use domain::{Action, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use super::periods::{Nav, Periods, repeated as repeated_text};
use super::{Subject, destinations, href, may, passage_text, student_of, subject, surah_name};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, home_path};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::Tab;
use crate::ui_forms::Choice;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

/// Which of the two maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Map {
    Memorization,
    Repetition,
}

impl Map {
    pub(super) fn path(self) -> &'static str {
        match self {
            Map::Memorization => "memorization",
            Map::Repetition => "repetition",
        }
    }
}

pub(super) fn routes() -> Router<Config> {
    let staff = "/s/{slug}/{role}/students/{student_id}/progress";
    let family = "/s/{slug}/{role}/family/progress/{student_id}";
    let mut router = Router::new()
        .route(&format!("{staff}/unit"), post(save_unit))
        .route("/s/{slug}/{role}/progress/sources", get(sources));
    for base in [staff, family] {
        let guardian = base == family;
        for map in [Map::Memorization, Map::Repetition] {
            router = router.route(
                &format!("{base}/{}", map.path()),
                get(move |auth, db, params, query| show(auth, db, params, query, guardian, map)),
            );
        }
    }
    router
}

/// What the map's address says, each value checked.
#[derive(Clone, Copy, Debug, Default)]
struct Asked {
    hizb: Option<u32>,
    /// A position inside the selected passage.
    at: Option<u32>,
    preview: Option<Preference>,
    picker: bool,
}

impl Asked {
    fn read(query: &HashMap<String, String>, stored: Preference) -> Asked {
        let number = |k: &str| query.get(k).and_then(|v| arabic::digits::fold_digits(v.trim()).parse::<u32>().ok());
        let at = number("p").filter(|p| Interval { from: *p, to: p.saturating_add(1) }.is_valid());
        let preview = number("unit").and_then(Unit::from_number).map(|unit| {
            let size = number("size").filter(|s| (1..=rules::MAX_GROUP).contains(s)).unwrap_or(stored.size);
            Preference { unit, size }
        });
        Asked {
            hizb: number("hizb").filter(|h| (1..=60).contains(h)),
            at,
            preview: preview.filter(|p| !same_display(*p, stored)),
            picker: query.contains_key("units"),
        }
    }
}

/// The group size only shows for verse groups.
fn same_display(a: Preference, b: Preference) -> bool {
    a.unit == b.unit && (a.unit != Unit::Verses || a.size == b.size)
}

/// An address of one of the maps.
struct Address<'a> {
    base: &'a str,
    preview: Option<Preference>,
    /// The chosen period, as `Periods::query`.
    period: String,
}

impl Address<'_> {
    fn to(&self, map: Map, hizb: u32, at: Option<u32>) -> String {
        let mut url = format!("{}/{}?hizb={hizb}", self.base, map.path());
        if let Some(at) = at {
            url.push_str(&format!("&p={at}"));
        }
        if let Some(p) = self.preview {
            url.push_str(&format!("&unit={}&size={}", p.unit.number(), p.size));
        }
        if !self.period.is_empty() {
            url.push('&');
            url.push_str(&self.period);
        }
        url
    }
}

pub(super) fn unit_name(tr: Translator, fmt: &SchoolFormat, p: Preference) -> String {
    let key = format!("progress-unit-{}", p.unit.as_str());
    match p.unit {
        Unit::Verses => tr.t_args(&key, &Args::new().num("count", p.size.into()).str("shown", fmt.digits(&p.size.to_string()))),
        _ => tr.t(&key),
    }
}

/// What one unit is called: «ثُمن ٣ · الحزب ٥٨».
fn unit_title(tr: Translator, fmt: &SchoolFormat, unit: Unit, passage: Interval) -> String {
    let digits = |n: u32| fmt.digits(&n.to_string());
    let named = |key: &str, n: u32, hizb: u32| tr.t_args(key, &Args::new().str("number", digits(n)).str("hizb", digits(hizb)));
    let eighth = u32::try_from(rules::eighth_of(passage.from)).unwrap_or(0);
    let hizb = eighth / 8 + 1;
    match unit {
        Unit::Surah => tr.t_args("progress-title-surah", &Args::new().str("surah", surah_name(rules::ends(passage).0.surah))),
        Unit::Verses => passage_text(tr, fmt, passage),
        Unit::Page => {
            let page = warsh::PAGE_STARTS.partition_point(|s| u32::from(*s) <= passage.from / rules::SCALE);
            tr.t_args("progress-title-page", &Args::new().str("page", digits(u32::try_from(page).unwrap_or(0))))
        }
        Unit::Eighth => named("progress-title-eighth", eighth % 8 + 1, hizb),
        Unit::Quarter => named("progress-title-quarter", eighth % 8 / 2 + 1, hizb),
        Unit::Half => named("progress-title-half", eighth % 8 / 4 + 1, hizb),
        Unit::Hizb => tr.t_args("progress-title-hizb", &Args::new().str("hizb", digits(hizb))),
    }
}

/// A shape per state, so the map never relies on colour.
fn glyph(state: State) -> &'static str {
    match state {
        State::Untouched => "○",
        State::Learning => "◔",
        State::NeedsRevision => "!",
        State::Memorized => "✓",
        State::Mastered => "★",
    }
}

fn repetition_glyph(state: Repetition) -> &'static str {
    match state {
        Repetition::Unassigned => "○",
        Repetition::Pending => "!",
        Repetition::Partial => "◔",
        Repetition::Complete => "✓",
    }
}

/// The state of a passage on the shown map: its key (colour), shape and word.
struct Mark {
    state: &'static str,
    glyph: &'static str,
    label: String,
}

fn memory_mark(tr: Translator, state: State) -> Mark {
    Mark { state: state.as_str(), glyph: glyph(state), label: tr.t(&format!("progress-state-{}", state.as_str())) }
}

fn repetition_mark(tr: Translator, state: Repetition) -> Mark {
    Mark { state: state.as_str(), glyph: repetition_glyph(state), label: tr.t(&format!("progress-repeats-{}", state.as_str())) }
}

/// One of the 30 juz on the ring.
struct Sector {
    href: String,
    path: String,
    /// Where the number and the shape sit.
    number_at: (String, String),
    glyph_at: (String, String),
    number: String,
    selected: bool,
    name: String,
    mark: Mark,
}

/// Radii of the ring in a `-158 -158 316 316` view box: at 320 px each sector is still 24 px wide.
const INNER: f64 = 100.0;
const OUTER: f64 = 156.0;

fn point(radius: f64, degrees: f64) -> (String, String) {
    let a = degrees * PI / 180.0;
    (format!("{:.1}", radius * a.sin()), format!("{:.1}", -radius * a.cos()))
}

/// The annular sector of juz `j` (0 to 29), clockwise from the top.
fn sector_path(j: u32) -> String {
    let (start, end) = (f64::from(j) * 12.0 + 0.5, f64::from(j) * 12.0 + 11.5);
    let ((a, b), (c, d)) = (point(OUTER, start), point(OUTER, end));
    let ((e, f), (g, h)) = (point(INNER, end), point(INNER, start));
    format!("M{a} {b}A{OUTER} {OUTER} 0 0 1 {c} {d}L{e} {f}A{INNER} {INNER} 0 0 0 {g} {h}Z")
}

struct Unitrow {
    href: String,
    title: String,
    range: String,
    detail: String,
    mark: Mark,
    selected: bool,
}

struct Passage {
    href: String,
    title: String,
    label: String,
}

struct Assignment {
    line: String,
    done: String,
    id: Uuid,
    remaining: bool,
    prefix: String,
}

struct Sheet {
    title: String,
    range: String,
    mark: Mark,
    facts: Vec<String>,
    assignments: Vec<Assignment>,
    record_href: String,
    other_href: String,
    other_label: String,
    close_href: String,
}

struct Picker {
    open: bool,
    open_href: String,
    close_href: String,
    units: Vec<Choice>,
    unit: String,
    size: String,
    short_href: String,
}

struct Preview {
    /// The pupil's own setting, where the preview came from.
    example: String,
    title: String,
    back_href: String,
    /// Empty for a reader who may not set the unit.
    apply_action: String,
    unit: u8,
    size: u32,
}

#[derive(Template)]
#[template(path = "progress/map.html")]
#[allow(dead_code)]
struct MapPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    notice: Option<String>,
    tabs: Vec<Tab>,
    repetition: bool,
    period: Nav,
    /// Kept by the forms that come back to this map.
    period_kind: &'static str,
    period_on: String,
    unit_label: String,
    preview: Option<Preview>,
    picker: Picker,
    /// وحدة التعلّم for those who set it, وحدة العرض for a reader's own preview (FR-017).
    change_label: String,
    short_label: String,
    page_url: String,
    hizb: u32,
    sectors: Vec<Sector>,
    center_title: String,
    center_value: String,
    center_detail: String,
    legend: Vec<Mark>,
    halves: Vec<Tab>,
    subtotal: String,
    total: String,
    units: Vec<Unitrow>,
    next: Option<Passage>,
    revise: Vec<Passage>,
    plan: Vec<Passage>,
    sheet: Option<Sheet>,
    practice_action: String,
    today: String,
    sources_href: String,
}

/// The assignments, grouped by the unit where each one's passage begins (FR-019).
fn grouped(entries: &[Entry], shown: Preference) -> BTreeMap<u32, Vec<&Entry>> {
    let mut by_unit: BTreeMap<u32, Vec<&Entry>> = BTreeMap::new();
    for e in entries.iter().filter(|e| e.lesson.target > 0) {
        by_unit.entry(shown.containing(e.lesson.passage.from).from).or_default().push(e);
    }
    by_unit
}

fn totals_of(entries: &[&Entry]) -> Totals {
    rules::totals(entries.iter().map(|e| (e.lesson.target, e.done)))
}

/// What to prepare next: something new after the latest recitation, the latest one again, and the
/// passage most in need of revision, each in the pupil's unit.
fn plan(entries: &[Entry], coverage: &Coverage, shown: Preference, from: u32, revise: Option<Interval>) -> Vec<(&'static str, Interval)> {
    let after = entries.first().map_or(from, |e| e.lesson.passage.to);
    let fresh = shown
        .units(Interval { from: after, to: (rules::VERSES + 1) * rules::SCALE })
        .find(|u| coverage.state(*u) == State::Untouched);
    let recent = entries.iter().find(|e| e.lesson.mark.is_some()).map(|e| shown.containing(e.lesson.passage.from));
    [("new", fresh), ("recent", recent), ("distant", revise.filter(|r| Some(*r) != recent))]
        .into_iter()
        .filter_map(|(kind, passage)| Some((kind, passage?)))
        .collect()
}

async fn respond(req: &Request<'_>, auth: &Auth, subject: Subject, map: Map, query: &HashMap<String, String>) -> Result<Response, Problem> {
    let actor = &req.actor;
    let today = actor.school.today;
    let (tr, layout, shell) = chrome(req, auth, &subject.name).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let digits = |n: u32| fmt.digits(&n.to_string());
    let repeated = |t: Totals| repeated_text(tr, &fmt, t);
    let periods = Periods::load(req, tr, &fmt, query).await.map_err(|e| auth.internal(e))?;

    let stored = progress::preference(&req.tx, subject.id).await.map_err(|e| auth.internal(e))?;
    let asked = Asked::read(query, stored);
    let shown = asked.preview.unwrap_or(stored);
    let can_set = actor.role != Role::Guardian && actor.role != Role::Student && may(req, Action::SetLearningUnit, subject.id).await;
    // Nothing is recorded in a unit that is only being previewed.
    let can_record = actor.role == Role::Teacher && asked.preview.is_none();

    let all = progress::lessons(&req.tx, subject.id).await.map_err(|e| auth.internal(e))?;
    // Memorization is the whole history; repetition is the selected period (FR-015).
    let range = periods.range();
    let within: Vec<Entry> = all.iter().filter(|e| range.contains(e.lesson.taught_on)).cloned().collect();
    let coverage = Coverage::new(all.iter().map(|e| &e.lesson));
    let assignments = grouped(&within, shown);

    let todo: Vec<u32> = assignments
        .iter()
        .filter(|(_, es)| es.iter().any(|e| e.done < e.lesson.target))
        .map(|(at, _)| *at)
        .collect();
    let latest = all.first().map(|e| e.lesson.passage.from);
    let default_at = match map {
        Map::Repetition => todo.first().copied().or(latest),
        Map::Memorization => latest,
    };
    let hizb = asked.hizb.unwrap_or_else(|| asked.at.or(default_at).map_or(1, rules::hizb_of));
    let part = rules::hizb(hizb).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let base = href(&actor.school.slug, actor.role, subject.id);
    let address = Address { base: &base, preview: asked.preview, period: periods.query() };

    let mark_of = |passage: Interval| match map {
        Map::Memorization => memory_mark(tr, coverage.state(passage)),
        Map::Repetition => {
            let es = assignments.get(&passage.from).map_or(&[][..], Vec::as_slice);
            repetition_mark(tr, Repetition::of(totals_of(es)))
        }
    };

    // The ring: each juz sums what touches it.
    let in_range = |range: Interval| -> Totals {
        let es: Vec<&Entry> = assignments
            .iter()
            .filter(|(at, _)| **at < range.to && shown.containing(**at).to > range.from)
            .flat_map(|(_, es)| es.iter().copied())
            .collect();
        totals_of(&es)
    };
    let sectors = (0..30u32)
        .filter_map(|j| {
            let range = rules::juz(j + 1)?;
            let mark = match map {
                Map::Memorization => memory_mark(tr, coverage.state(range)),
                Map::Repetition => repetition_mark(tr, Repetition::of(in_range(range))),
            };
            let middle = f64::from(j) * 12.0 + 6.0;
            let number = digits(j + 1);
            Some(Sector {
                href: address.to(map, j * 2 + 1, None),
                path: sector_path(j),
                number_at: point(141.0, middle),
                glyph_at: point(114.0, middle),
                selected: (hizb - 1) / 2 == j,
                name: tr.t_args("progress-juz-name", &Args::new().str("number", number.clone()).str("state", mark.label.clone())),
                number,
                mark,
            })
        })
        .collect();

    let covered = coverage.units(shown);
    let total = totals_of(&assignments.values().flatten().copied().collect::<Vec<_>>());
    let memorized = covered.iter().filter(|u| coverage.state(**u) >= State::Memorized).count();
    let memorized = digits(u32::try_from(memorized).unwrap_or(0));
    let (center_title, center_value, center_detail, total_line) = match map {
        Map::Memorization => (tr.t("progress-memorized-total"), memorized.clone(), unit_name(tr, &fmt, shown), String::new()),
        Map::Repetition => (
            tr.t("progress-period-total"),
            (total.credited * 100).checked_div(total.assigned).map_or_else(|| "—".into(), |percent| fmt.digits(&format!("{percent}%"))),
            repeated(total),
            tr.t_args("progress-total-line", &Args::new().str("value", repeated(total))),
        ),
    };

    let listed: Vec<Interval> = shown.units(part).collect();
    let selected = asked.at.map(|at| shown.containing(at));
    let subtotal = match map {
        Map::Memorization => {
            let done = listed.iter().filter(|u| coverage.state(**u) >= State::Memorized).count();
            tr.t_args(
                "progress-hizb-memorized",
                &Args::new().str("done", digits(u32::try_from(done).unwrap_or(0))).str("total", digits(u32::try_from(listed.len()).unwrap_or(0))),
            )
        }
        Map::Repetition => {
            let es: Vec<&Entry> = listed.iter().filter_map(|u| assignments.get(&u.from)).flatten().copied().collect();
            tr.t_args("progress-hizb-repeated", &Args::new().str("value", repeated(totals_of(&es))))
        }
    };
    let units = listed
        .iter()
        .map(|u| {
            let es = assignments.get(&u.from).map_or(&[][..], Vec::as_slice);
            let detail = match map {
                Map::Repetition if !es.is_empty() => repeated(totals_of(es)),
                _ => String::new(),
            };
            let title = unit_title(tr, &fmt, shown.unit, *u);
            // A group of verses is already named by its range.
            let range = if shown.unit == Unit::Verses { String::new() } else { passage_text(tr, &fmt, *u) };
            Unitrow {
                href: address.to(map, hizb, Some(u.from)),
                range,
                title,
                detail,
                mark: mark_of(*u),
                selected: selected == Some(*u),
            }
        })
        .collect();

    let link = |u: Interval, label: String| Passage {
        href: address.to(map, rules::hizb_of(u.from), Some(u.from)),
        title: passage_text(tr, &fmt, u),
        label,
    };
    let mut due: Vec<(i64, Interval)> = covered
        .iter()
        .filter_map(|u| coverage.latest(*u).map(|e| (e, *u)))
        .filter(|(_, u)| coverage.state(*u) != State::Learning)
        .map(|(e, u): (Evidence, _)| (e.revision_priority(today), u))
        .collect();
    due.sort_by_key(|(priority, u)| (-priority, u.from));
    let (next, revise, plan) = match map {
        Map::Repetition => {
            let at = todo.iter().find(|at| **at >= part.from).or(todo.first());
            (at.map(|at| link(shown.containing(*at), tr.t("progress-next"))), Vec::new(), Vec::new())
        }
        Map::Memorization => {
            let revise = due.iter().take(3).map(|(_, u)| link(*u, memory_mark(tr, coverage.state(*u)).label)).collect();
            let plan = plan(&all, &coverage, shown, part.from, due.first().map(|(_, u)| *u))
                .into_iter()
                .map(|(kind, u)| link(u, tr.t(&format!("progress-kind-{kind}"))))
                .collect();
            (None, revise, plan)
        }
    };

    let sheet = selected.map(|u| {
        let other = match map {
            Map::Memorization => (Map::Repetition, "progress-map-repetition"),
            Map::Repetition => (Map::Memorization, "progress-map-memorization"),
        };
        let mut facts = Vec::new();
        if let (Map::Memorization, Some(e)) = (map, coverage.latest(u)) {
            let days = u32::try_from((today - e.taught_on).num_days()).unwrap_or(0);
            facts.push(tr.t_args("progress-days-since", &Args::new().num("count", days.into()).str("shown", digits(days))));
            facts.push(tr.t_args("progress-slips-value", &Args::new().str("errors", digits(e.errors)).str("prompts", digits(e.prompts))));
            if let Some(mark) = e.mark {
                facts.push(tr.t_args("progress-mark-value", &Args::new().str("mark", digits(mark)).str("max", digits(rules::MAX_MARK))));
            }
        }
        let assignments = match map {
            Map::Memorization => Vec::new(),
            Map::Repetition => assignments
                .get(&u.from)
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(i, e)| Assignment {
                    line: format!("{} · {} · {}", fmt.date(e.lesson.taught_on), tr.t(&format!("progress-kind-{}", e.lesson.kind.as_str())), passage_text(tr, &fmt, e.lesson.passage)),
                    done: tr.t_args("progress-repeat-value", &Args::new().str("done", digits(e.done)).str("target", digits(e.lesson.target))),
                    id: e.root_id,
                    remaining: can_record && e.done < e.lesson.target,
                    prefix: format!("a{i}-"),
                })
                .collect(),
        };
        Sheet {
            title: unit_title(tr, &fmt, shown.unit, u),
            range: passage_text(tr, &fmt, u),
            mark: mark_of(u),
            facts,
            assignments,
            record_href: if can_record { format!("{base}?passage={}-{}", u.from, u.to) } else { String::new() },
            other_href: address.to(other.0, hizb, asked.at),
            other_label: tr.t(other.1),
            close_href: address.to(map, hizb, None),
        }
    });

    let here = asked.at.unwrap_or(part.from);
    let stored_address = Address { base: &base, preview: None, period: periods.query() };
    let preview = asked.preview.map(|p| {
        let u = p.containing(here);
        Preview {
            title: unit_name(tr, &fmt, p),
            example: match (unit_title(tr, &fmt, p.unit, u), passage_text(tr, &fmt, u)) {
                (title, range) if title == range => range,
                (title, range) => format!("{title} · {range}"),
            },
            back_href: stored_address.to(map, hizb, asked.at),
            apply_action: if can_set { format!("{base}/unit") } else { String::new() },
            unit: p.unit.number(),
            size: p.size,
        }
    });
    let page_url = format!("{base}/{}", map.path());
    let picker = Picker {
        open: asked.picker,
        open_href: format!("{}&units=1", address.to(map, hizb, asked.at)),
        close_href: address.to(map, hizb, asked.at),
        units: Unit::ALL.map(|u| Choice::new(u.number().to_string(), tr.t(&format!("progress-unit-choice-{}", u.as_str())))).to_vec(),
        unit: shown.unit.number().to_string(),
        size: shown.size.to_string(),
        short_href: if shown.unit == Unit::Surah && hizb != 60 { address.to(map, 60, None) } else { String::new() },
    };
    let legend = match map {
        Map::Memorization => State::ALL.map(|s| memory_mark(tr, s)).into_iter().collect(),
        Map::Repetition => Repetition::ALL.map(|s| repetition_mark(tr, s)).into_iter().collect(),
    };
    let first_of_juz = (hizb - 1) / 2 * 2 + 1;
    let halves = [first_of_juz, first_of_juz + 1]
        .map(|h| Tab {
            label: tr.t_args("progress-title-hizb", &Args::new().str("hizb", digits(h))),
            href: address.to(map, h, None),
            selected: h == hizb,
            badge: String::new(),
        })
        .to_vec();

    let page = MapPage {
        page_url: page_url.clone(),
        layout,
        tr,
        shell,
        title: subject.name.clone(),
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        notice: query.get("notice").and_then(|n| match n.as_str() {
            "unit" => Some(tr.t("progress-notice-unit")),
            "practised" => Some(tr.t("progress-notice-practised")),
            _ => None,
        }),
        tabs: destinations(tr, address.base, subject.attendance, map.path(), &periods.query(), |m| address.to(m, hizb, asked.at)),
        // Only repetitions belong to a period; memorization keeps it for the way back.
        period: {
            let mut nav = Nav::new(&periods, tr, &page_url);
            // The switcher keeps the hizb.
            for tab in &mut nav.tabs {
                tab.href.push_str(&format!("&hizb={hizb}"));
            }
            for link in [&mut nav.earlier, &mut nav.later] {
                if !link.is_empty() {
                    link.push_str(&format!("&hizb={hizb}"));
                }
            }
            nav
        },
        period_kind: periods.kind.as_str(),
        period_on: periods.on.to_string(),
        repetition: map == Map::Repetition,
        unit_label: tr.t_args("progress-unit-current", &Args::new().str("unit", unit_name(tr, &fmt, shown))),
        preview,
        picker,
        change_label: tr.t(if can_set { "progress-unit-change" } else { "progress-view-change" }),
        short_label: tr.t_args("progress-short-surahs", &Args::new().str("hizb", digits(60))),
        hizb,
        sectors,
        center_title,
        center_value,
        center_detail,
        legend,
        halves,
        subtotal,
        total: total_line,
        units,
        next,
        revise,
        plan,
        sheet,
        practice_action: format!("{base}/practice"),
        today: today.to_string(),
        sources_href: school_path(&actor.school.slug, format_args!("/{}/progress/sources", actor.role.as_str())),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    family: bool,
    map: Map,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if family != (req.actor.role == Role::Guardian) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let subject = subject(&req, &auth, student).await?;
    respond(&req, &auth, subject, map, &query).await
}

/// Sets وحدة التعلّم: an assigned teacher, the director or an administrator (FR-017).
async fn save_unit(
    auth: Auth,
    AppState(config): AppState<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req, Action::SetLearningUnit, student).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let number = |k: &str| arabic::digits::fold_digits(form.text(k).trim()).parse::<u32>().ok();
    let unit = number("unit").and_then(Unit::from_number);
    let size = number("size").filter(|s| (1..=rules::MAX_GROUP).contains(s));
    let (Some(unit), Some(size)) = (unit, size) else { return Err(auth.problem(ProblemCode::ValidationFailed)) };
    // Another school's pupil is not found.
    db::students::get(&req.tx, student).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    progress::set_preference(&req, uuid_v7((config.now_ms)()), student, Preference { unit, size })
        .await
        .map_err(|e| auth.internal(e))?;
    let back = if form.text("back") == Map::Repetition.path() { Map::Repetition } else { Map::Memorization };
    let hizb = number("hizb").filter(|h| (1..=60).contains(h)).unwrap_or(1);
    let to = format!("{}/{}?hizb={hizb}&notice=unit{}", href(&req.actor.school.slug, req.actor.role, student), back.path(), super::kept_period(&form));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// An eighth that starts inside a verse.
struct Partial {
    title: String,
    at: String,
}

#[derive(Template)]
#[template(path = "progress/sources.html")]
#[allow(dead_code)]
struct SourcesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    partials: Vec<Partial>,
    notice: &'static str,
}

/// The division scheme, its partial verses and the licences of the two tables (FR-019).
async fn sources(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let title = crate::page::translator_for_actor(&req.actor).t("progress-sources");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let partials = warsh::EIGHTH_STARTS
        .iter()
        .filter(|p| !p.is_multiple_of(rules::SCALE))
        .map(|p| {
            let (first, _) = rules::ends(Interval { from: *p, to: p + 1 });
            Partial {
                title: unit_title(tr, &fmt, Unit::Eighth, Interval { from: *p, to: p + 1 }),
                at: tr.t_args("progress-starts-inside", &Args::new().str("surah", surah_name(first.surah)).str("verse", fmt.digits(&first.verse.to_string()))),
            }
        })
        .collect();
    let page = SourcesPage {
        layout,
        tr,
        shell,
        title,
        actions: Vec::new(),
        back_href: home_path(&req.actor.school.slug, req.actor.role),
        partials,
        notice: warsh::QURAN_META_NOTICE,
    };
    render(StatusCode::OK, &page, &HeaderMap::new())
}
