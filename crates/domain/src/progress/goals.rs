//! Goals and recognition (FR-029, FR-030), computed from the records of one pupil and period.

use std::collections::HashSet;

use super::{Coverage, Kind, Lesson, Range, State, juz};

pub const MAX_NEW_TARGET: u32 = 6214;
pub const MAX_REVISION_TARGET: u32 = 2000;

/// Passages to memorize and to revise in one period; 0 is no target.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Goals {
    pub new: u32,
    pub revision: u32,
}

/// The distinct passages recited in `range`, as `(new, revision)`.
pub fn passages<'a>(lessons: impl Iterator<Item = &'a Lesson>, range: Range) -> (u32, u32) {
    let (mut new, mut revision) = (HashSet::new(), HashSet::new());
    for l in lessons.filter(|l| range.contains(l.taught_on)) {
        let into = if l.kind == Kind::New {
            &mut new
        } else {
            &mut revision
        };
        into.insert((l.passage.from, l.passage.to));
    }
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    (count(new.len()), count(revision.len()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Award {
    Attendance,
    Juz,
    Revision,
    Flawless,
    Progress,
}

impl Award {
    pub const ALL: [Award; 5] = [
        Award::Attendance,
        Award::Juz,
        Award::Revision,
        Award::Flawless,
        Award::Progress,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Award::Attendance => "attendance",
            Award::Juz => "juz",
            Award::Revision => "revision",
            Award::Flawless => "flawless",
            Award::Progress => "progress",
        }
    }

    pub fn parse(s: &str) -> Option<Award> {
        Award::ALL.into_iter().find(|a| a.as_str() == s)
    }
}

/// What the awards of one period are decided from.
pub struct Record<'a> {
    /// Every current lesson of the pupil, newest first.
    pub lessons: &'a [&'a Lesson],
    pub range: Range,
    pub previous: Option<Range>,
    /// Days with a released register, and how many of them the pupil missed.
    pub recorded_days: u32,
    pub missed_days: u32,
    pub goals: Goals,
}

/// The juz whose every passage is memorized or mastered by the lessons before `end`.
fn known_juz(lessons: &[&Lesson], end: chrono::NaiveDate) -> Vec<u32> {
    let coverage = Coverage::new(lessons.iter().copied().filter(|l| l.taught_on < end));
    (1..=30)
        .filter(|n| juz(*n).is_some_and(|j| coverage.state(j) >= State::Memorized))
        .collect()
}

/// The awards earned in the period (FR-030).
pub fn awards(r: &Record<'_>) -> Vec<Award> {
    let (new, revision) = passages(r.lessons.iter().copied(), r.range);
    let earned = |a: &Award| match a {
        Award::Attendance => {
            r.recorded_days > 0
                && r.recorded_days.saturating_sub(r.missed_days) * 10 >= r.recorded_days * 9
        }
        // A juz counts in the period that completed it.
        Award::Juz => {
            let before = known_juz(r.lessons, r.range.from);
            known_juz(r.lessons, r.range.to)
                .iter()
                .any(|j| !before.contains(j))
        }
        Award::Revision => r.goals.revision > 0 && revision >= r.goals.revision,
        Award::Flawless => r.lessons.iter().any(|l| {
            r.range.contains(l.taught_on)
                && l.mark.is_some_and(|m| m >= 18)
                && l.errors == 0
                && l.prompts == 0
        }),
        Award::Progress => r
            .previous
            .is_some_and(|p| new > passages(r.lessons.iter().copied(), p).0),
    };
    Award::ALL.into_iter().filter(earned).collect()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::progress::{Interval, page};

    fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    fn lesson(passage: Interval, on: NaiveDate, kind: Kind, mark: u32, errors: u32) -> Lesson {
        Lesson {
            passage,
            taught_on: on,
            kind,
            mark: Some(mark),
            errors,
            prompts: 0,
            target: 0,
        }
    }

    fn december(lessons: &[&Lesson], recorded: u32, missed: u32, goals: Goals) -> Vec<Award> {
        let range = Range {
            from: day(12, 1),
            to: day(12, 31),
        };
        let previous = Some(Range {
            from: day(11, 1),
            to: day(12, 1),
        });
        awards(&Record {
            lessons,
            range,
            previous,
            recorded_days: recorded,
            missed_days: missed,
            goals,
        })
    }

    #[test]
    fn nothing_recorded_earns_nothing() {
        assert_eq!(december(&[], 0, 0, Goals::default()), []);
    }

    #[test]
    fn each_award_has_its_threshold() {
        let p = |n| page(n).unwrap();
        assert_eq!(december(&[], 10, 1, Goals::default()), [Award::Attendance]);
        assert_eq!(december(&[], 10, 2, Goals::default()), []);
        let revised = lesson(p(3), day(12, 2), Kind::Recent, 15, 0);
        assert_eq!(
            december(
                &[&revised],
                0,
                0,
                Goals {
                    new: 0,
                    revision: 1
                }
            ),
            [Award::Revision]
        );
        assert_eq!(
            december(
                &[&revised],
                0,
                0,
                Goals {
                    new: 0,
                    revision: 2
                }
            ),
            []
        );
        let clean = lesson(p(4), day(12, 3), Kind::Recent, 18, 0);
        assert_eq!(
            december(&[&clean], 0, 0, Goals::default()),
            [Award::Flawless]
        );
        let slip = lesson(p(4), day(12, 3), Kind::Recent, 20, 1);
        assert_eq!(december(&[&slip], 0, 0, Goals::default()), []);
        let new = lesson(p(5), day(12, 4), Kind::New, 15, 0);
        assert_eq!(december(&[&new], 0, 0, Goals::default()), [Award::Progress]);
        let earlier = lesson(p(6), day(11, 4), Kind::New, 15, 0);
        assert_eq!(december(&[&new, &earlier], 0, 0, Goals::default()), []);
    }

    #[test]
    fn a_juz_counts_in_the_period_that_completed_it() {
        let whole = lesson(juz(30).unwrap(), day(12, 5), Kind::Distant, 15, 0);
        assert_eq!(december(&[&whole], 0, 0, Goals::default()), [Award::Juz]);
        let before = lesson(juz(30).unwrap(), day(11, 5), Kind::Distant, 15, 0);
        assert_eq!(december(&[&whole, &before], 0, 0, Goals::default()), []);
    }
}
