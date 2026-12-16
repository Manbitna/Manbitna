//! Student progress and Qur'an learning (feature 029): passages, lessons, marks and repetitions.
//!
//! A passage is a half-open interval `[from, to)` of positions; a position is
//! `verse number × 1000 + offset`, verses numbered 1 to 6214 (data-model.md).

mod goals;
mod period;
mod units;
pub mod warsh;

pub use goals::*;
pub use period::*;
pub use units::*;

use chrono::NaiveDate;

pub const SCALE: u32 = 1000;
pub const VERSES: u32 = 6214;
pub const PAGES: u32 = 604;
pub const SURAHS: u32 = 114;
pub const MAX_MARK: u32 = 20;
/// Errors and prompts.
pub const MAX_SLIPS: u32 = 99;
pub const MAX_REPETITIONS: u32 = 999;
pub const MAX_REASON: usize = 200;
/// The teacher's feedback and home activity (FR-028).
pub const MAX_NOTE: usize = 280;

/// `[from, to)`, in positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub from: u32,
    pub to: u32,
}

impl Interval {
    fn of_verses(first: u16, after: u16) -> Interval {
        Interval {
            from: u32::from(first) * SCALE,
            to: u32::from(after) * SCALE,
        }
    }

    pub fn is_valid(self) -> bool {
        self.from >= SCALE && self.from < self.to && self.to <= (VERSES + 1) * SCALE
    }
}

/// The interval of page `n` (1 to 604).
pub fn page(n: u32) -> Option<Interval> {
    let i = usize::try_from(n.checked_sub(1)?).ok()?;
    Some(Interval::of_verses(
        *warsh::PAGE_STARTS.get(i)?,
        *warsh::PAGE_STARTS.get(i + 1)?,
    ))
}

/// The number of verses of surah `n` (1 to 114).
pub fn surah_length(n: u32) -> Option<u32> {
    let i = usize::try_from(n.checked_sub(1)?).ok()?;
    Some(u32::from(
        *warsh::SURAH_STARTS.get(i + 1)? - *warsh::SURAH_STARTS.get(i)?,
    ))
}

/// Verses `first` to `last` inclusive of one surah. `None` for a reversed or out-of-range range.
pub fn verses(surah: u32, first: u32, last: u32) -> Option<Interval> {
    let length = surah_length(surah)?;
    if first == 0 || last < first || last > length {
        return None;
    }
    let start = u32::from(warsh::SURAH_STARTS[usize::try_from(surah - 1).ok()?]);
    Some(Interval {
        from: (start + first - 1) * SCALE,
        to: (start + last) * SCALE,
    })
}

/// The page that is exactly this passage.
pub fn as_page(passage: Interval) -> Option<u32> {
    let i = warsh::PAGE_STARTS
        .binary_search(&u16::try_from(passage.from / SCALE).ok()?)
        .ok()?;
    let n = u32::try_from(i + 1).ok()?;
    (page(n) == Some(passage)).then_some(n)
}

/// One end of a passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verse {
    /// 1 to 114.
    pub surah: u32,
    pub verse: u32,
    /// The passage starts or ends inside this verse.
    pub partial: bool,
}

/// The first and the last verse a passage touches.
pub fn ends(passage: Interval) -> (Verse, Verse) {
    let at = |position: u32, partial: bool| {
        let verse = position / SCALE;
        let surah = warsh::SURAH_STARTS.partition_point(|s| u32::from(*s) <= verse);
        let start = warsh::SURAH_STARTS
            .get(surah.saturating_sub(1))
            .map_or(1, |s| u32::from(*s));
        Verse {
            surah: u32::try_from(surah).unwrap_or(1),
            verse: verse + 1 - start,
            partial,
        }
    };
    (
        at(passage.from, !passage.from.is_multiple_of(SCALE)),
        at(passage.to - 1, !passage.to.is_multiple_of(SCALE)),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    New,
    Recent,
    Distant,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::New, Kind::Recent, Kind::Distant];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::New => "new",
            Kind::Recent => "recent",
            Kind::Distant => "distant",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// A recitation or an assignment, as a teacher enters it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lesson {
    pub passage: Interval,
    pub taught_on: NaiveDate,
    pub kind: Kind,
    /// Unassessed when `None`; a real zero counts (FR-012).
    pub mark: Option<u32>,
    pub errors: u32,
    pub prompts: u32,
    /// Assigned repetitions; 0 is unassigned (FR-013).
    pub target: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LessonError {
    Passage,
    Future,
    Mark,
    Errors,
    Prompts,
    Target,
}

impl Lesson {
    pub fn validate(&self, today: NaiveDate) -> Result<(), LessonError> {
        let checks = [
            (self.passage.is_valid(), LessonError::Passage),
            (self.taught_on <= today, LessonError::Future),
            (self.mark.is_none_or(|m| m <= MAX_MARK), LessonError::Mark),
            (self.errors <= MAX_SLIPS, LessonError::Errors),
            (self.prompts <= MAX_SLIPS, LessonError::Prompts),
            (self.target <= MAX_REPETITIONS, LessonError::Target),
        ];
        checks
            .into_iter()
            .find(|(ok, _)| !ok)
            .map_or(Ok(()), |(_, e)| Err(e))
    }
}

/// The average of the entered marks in tenths, rounded half up; `None` when none were entered.
pub fn mark_average(marks: impl IntoIterator<Item = u32>) -> Option<u32> {
    let (sum, count) = marks.into_iter().fold((0, 0), |(s, c), m| (s + m, c + 1));
    (count > 0).then(|| (sum * 20 + count) / (count * 2))
}

/// Repetitions assigned and credited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub assigned: u32,
    pub credited: u32,
}

/// Credits each assignment up to its own target before summing: extra repetitions on one cannot
/// cover another (FR-013). `lessons` are `(target, completed)`.
pub fn totals(lessons: impl IntoIterator<Item = (u32, u32)>) -> Totals {
    lessons
        .into_iter()
        .fold(Totals::default(), |t, (target, done)| Totals {
            assigned: t.assigned + target,
            credited: t.credited + done.min(target),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    #[test]
    fn the_warsh_tables_are_complete_and_increasing() {
        fn increasing<T: PartialOrd>(t: &[T]) -> bool {
            t.windows(2).all(|w| w[0] < w[1])
        }
        assert_eq!(warsh::PAGE_STARTS.len(), 605);
        assert_eq!(warsh::HIZB_STARTS.len(), 61);
        assert_eq!(warsh::EIGHTH_STARTS.len(), 481);
        assert_eq!(warsh::SURAH_STARTS.len(), 115);
        assert_eq!(warsh::SURAH_NAMES.len(), 114);
        assert!(
            increasing(&warsh::PAGE_STARTS)
                && increasing(&warsh::HIZB_STARTS)
                && increasing(&warsh::EIGHTH_STARTS)
                && increasing(&warsh::SURAH_STARTS)
        );
        for table in [
            &warsh::PAGE_STARTS[..],
            &warsh::HIZB_STARTS[..],
            &warsh::SURAH_STARTS[..],
        ] {
            assert_eq!(
                (u32::from(table[0]), u32::from(table[table.len() - 1])),
                (1, VERSES + 1)
            );
        }
        assert_eq!(
            (warsh::EIGHTH_STARTS[0], warsh::EIGHTH_STARTS[480]),
            (SCALE, (VERSES + 1) * SCALE)
        );
        for (h, start) in warsh::HIZB_STARTS.iter().enumerate() {
            assert_eq!(
                warsh::EIGHTH_STARTS[h * 8],
                u32::from(*start) * SCALE,
                "hizb {}",
                h + 1
            );
        }
    }

    #[test]
    fn passages_by_page_and_by_verses() {
        assert_eq!(
            page(1),
            Some(Interval {
                from: 1000,
                to: 8000
            })
        );
        assert_eq!(page(604).map(|p| p.to), Some(6215 * SCALE));
        assert_eq!((page(0), page(605)), (None, None));
        assert_eq!(verses(1, 1, 7), page(1));
        assert_eq!(as_page(page(562).unwrap()), Some(562));
        // One verse is allowed; reversed, empty, past the surah's end and unknown surahs are not.
        assert!(verses(67, 4, 4).is_some());
        for (s, a, b) in [(67, 7, 4), (67, 0, 4), (1, 1, 8), (115, 1, 1), (0, 1, 1)] {
            assert_eq!(verses(s, a, b), None, "{s}:{a}-{b}");
        }
        let (first, last) = ends(verses(67, 4, 7).unwrap());
        assert_eq!(
            ((first.surah, first.verse), (last.surah, last.verse)),
            ((67, 4), (67, 7))
        );
        let (first, last) = ends(Interval {
            from: 1500,
            to: 8500,
        });
        assert!(first.partial && last.partial);
        assert_eq!((last.surah, last.verse), (2, 1));
    }

    #[test]
    fn lesson_limits() {
        let ok = Lesson {
            passage: page(1).unwrap(),
            taught_on: day(16),
            kind: Kind::New,
            mark: Some(0),
            errors: 99,
            prompts: 0,
            target: 999,
        };
        assert_eq!(ok.validate(day(16)), Ok(()));
        let bad = [
            (
                Lesson {
                    passage: Interval {
                        from: 2000,
                        to: 2000,
                    },
                    ..ok.clone()
                },
                LessonError::Passage,
            ),
            (
                Lesson {
                    taught_on: day(17),
                    ..ok.clone()
                },
                LessonError::Future,
            ),
            (
                Lesson {
                    mark: Some(21),
                    ..ok.clone()
                },
                LessonError::Mark,
            ),
            (
                Lesson {
                    errors: 100,
                    ..ok.clone()
                },
                LessonError::Errors,
            ),
            (
                Lesson {
                    prompts: 100,
                    ..ok.clone()
                },
                LessonError::Prompts,
            ),
            (Lesson { target: 1000, ..ok }, LessonError::Target),
        ];
        for (lesson, error) in bad {
            assert_eq!(lesson.validate(day(16)), Err(error));
        }
    }

    #[test]
    fn the_average_ignores_the_unassessed_and_keeps_zeroes() {
        assert_eq!(mark_average([]), None);
        assert_eq!(mark_average([0]), Some(0));
        assert_eq!(mark_average([19, 0]), Some(95));
        assert_eq!(mark_average([20, 20, 19]), Some(197));
    }

    #[test]
    fn extra_repetitions_of_one_assignment_cannot_cover_another() {
        assert_eq!(
            totals([(10, 15), (10, 0), (0, 4)]),
            Totals {
                assigned: 20,
                credited: 10
            }
        );
    }
}
