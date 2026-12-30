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
    fn read(query: &HashMap<String, String>, stored: Preference, chosen: bool) -> Asked {
        let number = |k: &str| query.get(k).and_then(|v| arabic::digits::fold_digits(v.trim()).parse::<u32>().ok());
        let at = number("p").filter(|p| Interval { from: *p, to: p.saturating_add(1) }.is_valid());
        let preview = number("unit").and_then(Unit::from_number).map(|unit| {
            let size = number("size").filter(|s| (1..=rules::MAX_GROUP).contains(s)).unwrap_or(stored.size);
            Preference { unit, size }
        });
        Asked {
            // "Start from the short surahs" is the last hizb.
            hizb: if query.contains_key("jump") { Some(60) } else { number("hizb").filter(|h| (1..=60).contains(h)) },
            at,
            preview: preview.filter(|p| !chosen || !same_display(*p, stored)),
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

/// The number that names a unit in its row: the page, the surah, the hizb, or the place in the hizb.
fn badge_of(unit: Unit, passage: Interval) -> u32 {
    let eighth = u32::try_from(rules::eighth_of(passage.from)).unwrap_or(0);
    match unit {
        Unit::Surah => u32::from(rules::ends(passage).0.surah),
        Unit::Verses => u32::from(rules::ends(passage).0.verse),
        Unit::Page => u32::try_from(warsh::PAGE_STARTS.partition_point(|s| u32::from(*s) <= passage.from / rules::SCALE)).unwrap_or(0),
        Unit::Eighth => eighth % 8 + 1,
        Unit::Quarter => eighth % 8 / 2 + 1,
        Unit::Half => eighth % 8 / 4 + 1,
        Unit::Hizb => eighth / 8 + 1,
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
    angle: u32,
    number_at: (String, String),
    number: String,
    selected: bool,
    /// Something of it has a state other than the first one.
    active: bool,
    name: String,
    ticks: Vec<Tick>,
}

/// One unit of a juz on the outer scale: longer and coloured once it has a state.
struct Tick {
    rotation: String,
    length: u8,
    width: String,
    state: &'static str,
}

/// Past this many units a juz's ticks are thinner than a pixel, so neighbours share one.
const TICKS: usize = 40;

/// The ticks of the juz at `angle`, spread over its sector; a shared tick shows its furthest state.
fn ticks<S: Copy + Ord>(angle: u32, states: &[S], rank_first: S, name: impl Fn(S) -> &'static str) -> Vec<Tick> {
    let shared = states.len().div_ceil(TICKS).max(1);
    let shown: Vec<S> = states.chunks(shared).filter_map(|c| c.iter().copied().max()).collect();
    let n = f64::from(u32::try_from(shown.len().max(1)).unwrap_or(1));
    shown
        .iter()
        .zip(0u32..)
        .map(|(state, k)| Tick {
            rotation: format!("{:.2}", f64::from(angle) - 5.45 + 10.9 * (f64::from(k) + 0.5) / n),
            length: if *state == rank_first { 8 } else { 13 },
            width: format!("{:.1}", (44.0 / n).min(17.0)),
            state: name(*state),
        })
        .collect()
}

fn point(radius: f64, degrees: f64) -> (String, String) {
    let a = degrees * PI / 180.0;
    (format!("{:.1}", radius * a.sin()), format!("{:.1}", -radius * a.cos()))
}

struct Unitrow {
    href: String,
    /// Where the unit starts, to select it.
    at: u32,
    /// The number in the folio badge.
    badge: String,
    /// "الثمن ١" before the verses, for the divisions of a hizb.
    division: String,
    title: String,
    range: String,
    detail: String,
    /// The unit in positions, to record it.
    passage: String,
    /// What the apps practise against, on the repetition map.
    assignments: Vec<Assignment>,
    mark: Mark,
    selected: bool,
    /// Done and assigned repetitions, for the bar; only on an assigned unit of the repetition map.
    meter: Option<(u32, u32)>,
}

/// One recitation in the log under the memorization map.
struct Logged {
    href: String,
    title: String,
    line: String,
    facts: Vec<String>,
}

/// One unit of the hizb strip: a cell for each of its eighths.
struct Segment {
    href: String,
    title: String,
    state: &'static str,
    cells: Vec<()>,
}

struct Passage {
    href: String,
    at: u32,
    passage: String,
    title: String,
    label: String,
}

struct Assignment {
    line: String,
    done: String,
    meter: (u32, u32),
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
    surahs: Vec<Choice>,
    start_surah: String,
    start_verse: String,
    size: String,
    /// A unit of the map as the shown setting cuts it.
    example: String,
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

/// The map's medallion alone, for the apps: the same markup and stylesheets as the web map (FR-031).
#[derive(Template)]
#[template(path = "progress/art.html")]
struct MapArt<'a> {
    page: &'a MapPage,
}

#[derive(Template)]
#[template(path = "progress/map.html")]
#[allow(dead_code)]
pub(super) struct MapPage {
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
    group: String,
    can_record: bool,
    unit_label: String,
    preview: Option<Preview>,
    picker: Picker,
    can_set: bool,
    pupil: String,
    apply_unit: String,
    /// وحدة التعلّم for those who set it, وحدة العرض for a reader's own preview (FR-017).
    change_label: String,
    page_url: String,
    hizb: u32,
    previous_juz: String,
    next_juz: String,
    /// Each juz by its first hizb.
    juz_choices: Vec<Choice>,
    juz_value: String,
    sectors: Vec<Sector>,
    /// The share of the ring round the seal, out of 100.
    ring: u32,
    /// The listed hizb as a strip of its eighths, for the larger units.
    strip: Vec<Segment>,
    strip_title: String,
    /// How many passages are due for revision.
    due: String,
    /// The recitations, newest first: a few, then all behind a disclosure.
    log: Vec<Logged>,
    log_label: String,
    /// The repetition summary: the share, the repetitions done and those that count.
    summary: Option<(String, String, String)>,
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
    period_json: serde_json::Value,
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
    let page = build(req, auth, subject, map, query).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The map page, before it is rendered: the web shows it, the apps read it as JSON (FR-031).
pub(super) async fn build(req: &Request<'_>, auth: &Auth, subject: Subject, map: Map, query: &HashMap<String, String>) -> Result<MapPage, Problem> {
    let actor = &req.actor;
    let today = actor.school.today;
    let (tr, layout, shell) = chrome(req, auth, &subject.name).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let digits = |n: u32| fmt.digits(&n.to_string());
    let repeated = |t: Totals| repeated_text(tr, &fmt, t);
    let periods = Periods::load(req, tr, &fmt, query).await.map_err(|e| auth.internal(e))?;

    let chosen = progress::preference(&req.tx, subject.id).await.map_err(|e| auth.internal(e))?;
    // Without a choice the map still needs a cut to draw: pages, and nothing is suggested (059 FR-031).
    let stored = chosen.map(|c| c.preference).unwrap_or_default();
    let asked = Asked::read(query, stored, chosen.is_some());
    let unset = chosen.is_none() && asked.preview.is_none();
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
    let repetition_of = |u: Interval| Repetition::of(totals_of(assignments.get(&u.from).map_or(&[][..], Vec::as_slice)));
    let (mut units_total, mut units_done) = (0u32, 0u32);
    let sectors = (0..30u32)
        .filter_map(|j| {
            let range = rules::juz(j + 1)?;
            let angle = j * 12;
            let (mark, ticks) = match map {
                Map::Memorization => {
                    let states: Vec<State> = shown.units(range).map(|u| coverage.state(u)).collect();
                    units_total += u32::try_from(states.len()).unwrap_or(0);
                    units_done += u32::try_from(states.iter().filter(|s| **s >= State::Memorized).count()).unwrap_or(0);
                    (memory_mark(tr, coverage.state(range)), ticks(angle, &states, State::Untouched, State::as_str))
                }
                Map::Repetition => {
                    let states: Vec<Repetition> = shown.units(range).map(repetition_of).collect();
                    (repetition_mark(tr, Repetition::of(in_range(range))), ticks(angle, &states, Repetition::Unassigned, Repetition::as_str))
                }
            };
            let number = digits(j + 1);
            Some(Sector {
                href: address.to(map, j * 2 + 1, None),
                angle,
                number_at: point(229.0, f64::from(angle)),
                selected: (hizb - 1) / 2 == j,
                active: ticks.iter().any(|t| t.length > 8),
                name: tr.t_args("progress-juz-name", &Args::new().str("number", number.clone()).str("state", mark.label.clone())),
                number,
                ticks,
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
    // The assignments whose passage begins in a unit, one by one.
    let begun = |u: Interval| -> Vec<Assignment> {
        if map == Map::Memorization {
            return Vec::new();
        }
        assignments
            .get(&u.from)
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, e)| Assignment {
                line: format!("{} · {} · {}", fmt.date(e.lesson.taught_on), tr.t(&format!("progress-kind-{}", e.lesson.kind.as_str())), passage_text(tr, &fmt, e.lesson.passage)),
                done: tr.t_args("progress-repeat-value", &Args::new().str("done", digits(e.done)).str("target", digits(e.lesson.target))),
                meter: (e.done, e.lesson.target),
                id: e.root_id,
                remaining: can_record && e.done < e.lesson.target,
                prefix: format!("a{i}-"),
            })
            .collect()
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
            let parts = match shown.unit {
                Unit::Eighth => Some(8),
                Unit::Quarter => Some(4),
                Unit::Half => Some(2),
                _ => None,
            };
            let badge = match parts {
                Some(of) => format!("{}/{}", digits(badge_of(shown.unit, *u)), digits(of)),
                None => digits(badge_of(shown.unit, *u)),
            };
            // The hizb is already named by the switch above the rows.
            let division = parts.and_then(|_| title.split(" · ").next()).unwrap_or_default().to_owned();
            let meter = match map {
                Map::Repetition if !es.is_empty() => {
                    let t = totals_of(es);
                    Some((t.credited, t.assigned))
                }
                _ => None,
            };
            // A group of verses is already named by its range.
            let range = if shown.unit == Unit::Verses { String::new() } else { super::verses_text(tr, &fmt, *u) };
            Unitrow {
                at: u.from,
                passage: super::positions(*u),
                assignments: begun(*u),
                href: address.to(map, hizb, Some(u.from)),
                badge,
                division,
                meter,
                range,
                title,
                detail,
                mark: mark_of(*u),
                selected: selected == Some(*u),
            }
        })
        .collect();

    let link = |u: Interval, label: String| Passage {
        at: u.from,
        passage: super::positions(u),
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
            let suggest = usize::from(!unset);
            let revise = due.iter().take(3 * suggest).map(|(_, u)| link(*u, memory_mark(tr, coverage.state(*u)).label)).collect();
            let from = chosen.and_then(|c| c.start).unwrap_or(part.from);
            let plan = plan(&all, &coverage, shown, from, due.first().map(|(_, u)| *u))
                .into_iter()
                .take(3 * suggest)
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
        let assignments = begun(u);
        Sheet {
            title: unit_title(tr, &fmt, shown.unit, u),
            range: passage_text(tr, &fmt, u),
            mark: mark_of(u),
            facts,
            assignments,
            record_href: match periods.query() {
                _ if !can_record => String::new(),
                q if q.is_empty() => format!("{base}?passage={}", super::positions(u)),
                q => format!("{base}?passage={}&{q}", super::positions(u)),
            },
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
        surahs: std::iter::once(Choice::new("", tr.t("progress-surah-none")))
            .chain((1..=rules::SURAHS).zip(warsh::SURAH_NAMES).map(|(n, name)| Choice::new(n.to_string(), format!("{} · {name}", digits(n)))))
            .collect(),
        start_surah: chosen.and_then(|c| c.start).map(|s| (s / rules::SCALE).to_string()).unwrap_or_default(),
        start_verse: chosen.and_then(|c| c.start).map(|s| (s % rules::SCALE).to_string()).unwrap_or_default(),
        unit: shown.unit.number().to_string(),
        size: shown.size.to_string(),
        example: {
            let u = shown.containing(here);
            match (unit_title(tr, &fmt, shown.unit, u), super::verses_text(tr, &fmt, u)) {
                (title, range) if title == range => range,
                (title, range) => format!("{title} · {range}"),
            }
        },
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

    let ring = match map {
        Map::Memorization => (units_done * 100).checked_div(units_total),
        Map::Repetition => (total.credited * 100).checked_div(total.assigned),
    };
    let strip = if matches!(shown.unit, Unit::Eighth | Unit::Quarter | Unit::Half | Unit::Hizb) {
        let each = (8 / listed.len().max(1)).max(1);
        listed
            .iter()
            .map(|u| {
                let mark = mark_of(*u);
                Segment {
                    href: address.to(map, hizb, Some(u.from)),
                    title: format!("{} · {}", unit_title(tr, &fmt, shown.unit, *u), mark.label),
                    state: mark.state,
                    cells: vec![(); each],
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let due = digits(u32::try_from(due.len()).unwrap_or(0));
    let juz = (hizb - 1) / 2;
    let step = |by: u32| address.to(map, (juz + by) % 30 * 2 + 1, None);
    let log: Vec<Logged> = match map {
        Map::Repetition => Vec::new(),
        Map::Memorization => all
            .iter()
            .map(|e| {
                let mut facts = Vec::new();
                if let Some(mark) = e.lesson.mark {
                    facts.push(tr.t_args("progress-log-mark", &Args::new().str("mark", digits(mark)).str("max", digits(rules::MAX_MARK))));
                }
                if e.lesson.target > 0 {
                    facts.push(tr.t_args("progress-log-repeat", &Args::new().str("done", digits(e.done)).str("target", digits(e.lesson.target))));
                }
                let unit = shown.containing(e.lesson.passage.from);
                Logged {
                    href: address.to(map, rules::hizb_of(unit.from), Some(unit.from)),
                    title: passage_text(tr, &fmt, e.lesson.passage),
                    line: format!("{} · {}", fmt.date(e.lesson.taught_on), tr.t(&format!("progress-kind-{}", e.lesson.kind.as_str()))),
                    facts,
                }
            })
            .collect(),
    };
    let summary = (map == Map::Repetition && total.assigned > 0).then(|| {
        let done: u32 = assignments.values().flatten().map(|e| u32::from(e.done)).sum();
        (center_value.clone(), digits(done), repeated(total))
    });
    let page = MapPage {
        log_label: tr.t_args("progress-log-all", &Args::new().str("count", digits(u32::try_from(log.len()).unwrap_or(0)))),
        log,
        summary,
        previous_juz: step(29),
        next_juz: step(1),
        juz_choices: (0..30).map(|j| Choice::new((j * 2 + 1).to_string(), tr.t_args("progress-title-juz", &Args::new().str("number", digits(j + 1))))).collect(),
        juz_value: (juz * 2 + 1).to_string(),
        ring: ring.unwrap_or(0).min(100),
        strip,
        strip_title: tr.t_args("progress-title-hizb", &Args::new().str("hizb", digits(hizb))),
        due,
        page_url: page_url.clone(),
        layout,
        tr,
        shell,
        title: subject.name.clone(),
        actions: Vec::new(),
        back_href: super::back(actor, periods.group),
        group: periods.group.map(|g| g.to_string()).unwrap_or_default(),
        can_record,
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
        unit_label: match unset {
            true => tr.t("progress-unit-missing-map"),
            false => tr.t_args("progress-unit-current", &Args::new().str("unit", unit_name(tr, &fmt, shown))),
        },
        preview,
        picker,
        can_set,
        pupil: subject.name.clone(),
        apply_unit: format!("{base}/unit"),
        change_label: tr.t(if can_set { "progress-unit-change" } else { "progress-view-change" }),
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
        period_json: periods.json(),
    };
    Ok(page)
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
    let start = match (number("start_surah"), number("start_verse")) {
        (Some(surah), verse) => {
            let verse = verse.unwrap_or(1);
            Some(rules::verses(surah, verse, verse).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?.from)
        }
        _ => None,
    };
    progress::set_preference(&req, uuid_v7((config.now_ms)()), student, Preference { unit, size }, start)
        .await
        .map_err(|e| auth.internal(e))?;
    let back = if form.text("back") == Map::Repetition.path() { Map::Repetition } else { Map::Memorization };
    let hizb = if form.text("jump") == "1" { 60 } else { number("hizb").filter(|h| (1..=60).contains(h)).unwrap_or(1) };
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

/// The map page as JSON for the apps (FR-031): the 30 juz of the ring, the listed hizb and its units,
/// the plan and the log, worded as on the web. The apps draw the ring themselves from `juz`.
pub(super) fn json(page: &MapPage) -> serde_json::Value {
    use serde_json::json;
    let mark = |m: &Mark| json!({ "state": m.state, "glyph": m.glyph, "label": m.label });
    let passage = |p: &Passage| json!({ "title": p.title, "label": p.label, "hizb": rules::hizb_of(p.at), "at": p.at, "passage": p.passage });
    let first_of_juz = (page.hizb - 1) / 2 * 2 + 1;
    json!({
        "canRecord": page.can_record,
        "map": if page.repetition { "repetition" } else { "memorization" },
        "period": page.period_json,
        "unit": page.unit_label,
        "hizb": page.hizb,
        "juz": page.sectors.iter().zip(1u32..).map(|(s, number)| json!({
            "number": number,
            "label": s.number,
            "name": s.name,
            "selected": s.selected,
            "active": s.active,
            "ticks": s.ticks.iter().map(|t| t.state).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "ring": page.ring,
        "center": { "title": page.center_title, "value": page.center_value, "detail": page.center_detail },
        "legend": page.legend.iter().map(mark).collect::<Vec<_>>(),
        "hizbTitle": page.strip_title,
        "strip": page.strip.iter().map(|s| json!({ "title": s.title, "state": s.state })).collect::<Vec<_>>(),
        "halves": page.halves.iter().zip([first_of_juz, first_of_juz + 1]).map(|(t, hizb)| json!({ "hizb": hizb, "label": t.label, "selected": t.selected })).collect::<Vec<_>>(),
        "subtotal": page.subtotal,
        "total": Some(page.total.clone()).filter(|t| !t.is_empty()),
        "due": page.due,
        "units": page.units.iter().map(|u| json!({
            "at": u.at,
            "badge": u.badge,
            "division": u.division,
            "title": u.title,
            "range": u.range,
            "detail": u.detail,
            "mark": mark(&u.mark),
            "meter": u.meter.map(|(done, target)| json!({ "done": done, "target": target })),
            "passage": u.passage,
            "assignments": u.assignments.iter().map(|a| json!({ "lessonId": a.id, "line": a.line, "label": a.done, "done": a.meter.0, "target": a.meter.1 })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "next": page.next.as_ref().map(passage),
        "revise": page.revise.iter().map(passage).collect::<Vec<_>>(),
        "plan": page.plan.iter().map(passage).collect::<Vec<_>>(),
        "log": page.log.iter().map(|l| json!({ "title": l.title, "line": l.line, "facts": l.facts })).collect::<Vec<_>>(),
        "licence": warsh::QURAN_META_NOTICE,
        "artHtml": MapArt { page }.render().unwrap_or_default(),
    })
}
