//! Learning units (FR-017 to FR-019) and passage states (FR-006). Every unit is found by binary search
//! in the Warsh tables, so a request never partitions the whole book to find one passage.

use chrono::NaiveDate;

use super::{Interval, Kind, Lesson, SCALE, VERSES, warsh};

/// وحدة التعلّم. The number is what `progress_preferences.unit` stores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    Surah,
    Verses,
    #[default]
    Page,
    Eighth,
    Quarter,
    Half,
    Hizb,
}

impl Unit {
    pub const ALL: [Unit; 7] = [Unit::Surah, Unit::Verses, Unit::Page, Unit::Eighth, Unit::Quarter, Unit::Half, Unit::Hizb];

    pub fn as_str(self) -> &'static str {
        match self {
            Unit::Surah => "surah",
            Unit::Verses => "verses",
            Unit::Page => "page",
            Unit::Eighth => "eighth",
            Unit::Quarter => "quarter",
            Unit::Half => "half",
            Unit::Hizb => "hizb",
        }
    }

    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn from_number(n: u32) -> Option<Unit> {
        Unit::ALL.get(usize::try_from(n).ok()?).copied()
    }

    /// Eighths in one unit of the hizb divisions.
    fn eighths(self) -> Option<usize> {
        match self {
            Unit::Eighth => Some(1),
            Unit::Quarter => Some(2),
            Unit::Half => Some(4),
            Unit::Hizb => Some(8),
            _ => None,
        }
    }
}

/// The longest surah: a longer group would be the whole surah anyway.
pub const MAX_GROUP: u32 = 286;

/// A unit and, for verse groups, how many verses it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preference {
    pub unit: Unit,
    pub size: u32,
}

impl Default for Preference {
    /// A pupil with no setting uses a page; age never decides (FR-017).
    fn default() -> Self {
        Preference { unit: Unit::Page, size: 3 }
    }
}

const END: u32 = (VERSES + 1) * SCALE;

/// The index of the entry of `table` that covers `at`.
fn cover<T: Copy + Into<u32>>(table: &[T], at: u32) -> usize {
    table.partition_point(|s| (*s).into() <= at).saturating_sub(1)
}

fn verses_of<const N: usize>(table: &[u16; N], i: usize) -> Interval {
    Interval::of_verses(table[i], table[i + 1])
}

impl Preference {
    /// The unit that holds `position`. A position past the book gives the last unit.
    pub fn containing(self, position: u32) -> Interval {
        let position = position.clamp(SCALE, END - 1);
        let verse = position / SCALE;
        if let Some(step) = self.unit.eighths() {
            let first = cover(&warsh::EIGHTH_STARTS, position) / step * step;
            return Interval { from: warsh::EIGHTH_STARTS[first], to: warsh::EIGHTH_STARTS[first + step] };
        }
        if self.unit == Unit::Page {
            return verses_of(&warsh::PAGE_STARTS, cover(&warsh::PAGE_STARTS, verse));
        }
        let surah = cover(&warsh::SURAH_STARTS, verse);
        if self.unit == Unit::Surah {
            return verses_of(&warsh::SURAH_STARTS, surah);
        }
        let (start, end) = (u32::from(warsh::SURAH_STARTS[surah]), u32::from(warsh::SURAH_STARTS[surah + 1]));
        let size = self.size.clamp(1, MAX_GROUP);
        let from = start + (verse - start) / size * size;
        Interval { from: from * SCALE, to: (from + size).min(end) * SCALE }
    }

    /// The units that touch `interval`, in order. The first may start before it: a unit that crosses a
    /// hizb is reachable from both.
    pub fn units(self, interval: Interval) -> impl Iterator<Item = Interval> {
        let first = (interval.from < interval.to).then(|| self.containing(interval.from));
        std::iter::successors(first, move |u| (u.to < interval.to.min(END)).then(|| self.containing(u.to)))
    }

    /// Whether `passage` is exactly one unit.
    pub fn is_unit(self, passage: Interval) -> bool {
        self.containing(passage.from) == passage
    }

    /// The unit that follows `passage`; `None` at the end of the book.
    pub fn after(self, passage: Interval) -> Option<Interval> {
        (passage.to < END).then(|| self.containing(passage.to))
    }

    /// The unit that ends before `passage`, or at its start; `None` at the beginning of the book.
    pub fn before(self, passage: Interval) -> Option<Interval> {
        (passage.from > SCALE).then(|| self.containing(passage.from - 1))
    }
}

/// The passage to propose after `history`, newest first (FR-034): the unit after the latest new passage,
/// in the direction of the last two different ones. Short surahs are often memorised backwards.
pub fn next_passage<'a>(history: impl Iterator<Item = &'a Lesson>, preference: Preference) -> Option<Interval> {
    let mut fresh = history.filter(|l| l.kind == Kind::New).map(|l| l.passage);
    let latest = fresh.next()?;
    match fresh.find(|p| p.from != latest.from) {
        Some(earlier) if latest.from < earlier.from => preference.before(latest),
        _ => preference.after(latest),
    }
}

/// The new passage to propose: the next one after what was recited, or the one where the pupil starts
/// (061 FR-033).
pub fn suggested<'a>(history: impl Iterator<Item = &'a Lesson>, preference: Preference, start: Option<u32>) -> Option<Interval> {
    next_passage(history, preference).or_else(|| start.map(|at| preference.containing(at)))
}

/// Hizb `n` (1 to 60).
pub fn hizb(n: u32) -> Option<Interval> {
    let i = usize::try_from(n.checked_sub(1)?).ok()?;
    Some(Interval::of_verses(*warsh::HIZB_STARTS.get(i)?, *warsh::HIZB_STARTS.get(i + 1)?))
}

/// Juz `n` (1 to 30): two hizb.
pub fn juz(n: u32) -> Option<Interval> {
    Some(Interval { from: hizb(n.checked_mul(2)?.checked_sub(1)?)?.from, to: hizb(n * 2)?.to })
}

/// The hizb (1 to 60) that holds `position`.
pub fn hizb_of(position: u32) -> u32 {
    u32::try_from(cover(&warsh::HIZB_STARTS, position / SCALE) + 1).unwrap_or(1).min(60)
}

/// The index (0 to 479) of the eighth that holds `position`.
pub fn eighth_of(position: u32) -> usize {
    cover(&warsh::EIGHTH_STARTS, position).min(warsh::EIGHTH_STARTS.len() - 2)
}

/// Both ends are a verse start or a boundary between eighths: the only places a passage is cut.
pub fn on_boundaries(passage: Interval) -> bool {
    let ok = |p: u32| p.is_multiple_of(SCALE) || warsh::EIGHTH_STARTS.binary_search(&p).is_ok();
    passage.is_valid() && ok(passage.from) && ok(passage.to)
}

/// Whether a passage sent as positions is one a teacher could pick: a unit of the reference, or whole
/// verses of one surah. A group never continues into another surah.
pub fn is_passage(passage: Interval) -> bool {
    let unit = |unit| Preference { unit, size: 1 }.is_unit(passage);
    let one_surah = || {
        let (first, last) = super::ends(passage);
        first.surah == last.surah && !first.partial && !last.partial
    };
    on_boundaries(passage)
        && ([Unit::Surah, Unit::Page, Unit::Eighth, Unit::Quarter, Unit::Half, Unit::Hizb].into_iter().any(unit) || one_surah())
}

/// What a map shows for a passage (FR-006), from worst to best after `Untouched`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Untouched,
    Learning,
    NeedsRevision,
    Memorized,
    Mastered,
}

impl State {
    pub const ALL: [State; 5] = [State::Untouched, State::Learning, State::NeedsRevision, State::Memorized, State::Mastered];

    pub fn as_str(self) -> &'static str {
        match self {
            State::Untouched => "untouched",
            State::Learning => "learning",
            State::NeedsRevision => "revision",
            State::Memorized => "memorized",
            State::Mastered => "mastered",
        }
    }
}

/// The latest entry that says something about a part of the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub state: State,
    pub mark: Option<u32>,
    pub errors: u32,
    pub prompts: u32,
    pub taught_on: NaiveDate,
}

impl Evidence {
    /// An entry with no mark, error or prompt is not an assessment: the passage is being learned.
    pub fn of(l: &Lesson) -> Evidence {
        let state = match l.mark {
            _ if l.errors > 1 => State::NeedsRevision,
            Some(m) if m < 14 => State::NeedsRevision,
            Some(m) if m >= 18 => State::Mastered,
            Some(_) => State::Memorized,
            None => State::Learning,
        };
        Evidence { state, mark: l.mark, errors: l.errors, prompts: l.prompts, taught_on: l.taught_on }
    }

    fn assessed(l: &Lesson) -> bool {
        l.mark.is_some() || l.errors > 0 || l.prompts > 0
    }

    /// Errors weigh most, then prompts, then days since the recitation (FR-006).
    pub fn revision_priority(&self, today: NaiveDate) -> i64 {
        i64::from(self.errors) * 5 + i64::from(self.prompts) * 2 + (today - self.taught_on).num_days()
    }
}

/// Which entry covers each part of the book, as disjoint segments in order.
#[derive(Debug, Default)]
pub struct Coverage(Vec<(Interval, Evidence)>);

impl Coverage {
    /// `lessons` are newest first. A repetition assignment never hides an earlier assessment.
    pub fn new<'a>(lessons: impl Iterator<Item = &'a Lesson> + Clone) -> Coverage {
        let mut coverage = Coverage::default();
        let assessed = lessons.clone().filter(|l| Evidence::assessed(l));
        for l in assessed.chain(lessons.filter(|l| !Evidence::assessed(l))) {
            coverage.paint(l.passage, Evidence::of(l));
        }
        coverage
    }

    /// Fills the parts of `passage` that nothing covers yet.
    fn paint(&mut self, passage: Interval, evidence: Evidence) {
        let mut at = passage.from;
        let mut i = self.0.partition_point(|(s, _)| s.to <= at);
        while at < passage.to {
            let next = self.0.get(i).map(|(s, _)| *s);
            match next {
                Some(s) if s.from <= at => at = s.to,
                _ => {
                    let to = next.map_or(passage.to, |s| s.from.min(passage.to));
                    self.0.insert(i, (Interval { from: at, to }, evidence));
                    at = to;
                }
            }
            i += 1;
        }
    }

    fn touching(&self, passage: Interval) -> impl Iterator<Item = &(Interval, Evidence)> {
        let first = self.0.partition_point(|(s, _)| s.to <= passage.from);
        self.0[first..].iter().take_while(move |(s, _)| s.from < passage.to)
    }

    /// The worst part wins, and a passage only partly covered is being learned.
    pub fn state(&self, passage: Interval) -> State {
        let (mut reached, mut whole, mut worst) = (passage.from, true, None::<State>);
        for (segment, evidence) in self.touching(passage) {
            whole &= segment.from <= reached;
            reached = segment.to;
            worst = Some(worst.map_or(evidence.state, |w| w.min(evidence.state)));
        }
        match worst {
            None => State::Untouched,
            Some(_) if !whole || reached < passage.to => State::Learning,
            Some(state) => state,
        }
    }

    /// The latest entry inside the passage.
    pub fn latest(&self, passage: Interval) -> Option<Evidence> {
        self.touching(passage).map(|(_, e)| *e).max_by_key(|e| e.taught_on)
    }

    /// The units that hold at least one covered part, each once.
    pub fn units(&self, preference: Preference) -> Vec<Interval> {
        let mut units: Vec<Interval> = self.0.iter().flat_map(|(s, _)| preference.units(*s)).collect();
        units.dedup();
        units
    }
}

/// Where a unit's repetitions stand (FR-015).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Repetition {
    Unassigned,
    Pending,
    Partial,
    Complete,
}

impl Repetition {
    pub const ALL: [Repetition; 4] = [Repetition::Unassigned, Repetition::Pending, Repetition::Partial, Repetition::Complete];

    pub fn of(totals: super::Totals) -> Repetition {
        match (totals.assigned, totals.credited) {
            (0, _) => Repetition::Unassigned,
            (_, 0) => Repetition::Pending,
            (a, c) if c < a => Repetition::Partial,
            _ => Repetition::Complete,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Repetition::Unassigned => "unassigned",
            Repetition::Pending => "pending",
            Repetition::Partial => "partial",
            Repetition::Complete => "complete",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Kind, Totals, page, totals, verses};
    use super::*;

    fn preference(unit: Unit) -> Preference {
        Preference { unit, size: 3 }
    }

    fn lesson(day: u32, passage: Interval, mark: Option<u32>, errors: u32) -> Lesson {
        let taught_on = NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        Lesson { passage, taught_on, kind: Kind::New, mark, errors, prompts: 0, target: 0 }
    }

    /// SC-008: all seven choices cover verses 1 to 6214 without gaps, short final groups included.
    #[test]
    fn every_unit_tiles_the_whole_book() {
        let sizes = [1, 3, 7, 286].map(|size| Preference { unit: Unit::Verses, size });
        for p in Unit::ALL.map(preference).into_iter().chain(sizes) {
            let mut at = SCALE;
            for u in p.units(Interval { from: SCALE, to: END }) {
                assert_eq!(u.from, at, "{p:?}");
                assert!(u.to > u.from && p.is_unit(u), "{p:?} {u:?}");
                assert!(p.containing(u.to - 1) == u, "{p:?} {u:?}");
                at = u.to;
            }
            assert_eq!(at, END, "{p:?}");
        }
        let count = |unit| preference(unit).units(Interval { from: SCALE, to: END }).count();
        assert_eq!([Unit::Surah, Unit::Page, Unit::Eighth, Unit::Quarter, Unit::Half, Unit::Hizb].map(count), [114, 604, 480, 240, 120, 60]);
    }

    #[test]
    fn verse_groups_and_surahs_never_cross_a_surah() {
        for p in [preference(Unit::Surah), Preference { unit: Unit::Verses, size: 7 }] {
            for u in p.units(Interval { from: SCALE, to: END }) {
                let surah = |verse: u32| warsh::SURAH_STARTS.partition_point(|s| u32::from(*s) <= verse);
                assert_eq!(surah(u.from / SCALE), surah(u.to / SCALE - 1), "{p:?} {u:?}");
            }
        }
        // Al-Mulk has 31 verses in this reference's count or fewer: the last group stops at its end.
        let groups: Vec<Interval> = Preference { unit: Unit::Verses, size: 7 }.units(verses(1, 1, 7).unwrap()).collect();
        assert_eq!(groups, [verses(1, 1, 7).unwrap()]);
        let last = Preference { unit: Unit::Verses, size: 5 }.containing(7 * SCALE);
        assert_eq!(last, verses(1, 6, 7).unwrap());
    }

    #[test]
    fn juz_and_hizb_cover_the_book() {
        assert_eq!((juz(1).unwrap().from, juz(30).unwrap().to), (SCALE, END));
        assert_eq!((juz(0), juz(31), hizb(0), hizb(61)), (None, None, None, None));
        for n in 1..=60 {
            let h = hizb(n).unwrap();
            assert_eq!((hizb_of(h.from), hizb_of(h.to - 1)), (n, n));
            // The list of a hizb starts with the unit that holds its first verse.
            assert!(preference(Unit::Page).units(h).next().unwrap().from <= h.from);
        }
    }

    #[test]
    fn boundaries_are_verse_starts_or_eighths() {
        assert!(on_boundaries(page(5).unwrap()));
        assert!(on_boundaries(preference(Unit::Eighth).containing(91_151)));
        assert!(!on_boundaries(Interval { from: 1500, to: 3000 }));
        assert!(!on_boundaries(Interval { from: 3000, to: 3000 }));
    }

    #[test]
    fn a_picked_passage_is_a_unit_or_verses_of_one_surah() {
        for unit in Unit::ALL {
            assert!(is_passage(preference(unit).containing(91_151)), "{unit:?}");
        }
        assert!(is_passage(verses(67, 4, 7).unwrap()));
        assert!(!is_passage(Interval { from: 2000, to: 300_000 }), "it crosses surahs");
        assert!(!is_passage(Interval { from: 1500, to: 2500 }));
    }

    #[test]
    fn passage_states() {
        let p = page(562).unwrap();
        let state = |lessons: &[Lesson], at| Coverage::new(lessons.iter()).state(at);
        for (mark, errors, expected) in [
            (Some(13), 0, State::NeedsRevision),
            (Some(14), 0, State::Memorized),
            (Some(14), 2, State::NeedsRevision),
            (Some(18), 1, State::Mastered),
            (Some(20), 2, State::NeedsRevision),
            (None, 0, State::Learning),
        ] {
            assert_eq!(state(&[lesson(1, p, mark, errors)], p), expected, "{mark:?} {errors}");
        }
        assert_eq!(state(&[], p), State::Untouched);
        // Newest first: the later mark wins, and a later repetition assignment hides nothing.
        let history = [lesson(3, p, None, 0), lesson(2, p, Some(19), 0), lesson(1, p, Some(10), 0)];
        assert_eq!(state(&history, p), State::Mastered);
        // A larger unit needs its whole range; a partly assessed one is being learned.
        let larger = Interval { from: p.from, to: page(563).unwrap().to };
        assert_eq!(state(&history, larger), State::Learning);
        let both = [lesson(2, page(563).unwrap(), Some(15), 0), lesson(1, p, Some(19), 0)];
        assert_eq!(state(&both, larger), State::Memorized);
        // A newer part inside an older whole replaces only that part.
        let inner = verses(2, 1, 1).unwrap();
        let page2 = Preference::default().containing(inner.from);
        let mixed = [lesson(2, inner, Some(8), 0), lesson(1, page2, Some(20), 0)];
        assert_eq!(state(&mixed, page2), State::NeedsRevision);
        assert_eq!(state(&mixed, inner), State::NeedsRevision);
        assert_eq!(Coverage::new(mixed.iter()).units(Preference::default()), [page2]);
    }

    /// FR-034: the direction of the last two different new passages, and nothing without history or past
    /// either end of the book.
    #[test]
    fn the_next_passage_follows_the_direction_of_the_last_two() {
        let next = |p: Preference, passages: &[Interval]| {
            let history: Vec<Lesson> = passages.iter().map(|i| lesson(1, *i, None, 0)).collect();
            next_passage(history.iter(), p)
        };
        let by_page = |pages: &[u32]| next(Preference::default(), &pages.iter().map(|n| page(*n).unwrap()).collect::<Vec<_>>());
        assert_eq!(by_page(&[]), None);
        assert_eq!(by_page(&[5]), page(6), "one lesson goes forward");
        assert_eq!(by_page(&[5, 4]), page(6));
        assert_eq!(by_page(&[5, 6]), page(4));
        assert_eq!(by_page(&[5, 5, 6]), page(4), "a repeated passage says nothing of the direction");
        assert_eq!((by_page(&[604, 603]), by_page(&[1, 2])), (None, None));

        let surah = |n: u32| preference(Unit::Surah).containing(u32::from(warsh::SURAH_STARTS[n as usize - 1]) * SCALE);
        assert_eq!(next(preference(Unit::Surah), &[surah(112), surah(113)]), Some(surah(111)));
        // The unit changed since: the one that holds what comes next.
        let eighth = preference(Unit::Eighth);
        assert_eq!(next(eighth, &[page(5).unwrap()]), Some(eighth.containing(page(6).unwrap().from)));

        // Only new passages count, wherever the revision was.
        let revision = Lesson { kind: Kind::Recent, ..lesson(2, page(300).unwrap(), None, 0) };
        assert_eq!(next_passage([revision, lesson(1, page(5).unwrap(), None, 0)].iter(), Preference::default()), page(6));
    }

    #[test]
    fn repetition_states() {
        let of = |pairs: &[(u32, u32)]| Repetition::of(totals(pairs.iter().copied()));
        assert_eq!([of(&[]), of(&[(10, 0)]), of(&[(10, 5)]), of(&[(10, 12)])], Repetition::ALL);
        assert_eq!(Repetition::of(Totals { assigned: 0, credited: 0 }), Repetition::Unassigned);
    }
}
