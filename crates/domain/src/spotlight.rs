//! Matching and ranking of the Spotlight field (feature 044, FR-007, FR-008, FR-010, FR-011).
//!
//! Pure. The caller passes only what the person may open: nothing here filters access, so nothing
//! it was not given can appear in a result, a count or a spelling suggestion.

use arabic::normalise;

#[derive(Clone, Debug)]
pub struct Record {
    /// What the person can type: the name in each script.
    pub name: String,
    /// Numbers the person may see (school number, phone), which also find it.
    pub numbers: String,
    /// The word for its kind («تلميذ»), which also matches.
    pub kind_words: String,
    /// Which tasks apply to it.
    pub kind: Kind,
    /// The pupil on screen, or the group or lesson of the current class (15 points).
    pub current: bool,
    /// A register of this record is pending (5 points on attendance tasks).
    pub pending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Student,
    Guardian,
    Staff,
    Group,
    Session,
    Receipt,
    Notice,
}

#[derive(Clone, Debug)]
pub struct Task {
    pub title: String,
    /// Synonyms, space separated.
    pub aliases: String,
    /// `None` for a school task or a page.
    pub target: Option<Kind>,
    /// A page to open rather than something to do.
    pub page: bool,
    pub attendance: bool,
}

#[derive(Default)]
pub struct Input {
    pub records: Vec<Record>,
    /// In the role's preferred order, which is also the order of the idle shortcuts.
    pub tasks: Vec<Task>,
}

/// Higher is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Idle,
    Partial,
    Prefix,
    Exact,
}

/// The order of rows gathered under several roles (044 FR-023). `roles[0]` is the active role; a row is
/// its tier and, for a page, its id, so that a page two roles share is listed once. Higher tiers come
/// first, then the active role, then each role's own order. Returns `(role, row)` pairs.
pub fn merge(roles: &[Vec<(Tier, Option<&str>)>]) -> Vec<(usize, usize)> {
    let mut pages = std::collections::HashSet::new();
    let mut out: Vec<(Tier, usize, usize)> = Vec::new();
    for (role, rows) in roles.iter().enumerate() {
        for (row, (tier, page)) in rows.iter().enumerate() {
            if page.is_none_or(|p| pages.insert(p)) {
                out.push((*tier, role, row));
            }
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.0));
    out.into_iter().map(|(_, role, row)| (role, row)).collect()
}

#[derive(Clone, Debug)]
pub struct Ranked {
    pub record: Option<usize>,
    pub task: Option<usize>,
    pub tier: Tier,
    pub score: u16,
}

const EXACT: u16 = 50;
const ALIAS: u16 = 46;
const PREFIX: u16 = 41;
const CONTAINED: u16 = 30;
const INFERRED_CAP: u16 = 39;

pub fn words(text: &str) -> Vec<String> {
    normalise(text).split_whitespace().map(str::to_owned).collect()
}

/// A text already cut into normalised words.
struct Text {
    label: Vec<String>,
    aliases: Vec<String>,
}

impl Text {
    fn new(label: &str, aliases: &str) -> Text {
        Text { label: words(label), aliases: words(aliases) }
    }

    fn direct(&self, w: &str) -> u16 {
        if self.label.iter().any(|t| t == w) {
            EXACT
        } else if self.aliases.iter().any(|t| t == w) {
            ALIAS
        } else if self.label.iter().any(|t| t.starts_with(w)) {
            PREFIX
        } else if self.label.iter().chain(&self.aliases).any(|t| t.contains(w)) {
            CONTAINED
        } else {
            0
        }
    }

    /// [`Text::direct`], also without an attached «ل» («لأولياء», «للثالثة»).
    fn strength(&self, w: &str) -> u16 {
        match self.direct(w) {
            0 => unprefixed(w).map_or(0, |bare| self.direct(&bare)),
            found => found,
        }
    }
}

/// `w` without the preposition «ل», when what is left is still a word.
fn unprefixed(w: &str) -> Option<String> {
    let rest = w.strip_prefix('ل')?;
    // «لل…» is «ل» + «ال…», whose alef is not written.
    let bare = match rest.strip_prefix('ل') {
        Some(tail) => format!("ال{tail}"),
        None => rest.to_owned(),
    };
    (bare.chars().count() >= 3).then_some(bare)
}

/// Every permitted match, best first. An empty query gives the shortcuts: tasks only.
pub fn rank(query: &str, input: &Input) -> Vec<Ranked> {
    let typed = words(query);
    let records: Vec<Text> = input.records.iter().map(|r| Text::new(&format!("{} {}", r.name, r.numbers), &r.kind_words)).collect();
    let tasks: Vec<Text> = input.tasks.iter().map(|t| Text::new(&t.title, &t.aliases)).collect();
    let mut out = Vec::new();
    let mut offer = |record: Option<usize>, task: Option<usize>, values: &[u16], inferred: bool| {
        let r = record.map(|i| &input.records[i]);
        let t = task.map(|i| &input.tasks[i]);
        let text = if values.is_empty() {
            0
        } else {
            let n = values.len() as u16;
            (values.iter().sum::<u16>() + n / 2) / n
        };
        let intent = match (values.is_empty(), inferred) {
            (true, _) => 0,
            (false, true) => 10,
            (false, false) => 20,
        };
        let context = if r.is_some_and(|r| r.current) { 15 } else { 0 };
        let urgency = if r.is_some_and(|r| r.pending) && t.is_some_and(|t| t.attendance) { 5 } else { 0 };
        let tier = if values.is_empty() {
            Tier::Idle
        } else if inferred {
            Tier::Partial
        } else if values.iter().all(|v| *v == EXACT) {
            Tier::Exact
        } else if values.iter().all(|v| *v >= PREFIX) {
            Tier::Prefix
        } else {
            Tier::Partial
        };
        out.push(Ranked { record, task, tier, score: text + intent + context + urgency });
    };

    for (i, text) in records.iter().enumerate() {
        if typed.is_empty() {
            break;
        }
        let values: Vec<u16> = typed.iter().map(|w| text.strength(w)).collect();
        // The kind word alone («تلميذ») lists nobody: one word must be in the name.
        if values.iter().all(|v| *v > 0) && typed.iter().any(|w| named(text, w)) {
            offer(Some(i), None, &values, false);
        }
    }
    for (j, task) in input.tasks.iter().enumerate() {
        let verbs: Vec<u16> = typed.iter().map(|w| tasks[j].strength(w)).collect();
        let targets = || input.records.iter().enumerate().filter(move |(_, r)| Some(r.kind) == task.target);
        if verbs.iter().all(|v| *v > 0) {
            let current = targets().find(|(_, r)| r.current).map(|(i, _)| i);
            offer(current, Some(j), &verbs, false);
            continue;
        }
        for (i, _) in targets() {
            let names: Vec<u16> = typed.iter().map(|w| if named(&records[i], w) { records[i].strength(w) } else { 0 }).collect();
            let values: Vec<u16> = verbs.iter().zip(&names).map(|(v, n)| (*v).max(*n)).collect();
            if names.iter().all(|n| *n == 0) || values.contains(&0) {
                continue;
            }
            if verbs.iter().any(|v| *v > 0) {
                offer(Some(i), Some(j), &values, false);
            } else {
                let capped: Vec<u16> = names.iter().map(|n| (*n).min(INFERRED_CAP)).collect();
                offer(Some(i), Some(j), &capped, true);
            }
        }
    }

    out.sort_by(|a, b| {
        b.tier
            .cmp(&a.tier)
            .then(b.score.cmp(&a.score))
            .then(a.task.is_some().cmp(&b.task.is_some()))
            // Idle shortcuts and equal tasks keep the role's order; then names, then position.
            .then_with(|| a.task.cmp(&b.task))
            .then_with(|| {
                let name = |r: &Ranked| r.record.map(|i| normalise(&input.records[i].name));
                name(a).cmp(&name(b))
            })
            .then(a.record.cmp(&b.record))
    });
    out
}

fn named(text: &Text, w: &str) -> bool {
    let inside = |w: &str| text.label.iter().any(|t| t.contains(w));
    inside(w) || unprefixed(w).is_some_and(|bare| inside(&bare))
}

/// The query with one misspelt word replaced, to offer when nothing matches as typed (FR-008).
/// Only words of four letters or more without digits are corrected.
pub fn suggestion(query: &str, input: &Input) -> Option<String> {
    if !rank(query, input).is_empty() {
        return None;
    }
    let vocabulary = input
        .records
        .iter()
        .map(|r| r.name.as_str())
        .chain(input.tasks.iter().flat_map(|t| [t.title.as_str(), t.aliases.as_str()]))
        .flat_map(str::split_whitespace);
    let typed: Vec<&str> = query.split_whitespace().collect();
    for (i, word) in typed.iter().enumerate() {
        let w = normalise(word);
        if w.chars().count() < 4 || w.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        for candidate in vocabulary.clone() {
            if one_edit(&w, &normalise(candidate)) {
                let mut fixed = typed.clone();
                fixed[i] = candidate;
                let fixed = fixed.join(" ");
                if !rank(&fixed, input).is_empty() {
                    return Some(fixed);
                }
            }
        }
    }
    None
}

/// One insertion, deletion, substitution or swap of neighbours apart.
fn one_edit(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    match (a.len(), b.len()) {
        (0, 1) | (1, 0) => true,
        (x, y) if x == y && x > 0 => a[1..] == b[1..] || (x > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]),
        (x, y) if x == y + 1 => a[1..] == *b,
        (x, y) if y == x + 1 => *a == b[1..],
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pupil(name: &str, current: bool) -> Record {
        Record { name: name.into(), numbers: String::new(), kind_words: "تلميذ".into(), kind: Kind::Student, current, pending: current }
    }

    fn task(title: &str, aliases: &str, attendance: bool) -> Task {
        Task { title: title.into(), aliases: aliases.into(), target: Some(Kind::Student), page: false, attendance }
    }

    /// The two-class fixture of SC-007.
    fn two_classes(active_first: bool) -> Input {
        Input {
            records: vec![pupil("مَرْيَم بن سالم", active_first), pupil("مريم منصوري", !active_first)],
            tasks: vec![task("تسجيل غياب", "غايب absence", true), task("إضافة ملاحظة", "سلوك", false)],
        }
    }

    fn top(query: &str, input: &Input) -> (Option<usize>, Option<usize>, u16) {
        let r = &rank(query, input)[0];
        (r.record, r.task, r.score)
    }

    #[test]
    fn several_roles_merge_by_tier_then_the_active_one_with_shared_pages_once() {
        let teacher = vec![(Tier::Partial, None), (Tier::Partial, Some("page:calendar"))];
        let parent = vec![(Tier::Exact, None), (Tier::Partial, Some("page:calendar")), (Tier::Partial, None)];
        assert_eq!(merge(&[teacher, parent]), vec![(1, 0), (0, 0), (0, 1), (1, 2)]);
    }

    #[test]
    fn switching_the_active_class_reverses_the_two_absences() {
        for first in [true, false] {
            let got = rank("غياب مريم", &two_classes(first));
            let records: Vec<_> = got.iter().map(|r| (r.record, r.score)).collect();
            let (a, b) = if first { (0, 1) } else { (1, 0) };
            // Without the usage points of stage 3: 98 and 78 less the eight for use.
            assert_eq!(records, vec![(Some(a), 90), (Some(b), 70)]);
        }
    }

    #[test]
    fn a_visible_number_finds_its_holder() {
        let mut input = two_classes(true);
        input.records[1].numbers = "+213550112233".into();
        assert_eq!(rank("112233", &input)[0].record, Some(1));
    }

    #[test]
    fn either_order_and_letter_variants_open_the_same_draft() {
        let input = two_classes(true);
        assert_eq!(top("ملاحظة مريم بن سالم", &input), top("مريم بن سالم ملاحظه", &input));
        assert_eq!(top("مريم بن سالم ملاحظه", &input).1, Some(1));
        assert_eq!(top("absence منصوري", &input).0, Some(1));
    }

    #[test]
    fn a_name_alone_lists_people_before_the_tasks_it_implies() {
        let got = rank("مريم", &two_classes(true));
        assert!(got[..2].iter().all(|r| r.task.is_none()));
        assert!(got[2..].iter().all(|r| r.task.is_some() && r.tier == Tier::Partial));
    }

    #[test]
    fn an_unmatched_word_is_never_dropped() {
        assert!(rank("غياب مريم سمير", &two_classes(true)).is_empty());
    }

    #[test]
    fn idle_lists_tasks_in_role_order_with_the_current_target() {
        let got = rank("", &two_classes(false));
        assert_eq!(got.iter().map(|r| (r.task, r.record)).collect::<Vec<_>>(), vec![(Some(0), Some(1)), (Some(1), Some(1))]);
    }

    #[test]
    fn one_letter_off_is_proposed_not_applied() {
        let input = two_classes(true);
        assert!(rank("منصوزي", &input).is_empty());
        assert_eq!(suggestion("منصوزي", &input).as_deref(), Some("منصوري"));
        assert_eq!(suggestion("مريم", &input), None);
        assert_eq!(suggestion("١٢٣٤", &input), None);
        assert!(one_edit("abcd", "abdc") && one_edit("abcd", "abc") && !one_edit("abcd", "abef"));
    }

    #[test]
    fn an_attached_preposition_is_read_through() {
        let input = Input {
            records: vec![Record { name: "الثالثة أ".into(), numbers: String::new(), kind_words: "فوج".into(), kind: Kind::Group, current: false, pending: false }],
            tasks: vec![Task { title: "مراسلة الأولياء".into(), aliases: "رسالة".into(), target: Some(Kind::Group), page: false, attendance: false }],
        };
        assert_eq!(rank("رسالة لأولياء للثالثة", &input).len(), 1);
    }
}
