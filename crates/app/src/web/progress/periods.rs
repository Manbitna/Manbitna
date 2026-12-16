//! The period a report, the absences, the repetition map and the roster cover (FR-001), and the three
//! results of a pupil in it (FR-010). One place computes them, so every role reads the same (SC-006).

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use db::calendar::{terms, years};
use db::context::Request;
use db::progress::Entry;
use domain::progress::{self as rules, PeriodKind, Range, Totals};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::render::{CalendarDisplay, SchoolFormat};
use crate::ui::{Stat, Tab};

/// A period with the school's name for it.
#[derive(Clone)]
pub(super) struct Named {
    pub range: Range,
    pub label: String,
}

pub(super) struct Periods {
    pub kind: PeriodKind,
    /// The date asked for, or today.
    pub on: NaiveDate,
    today: NaiveDate,
    /// `None` when the school has no term or year by then.
    pub current: Option<Named>,
    pub previous: Option<Named>,
    /// The start of the next one, once it has started.
    pub next: Option<NaiveDate>,
    /// The school's terms, oldest first.
    terms: Vec<terms::Term>,
}

impl Periods {
    /// Reads `period` and `on`. Terms are one query, years a second one only for a year.
    pub(super) async fn load(
        req: &Request<'_>,
        tr: Translator,
        fmt: &SchoolFormat,
        query: &HashMap<String, String>,
    ) -> db::Result<Periods> {
        let today = req.actor.school.today;
        let kind = query
            .get("period")
            .and_then(|k| PeriodKind::parse(k))
            .unwrap_or_default();
        // Nothing is recorded after today, and a report cannot start there either.
        let on = query
            .get("on")
            .and_then(|d| d.parse::<NaiveDate>().ok())
            .filter(|d| *d <= today && d.year() > 1900)
            .unwrap_or(today);
        let terms = terms::list(&req.tx).await?;
        let named = |label: &str, range: Range| {
            let last = range.to.pred_opt().unwrap_or(range.to);
            let args = Args::new()
                .str("label", label.to_string())
                .str("from", fmt.date(range.from))
                .str("to", fmt.date(last));
            Named {
                range,
                label: tr.t_args("progress-period-range", &args),
            }
        };
        let (current, previous, next) = match kind {
            PeriodKind::Month => {
                let hijri = fmt.calendar == CalendarDisplay::Hijri;
                let current = rules::month(on, hijri);
                let month = |range: Range| Named {
                    range,
                    label: month_label(tr, fmt, range.from),
                };
                let previous = current
                    .from
                    .pred_opt()
                    .map(|d| month(rules::month(d, hijri)));
                (Some(month(current)), previous, Some(current.to))
            }
            PeriodKind::Term | PeriodKind::Year => {
                let all: Vec<(String, Range)> = if kind == PeriodKind::Term {
                    terms
                        .iter()
                        .map(|t| {
                            (
                                t.label.clone(),
                                Range {
                                    from: t.starts_on,
                                    to: t.ends_on,
                                },
                            )
                        })
                        .collect()
                } else {
                    let mut all = years::list(&req.tx).await?;
                    all.sort_by_key(|y| y.starts_on);
                    all.into_iter()
                        .map(|y| {
                            (
                                y.label,
                                Range {
                                    from: y.starts_on,
                                    to: y.ends_on,
                                },
                            )
                        })
                        .collect()
                };
                let ranges: Vec<Range> = all.iter().map(|(_, r)| *r).collect();
                let at = |i: usize| all.get(i).map(|(label, range)| named(label, *range));
                match rules::pick(&ranges, on) {
                    Some(i) => (
                        at(i),
                        i.checked_sub(1).and_then(at),
                        ranges.get(i + 1).map(|r| r.from),
                    ),
                    None => (None, None, None),
                }
            }
        };
        let next = next.filter(|d| *d <= today);
        Ok(Periods {
            kind,
            on,
            today,
            current,
            previous,
            next,
            terms,
        })
    }

    /// The query that keeps this period on a link; empty for the current month.
    pub(super) fn query(&self) -> String {
        match (self.kind, self.on == self.today) {
            (PeriodKind::Month, true) => String::new(),
            _ => format!("period={}&on={}", self.kind.as_str(), self.on),
        }
    }

    /// Month, term and year, on the same date.
    pub(super) fn kinds(&self, tr: Translator, base: &str) -> Vec<Tab> {
        PeriodKind::ALL
            .map(|k| Tab {
                label: tr.t(&format!("progress-period-{}", k.as_str())),
                href: format!("{base}?period={}&on={}", k.as_str(), self.on),
                selected: k == self.kind,
                badge: String::new(),
            })
            .to_vec()
    }

    /// The addresses of the previous and next period, empty when there is none.
    pub(super) fn around(&self, base: &str) -> (String, String) {
        let to = |on: NaiveDate| format!("{base}?period={}&on={on}", self.kind.as_str());
        (
            self.previous
                .as_ref()
                .map(|p| to(p.range.from))
                .unwrap_or_default(),
            self.next.map(to).unwrap_or_default(),
        )
    }

    /// The current range, or an empty one.
    pub(super) fn range(&self) -> Range {
        self.current.as_ref().map_or(
            Range {
                from: self.today,
                to: self.today,
            },
            |p| p.range,
        )
    }

    /// The previous period's start and the current one's end: what one absence query has to cover.
    pub(super) fn both(&self) -> Range {
        let current = self.range();
        Range {
            from: self
                .previous
                .as_ref()
                .map_or(current.from, |p| p.range.from),
            to: current.to,
        }
    }

    /// The terms that touch the current period.
    pub(super) fn terms_within(&self) -> Vec<Uuid> {
        let range = self.range();
        self.terms
            .iter()
            .filter(|t| t.starts_on < range.to && range.from < t.ends_on)
            .map(|t| t.id)
            .collect()
    }

    /// The term running today, the one a note is written for.
    pub(super) fn term_today(&self) -> Option<&terms::Term> {
        self.terms
            .iter()
            .find(|t| t.starts_on <= self.today && self.today < t.ends_on)
    }
}

fn month_label(tr: Translator, fmt: &SchoolFormat, first: NaiveDate) -> String {
    let hijri = (fmt.calendar == CalendarDisplay::Hijri)
        .then(|| arabic::hijri::from_gregorian(first.year(), first.month(), first.day()))
        .flatten();
    let (month, year) = match hijri {
        Some(h) => (
            arabic::months::hijri_month_name(h.month)
                .unwrap_or_default()
                .to_string(),
            format!(
                "{} {}",
                fmt.digits(&h.year.to_string()),
                tr.t("hijri-era-suffix")
            ),
        ),
        None => (
            fmt.month_name(first.month()),
            fmt.digits(&first.year().to_string()),
        ),
    };
    tr.t_args(
        "progress-month",
        &Args::new().str("month", month).str("year", year),
    )
}

/// The three results of one pupil in one period. Never combined.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Results {
    pub excused: u32,
    pub unexcused: u32,
    /// The points the unexcused days cost.
    pub deducted: u32,
    /// The average mark in tenths.
    pub average: Option<u32>,
    pub totals: Totals,
}

impl Results {
    /// `lessons` and `days` are one pupil's; only those inside `range` count.
    pub(super) fn of<'a>(
        lessons: impl Iterator<Item = &'a Entry>,
        days: impl Iterator<Item = (NaiveDate, bool)>,
        per_day: u32,
        range: Range,
    ) -> Results {
        let within: Vec<&Entry> = lessons
            .filter(|e| range.contains(e.lesson.taught_on))
            .collect();
        let (mut excused, mut unexcused) = (0, 0);
        for (_, is_excused) in days.filter(|(day, _)| range.contains(*day)) {
            *(if is_excused {
                &mut excused
            } else {
                &mut unexcused
            }) += 1;
        }
        Results {
            excused,
            unexcused,
            deducted: rules::deduction(unexcused, per_day),
            average: rules::mark_average(within.iter().filter_map(|e| e.lesson.mark)),
            totals: rules::totals(within.iter().map(|e| (e.lesson.target, e.done))),
        }
    }

    pub(super) fn absence(&self, tr: Translator, fmt: &SchoolFormat) -> String {
        let digits = |n: u32| fmt.digits(&n.to_string());
        let days = tr.t_args(
            "progress-absence-value",
            &Args::new()
                .str("unexcused", digits(self.unexcused))
                .str("excused", digits(self.excused)),
        );
        match self.deducted {
            0 => days,
            n => tr.t_args(
                "progress-absence-deducted",
                &Args::new()
                    .str("days", days)
                    .num("count", n.into())
                    .str("shown", digits(n)),
            ),
        }
    }

    pub(super) fn mark(&self, tr: Translator, fmt: &SchoolFormat) -> String {
        let digits = |n: u32| fmt.digits(&n.to_string());
        self.average.map_or_else(
            || tr.t("progress-no-mark"),
            |tenths| {
                let text = if tenths % 10 == 0 {
                    digits(tenths / 10)
                } else {
                    fmt.digits(&format!("{}.{}", tenths / 10, tenths % 10))
                };
                tr.t_args(
                    "progress-mark-value",
                    &Args::new()
                        .str("mark", text)
                        .str("max", digits(rules::MAX_MARK)),
                )
            },
        )
    }

    pub(super) fn repetition(&self, tr: Translator, fmt: &SchoolFormat) -> String {
        repeated(tr, fmt, self.totals)
    }

    /// The cards of one period; a guardian whose link gets no attendance sees no absences.
    pub(super) fn stats(&self, tr: Translator, fmt: &SchoolFormat, attendance: bool) -> Vec<Stat> {
        let stat = |key: &str, value: String| Stat {
            kind: String::new(),
            label: tr.t(key),
            value,
        };
        let mut stats = Vec::new();
        if attendance {
            stats.push(stat("progress-absence", self.absence(tr, fmt)));
        }
        stats.push(stat("progress-memorization", self.mark(tr, fmt)));
        stats.push(stat("progress-repetition", self.repetition(tr, fmt)));
        stats
    }
}

pub(super) fn repeated(tr: Translator, fmt: &SchoolFormat, totals: Totals) -> String {
    if totals.assigned == 0 {
        return tr.t("progress-unassigned");
    }
    let digits = |n: u32| fmt.digits(&n.to_string());
    tr.t_args(
        "progress-repeat-value",
        &Args::new()
            .str("done", digits(totals.credited))
            .str("target", digits(totals.assigned)),
    )
}

/// The period switcher of a page.
pub(super) struct Nav {
    pub tabs: Vec<Tab>,
    /// Empty when the school has no such period.
    pub label: String,
    pub earlier: String,
    pub later: String,
}

impl Nav {
    pub(super) fn new(periods: &Periods, tr: Translator, base: &str) -> Nav {
        let (earlier, later) = periods.around(base);
        Nav {
            tabs: periods.kinds(tr, base),
            label: periods
                .current
                .as_ref()
                .map(|p| p.label.clone())
                .unwrap_or_default(),
            earlier,
            later,
        }
    }
}
