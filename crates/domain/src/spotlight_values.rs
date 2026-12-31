//! The values typed into the Spotlight field (feature 044 stage 2): a date (FR-013), an amount
//! (FR-015) and the recipients of a message (FR-017), and the time of a lesson (066 FR-042).
//!
//! Pure, with a fixed `today`: the caller passes the school's day, its currency's minor units and the
//! words of the person's language. Each value comes back with the query without it and, when it can
//! be read more than one way, one replacement query per reading, so a client edits a value by putting
//! a query in the field and never parses anything. Nothing is guessed and nothing typed is dropped:
//! what is not a value stays in [`Read::rest`] for matching.

use std::collections::HashSet;
use std::ops::Range;

use arabic::normalise;
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};

use crate::inbox::GroupRecipients;
use crate::money::{self, MoneyError};

/// The words that mark a value, space separated as the Fluent catalogue holds them.
#[derive(Clone, Debug, Default)]
pub struct Words {
    pub yesterday: String,
    pub today: String,
    pub tomorrow: String,
    /// The names of each month, January first. A name may be two words («كانون الثاني»).
    pub months: Vec<Vec<String>>,
    /// The school's currency, which an amount may carry.
    pub currency: String,
    /// Any other currency: refused, never converted.
    pub other_currency: String,
    /// Words that make a number an amount; empty when the person records no payment.
    pub payment: String,
    /// Words that make recipient words count; empty when the person writes no message.
    pub message: String,
    /// Words that make a time count; empty when the person has no task that takes one.
    pub lesson: String,
    /// The names of each day of the week, Monday first; read only beside a lesson word.
    pub weekdays: Vec<String>,
    pub guardians: String,
    pub students: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Date {
    On(NaiveDate),
    /// Not a day of the calendar (31/2).
    Invalid,
    /// A day and month without a year that is closer in the neighbouring year: this year's, then that one.
    Year(NaiveDate, NaiveDate),
    /// More than one date, in typed order.
    Two(Vec<NaiveDate>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Time {
    At(NaiveTime),
    /// Not a time of the day (25:00).
    Invalid,
    /// More than one time, in typed order.
    Two(Vec<NaiveTime>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Amount {
    /// In the currency's minor unit.
    Minor(i64),
    Zero,
    Negative,
    /// More decimals than the currency has.
    Precision,
    /// Does not fit.
    Range,
    /// Another currency than the school's.
    Currency,
    /// A comma that may group thousands or mark decimals: grouped, then decimal.
    Separator(i64, i64),
    /// More than one number, in typed order.
    Two(Vec<i64>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value<T> {
    pub value: T,
    /// The value as typed, for a label that cannot say more («31/2»).
    pub typed: String,
    /// The query without the value.
    pub without: String,
    /// One replacement query per reading of `Year`, `Two` or `Separator`, in the same order.
    pub choices: Vec<String>,
    /// The tokens of the query the value took.
    pub tokens: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    /// The query without the values, for matching names and tasks.
    pub rest: String,
    pub date: Option<Value<Date>>,
    pub time: Option<Value<Time>>,
    pub amount: Option<Value<Amount>>,
    pub recipients: Option<Value<GroupRecipients>>,
    /// The token of the first message word, where [`with_recipients`] adds the recipients.
    pub message: Option<usize>,
}

fn set(words: &str) -> HashSet<String> {
    normalise(words).split_whitespace().map(str::to_owned).collect()
}

/// The query with the tokens `drop` removed and `put` written in place of one token.
fn rebuild(tokens: &[&str], drop: &[usize], put: Option<(usize, &str)>) -> String {
    tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| !drop.contains(i))
        .map(|(i, t)| match put {
            Some((at, text)) if at == i => text,
            _ => t,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reads the values of `query` on `today`, for a currency with `minor_units` decimals.
pub fn read(query: &str, today: NaiveDate, minor_units: u8, words: &Words) -> Read {
    let tokens: Vec<&str> = query.split_whitespace().collect();
    let norm: Vec<String> = tokens.iter().map(|t| normalise(t)).collect();
    let mut taken: Vec<usize> = Vec::new();

    let date = read_date(&tokens, &norm, today, words, &mut taken);
    let time = read_time(&tokens, &norm, words, &mut taken);
    let amount = read_amount(&tokens, &norm, minor_units, words, &mut taken);
    let (recipients, message) = read_recipients(&tokens, &norm, words, &mut taken);
    Read { rest: rebuild(&tokens, &taken, None), date, time, amount, recipients, message }
}

fn read_date(tokens: &[&str], norm: &[String], today: NaiveDate, words: &Words, taken: &mut Vec<usize>) -> Option<Value<Date>> {
    let relative = [(set(&words.yesterday), -1), (set(&words.today), 0), (set(&words.tomorrow), 1)];
    let months: Vec<Vec<Vec<String>>> =
        words.months.iter().map(|names| names.iter().map(|n| normalise(n).split_whitespace().map(str::to_owned).collect()).collect()).collect();
    // «الأربعاء» is a day only beside a lesson word, as a time is: it may be a name.
    let lesson = set(&words.lesson);
    let weekdays: Vec<HashSet<String>> = if norm.iter().any(|w| lesson.contains(w)) { words.weekdays.iter().map(|d| set(d)).collect() } else { Vec::new() };
    let mut named_days: Vec<(usize, u32)> = Vec::new();
    let mut found: Vec<(Range<usize>, Date)> = Vec::new();
    let mut i = 0;
    while i < norm.len() {
        let w = norm[i].as_str();
        if let Some((_, days)) = relative.iter().find(|(s, _)| s.contains(w)) {
            found.push((i..i + 1, Date::On(today + Duration::days(*days))));
        } else if let Some(date) = numeric(w, today) {
            found.push((i..i + 1, date));
        } else if let Some((end, date)) = named(norm, i, &months, today) {
            found.push((i..end, date));
            i = end;
            continue;
        } else if let Some(day) = weekdays.iter().position(|s| s.contains(w)) {
            named_days.push((i, day as u32));
        }
        i += 1;
    }
    // A day name that agrees with a date typed beside it says the same thing; one that does not is asked.
    let mut same: Vec<usize> = Vec::new();
    let typed_days: Vec<(usize, NaiveDate)> = found.iter().enumerate().filter_map(|(k, (_, d))| if let Date::On(d) = d { Some((k, *d)) } else { None }).collect();
    for (at, day) in named_days {
        match typed_days.iter().find(|(_, d)| d.weekday().num_days_from_monday() == day) {
            Some((k, _)) if found[*k].0.end == at => found[*k].0.end += 1,
            Some((k, _)) if found[*k].0.start == at + 1 => found[*k].0.start -= 1,
            Some(_) => same.push(at),
            None => {
                let ahead = (day + 7 - today.weekday().num_days_from_monday()) % 7;
                found.push((at..at + 1, Date::On(today + Duration::days(ahead.into()))));
            }
        }
    }
    found.sort_by_key(|(r, _)| r.start);
    taken.extend(&same);
    let spans: Vec<Vec<usize>> = found.iter().map(|(r, _)| r.clone().collect()).collect();
    let all: Vec<usize> = spans.concat();
    taken.extend(&all);
    let typed = spans.iter().map(|s| s.iter().map(|&t| tokens[t]).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
    let without = rebuild(tokens, &all, None);
    match found.len() {
        0 => None,
        1 => {
            let (span, value) = found.remove(0);
            let choices = match &value {
                Date::Year(a, b) => [a, b]
                    .iter()
                    .map(|d| {
                        let rest: Vec<usize> = span.clone().skip(1).collect();
                        rebuild(tokens, &rest, Some((span.start, &d.to_string())))
                    })
                    .collect(),
                _ => Vec::new(),
            };
            Some(Value { value, typed: typed.join(" "), without, choices, tokens: all })
        }
        _ => {
            let mut dates = Vec::new();
            let mut choices = Vec::new();
            for (k, (_, d)) in found.iter().enumerate() {
                let day = match d {
                    Date::On(d) | Date::Year(d, _) => *d,
                    _ => continue,
                };
                dates.push(day);
                let others: Vec<usize> = spans.iter().enumerate().filter(|(j, _)| *j != k).flat_map(|(_, s)| s.iter().copied()).collect();
                choices.push(rebuild(tokens, &others, None));
            }
            Some(Value { value: Date::Two(dates), typed: typed.join(" "), without, choices, tokens: all })
        }
    }
}

/// `d/m`, `d/m/y` or `y-m-d`, digits already folded.
fn numeric(w: &str, today: NaiveDate) -> Option<Date> {
    let number = |s: &str| (!s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
    let parts: Vec<&str> = if w.contains('/') { w.split('/').collect() } else { w.split('-').collect() };
    let n: Vec<u32> = parts.iter().map(|p| number(p)).collect::<Option<_>>()?;
    match (w.contains('/'), n.as_slice(), parts.first().map(|p| p.len())) {
        (true, [d, m], _) if parts.iter().all(|p| p.len() <= 2) => Some(day_month(*d, *m, today)),
        (true, [d, m, y], _) if parts[..2].iter().all(|p| p.len() <= 2) && matches!(parts[2].len(), 2 | 4) => Some(full(year(*y), *m, *d)),
        (false, [y, m, d], Some(4)) if parts[1..].iter().all(|p| p.len() <= 2) => Some(full(*y as i32, *m, *d)),
        _ => None,
    }
}

/// A day then a month name, then maybe a year: «2 جانفي», «2 janvier 2027».
fn named(norm: &[String], i: usize, months: &[Vec<Vec<String>>], today: NaiveDate) -> Option<(usize, Date)> {
    let day: u32 = (norm[i].len() <= 2).then(|| norm[i].parse().ok()).flatten()?;
    let (month, end) = months.iter().enumerate().find_map(|(m, names)| {
        names.iter().find(|n| !n.is_empty() && norm.get(i + 1..i + 1 + n.len()) == Some(n.as_slice())).map(|n| (m as u32 + 1, i + 1 + n.len()))
    })?;
    match norm.get(end).filter(|y| y.len() == 4).and_then(|y| y.parse::<i32>().ok()) {
        Some(y) => Some((end + 1, full(y, month, day))),
        None => Some((end, day_month(day, month, today))),
    }
}

fn year(y: u32) -> i32 {
    if y < 100 { 2000 + y as i32 } else { y as i32 }
}

fn full(y: i32, m: u32, d: u32) -> Date {
    NaiveDate::from_ymd_opt(y, m, d).map_or(Date::Invalid, Date::On)
}

/// This year's day, unless the neighbouring year's is closer: then both, to choose from.
fn day_month(d: u32, m: u32, today: NaiveDate) -> Date {
    let Some(this) = NaiveDate::from_ymd_opt(today.year(), m, d) else { return Date::Invalid };
    let far = |x: &NaiveDate| (*x - today).num_days().abs();
    [today.year() - 1, today.year() + 1]
        .into_iter()
        .filter_map(|y| NaiveDate::from_ymd_opt(y, m, d))
        .filter(|other| far(other) < far(&this))
        .min_by_key(far)
        .map_or(Date::On(this), |other| Date::Year(this, other))
}

fn read_time(tokens: &[&str], norm: &[String], words: &Words, taken: &mut Vec<usize>) -> Option<Value<Time>> {
    let lesson = set(&words.lesson);
    if !(0..norm.len()).any(|i| !taken.contains(&i) && lesson.contains(&norm[i])) {
        return None;
    }
    let mut found: Vec<(Range<usize>, Option<NaiveTime>)> = Vec::new();
    let mut i = 0;
    while i < norm.len() {
        let read = clock(&norm[i]).map(|t| (i..i + 1, t)).or_else(|| spoken(tokens, norm, i));
        match read.filter(|(span, _)| span.clone().all(|j| !taken.contains(&j))) {
            Some((span, time)) => {
                i = span.end;
                found.push((span, time));
            }
            None => i += 1,
        }
    }
    let spans: Vec<Vec<usize>> = found.iter().map(|(r, _)| r.clone().collect()).collect();
    let all = spans.concat();
    let mut choices = Vec::new();
    let value = match found.as_slice() {
        [] => return None,
        [(_, time)] => time.map_or(Time::Invalid, Time::At),
        _ => {
            let mut times = Vec::new();
            for (k, (_, time)) in found.iter().enumerate() {
                let Some(time) = time else { continue };
                times.push(*time);
                let others: Vec<usize> = spans.iter().enumerate().filter(|(j, _)| *j != k).flat_map(|(_, s)| s.iter().copied()).collect();
                choices.push(rebuild(tokens, &others, None));
            }
            Time::Two(times)
        }
    };
    taken.extend(&all);
    let typed = all.iter().map(|&t| tokens[t]).collect::<Vec<_>>().join(" ");
    Some(Value { value, typed, without: rebuild(tokens, &all, None), choices, tokens: all })
}

/// `8:30`, `08h`, `8h30`, digits already folded; `Some(None)` when written as a time that does not exist.
fn clock(w: &str) -> Option<Option<NaiveTime>> {
    let (h, m) = w.split_once(':').filter(|(_, m)| m.len() == 2).or_else(|| w.split_once('h').filter(|(_, m)| m.is_empty() || m.len() == 2))?;
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !matches!(h.len(), 1 | 2) || !digits(h) || !digits(m) {
        return None;
    }
    let minutes = if m.is_empty() { 0 } else { m.parse().ok()? };
    Some(NaiveTime::from_hms_opt(h.parse().ok()?, minutes, 0))
}

/// A time in Arabic words: «الثامنة والنصف», «الساعة العاشرة». A bare «الثالثة» is a group, not a time,
/// so «الساعة» before or a fraction after is needed.
fn spoken(tokens: &[&str], norm: &[String], start: usize) -> Option<(Range<usize>, Option<NaiveTime>)> {
    // As `normalise` writes them; the two-word hours come first so «الثانية عشرة» is not two o'clock.
    const HOURS: [(&str, u32); 13] = [
        ("الحاديه عشره", 11), ("الثانيه عشره", 12), ("الواحده", 1), ("الثانيه", 2), ("الثالثه", 3), ("الرابعه", 4), ("الخامسه", 5),
        ("السادسه", 6), ("السابعه", 7), ("الثامنه", 8), ("التاسعه", 9), ("العاشره", 10), ("الحاديه عشر", 11),
    ];
    let word = |i: usize| norm.get(i).map_or("", String::as_str);
    let mut i = start;
    // «على» as typed: without the dots it is the name «علي».
    if tokens[i] == "على" && word(i + 1) == "الساعه" {
        i += 1;
    }
    let said = word(i) == "الساعه";
    i += usize::from(said);
    let (len, hour) = HOURS.iter().find_map(|(name, h)| {
        let len = name.split(' ').count();
        name.split(' ').enumerate().all(|(k, part)| word(i + k) == part).then_some((len, *h))
    })?;
    let mut end = i + len;
    let minutes = match (word(end), word(end + 1)) {
        ("والنصف", _) => (30, 1),
        ("والربع", _) => (15, 1),
        ("و", "النصف") => (30, 2),
        ("و", "الربع") => (15, 2),
        _ if said => (0, 0),
        _ => return None,
    };
    end += minutes.1;
    // shortcut: a school hour said in words from one to six is the afternoon; ask both if lessons ever run at night.
    let hour = if hour < 7 { hour + 12 } else { hour };
    Some((start..end, NaiveTime::from_hms_opt(hour, minutes.0, 0)))
}

fn is_number(w: &str) -> bool {
    w.chars().any(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || ".,٫٬-+".contains(c))
}

fn read_amount(tokens: &[&str], norm: &[String], minor_units: u8, words: &Words, taken: &mut Vec<usize>) -> Option<Value<Amount>> {
    let free = |i: &usize| !taken.contains(i);
    let payment = set(&words.payment);
    if !(0..norm.len()).filter(free).any(|i| payment.contains(&norm[i])) {
        return None;
    }
    // Each number as the tokens it spans: «12 000» is one amount, a group of one to three digits then
    // groups of three, as `money::parse` reads spaces (FR-015).
    let digits = |i: usize, len: std::ops::RangeInclusive<usize>| len.contains(&norm[i].len()) && norm[i].bytes().all(|b| b.is_ascii_digit());
    let mut numbers: Vec<Vec<usize>> = Vec::new();
    for i in (0..norm.len()).filter(free).filter(|&i| is_number(&norm[i])) {
        match numbers.last_mut() {
            Some(span) if span.last() == Some(&(i - 1)) && digits(span[0], 1..=3) && span[1..].iter().all(|&j| digits(j, 3..=3)) && digits(i, 3..=3) => span.push(i),
            _ => numbers.push(vec![i]),
        }
    }
    let text = |span: &[usize]| span.iter().map(|&i| norm[i].as_str()).collect::<Vec<_>>().join(" ");
    numbers.first()?;
    let (ours, mut others) = (set(&words.currency), set(&words.other_currency));
    // The list of other currencies may name the school's own (a school in dinars of Tunisia).
    others.retain(|w| !ours.contains(w));
    let ours: Vec<usize> = (0..norm.len()).filter(free).filter(|&i| ours.contains(&norm[i])).collect();
    let foreign = (0..norm.len()).filter(free).any(|i| others.contains(&norm[i]));
    let all: Vec<usize> = numbers.iter().flatten().chain(&ours).copied().collect();
    let without = rebuild(tokens, &all, None);
    let typed = numbers.iter().flatten().map(|&i| tokens[i]).collect::<Vec<_>>().join(" ");
    let mut choices = Vec::new();
    let value = if numbers.len() > 1 {
        let mut values = Vec::new();
        for (k, span) in numbers.iter().enumerate() {
            if let Some(Amount::Minor(v)) = amount(&text(span), minor_units) {
                values.push(v);
                let others: Vec<usize> = numbers.iter().enumerate().filter(|(m, _)| *m != k).flat_map(|(_, s)| s.iter().copied()).collect();
                choices.push(rebuild(tokens, &others, None));
            }
        }
        Amount::Two(values)
    } else if foreign {
        Amount::Currency
    } else {
        let first = numbers[0][0];
        let value = amount(&text(&numbers[0]), minor_units)?;
        if let Amount::Separator(..) = value {
            let w = &norm[first];
            let grouped = w.replace(',', "");
            let decimal = w.replace(',', ".");
            let decimal = decimal.trim_end_matches('0').trim_end_matches('.');
            choices = vec![rebuild(tokens, &[], Some((first, &grouped))), rebuild(tokens, &[], Some((first, decimal)))];
        }
        value
    };
    taken.extend(&all);
    Some(Value { value, typed, without, choices, tokens: all })
}

/// One number, digits folded, in minor units; `None` when it is not a number after all.
fn amount(w: &str, minor_units: u8) -> Option<Amount> {
    if w.starts_with('-') {
        return Some(Amount::Negative);
    }
    let w = w.trim_start_matches('+');
    // «1,500»: thousands or one and a half. Both are asked when both are amounts (FR-015).
    if let Some((whole, frac)) = w.split_once(',')
        && frac.len() == 3
        && whole.bytes().all(|b| b.is_ascii_digit())
        && frac.bytes().all(|b| b.is_ascii_digit())
    {
        let grouped = money::parse(&format!("{whole}{frac}"), minor_units);
        let decimal = money::parse(&format!("{whole}.{}", frac.trim_end_matches('0')), minor_units);
        match (grouped, decimal) {
            (Ok(g), Ok(d)) if g != d => return Some(Amount::Separator(g, d)),
            (Ok(g), _) => return Some(Amount::Minor(g)),
            _ => {}
        }
    }
    match money::parse(w, minor_units) {
        Ok(v) => Some(Amount::Minor(v)),
        Err(MoneyError::NotPositive) => Some(Amount::Zero),
        Err(MoneyError::TooPrecise) => Some(Amount::Precision),
        Err(MoneyError::TooLarge) => Some(Amount::Range),
        Err(MoneyError::Invalid) => None,
    }
}

/// `w` without an attached «و» or «ل» («وأولياء», «لتلاميذ», «للتلاميذ»), and as typed.
fn bare(w: &str) -> Vec<String> {
    let mut out = vec![w.to_owned()];
    let w = w.strip_prefix('و').unwrap_or(w);
    out.push(w.to_owned());
    if let Some(rest) = w.strip_prefix('ل') {
        out.push(rest.strip_prefix('ل').map_or_else(|| rest.to_owned(), |tail| format!("ال{tail}")));
    }
    out
}

fn read_recipients(tokens: &[&str], norm: &[String], words: &Words, taken: &mut Vec<usize>) -> (Option<Value<GroupRecipients>>, Option<usize>) {
    let (guardians, students) = (set(&words.guardians), set(&words.students));
    let mut message_words = set(&words.message);
    message_words.retain(|w| !guardians.contains(w) && !students.contains(w));
    let free: Vec<usize> = (0..norm.len()).filter(|i| !taken.contains(i)).collect();
    let Some(message) = free.iter().copied().find(|&i| message_words.contains(&norm[i])) else { return (None, None) };
    let (mut g, mut s, mut span) = (false, false, Vec::new());
    for &i in free.iter().filter(|&&i| i != message) {
        let forms = bare(&norm[i]);
        let (is_g, is_s) = (forms.iter().any(|f| guardians.contains(f)), forms.iter().any(|f| students.contains(f)));
        if is_g || is_s {
            (g, s) = (g || is_g, s || is_s);
            span.push(i);
        }
    }
    let value = match (g, s) {
        (true, true) => GroupRecipients::Both,
        (true, false) => GroupRecipients::Guardians,
        (false, true) => GroupRecipients::Students,
        (false, false) => return (None, Some(message)),
    };
    taken.extend(&span);
    let typed = span.iter().map(|&i| tokens[i]).collect::<Vec<_>>().join(" ");
    let without = rebuild(tokens, &span, None);
    (Some(Value { value, typed, without, choices: Vec::new(), tokens: span }), Some(message))
}

/// `query` with recipients added after its message word, written as a person would type them
/// («رسالة لأولياء الثالثة»): the replacement query of a recipients choice (FR-017).
pub fn with_recipients(query: &str, message: usize, recipients: GroupRecipients, words: &Words) -> String {
    let first = |list: &str| list.split_whitespace().next().unwrap_or_default().to_owned();
    // Arabic attaches «ل» (to) and «و» (and) to the word; other languages write it apart.
    let attach = |particle: char, w: String| if w.starts_with(|c: char| ('\u{0600}'..='\u{06FF}').contains(&c)) { format!("{particle}{w}") } else { w };
    let phrase = match recipients {
        GroupRecipients::Guardians => attach('ل', first(&words.guardians)),
        GroupRecipients::Students => attach('ل', first(&words.students)),
        GroupRecipients::Both => format!("{} {}", attach('ل', first(&words.students)), attach('و', first(&words.guardians))),
    };
    let tokens: Vec<&str> = query.split_whitespace().collect();
    let mut out: Vec<&str> = Vec::with_capacity(tokens.len() + 2);
    for (i, t) in tokens.iter().enumerate() {
        out.push(t);
        if i == message {
            out.push(&phrase);
        }
    }
    out.join(" ")
}

/// `query` with `word` added after its token `after` («دفعة 1024 دج»).
pub fn insert_after(query: &str, after: usize, word: &str) -> String {
    let tokens: Vec<&str> = query.split_whitespace().collect();
    let with = format!("{} {word}", tokens.get(after).copied().unwrap_or_default());
    rebuild(&tokens, &[], Some((after, &with)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    const TODAY: (i32, u32, u32) = (2026, 12, 22);

    fn words() -> Words {
        Words {
            yesterday: "أمس امس البارح hier yesterday".into(),
            today: "اليوم aujourd'hui today".into(),
            tomorrow: "غدا غداً غد demain tomorrow".into(),
            months: [
                ["جانفي", "janvier"], ["فيفري", "février"], ["مارس", "mars"], ["أفريل", "avril"], ["ماي", "mai"], ["جوان", "juin"],
                ["جويلية", "juillet"], ["أوت", "août"], ["سبتمبر", "septembre"], ["أكتوبر", "octobre"], ["نوفمبر", "novembre"], ["ديسمبر", "décembre"],
            ]
            .iter()
            .map(|m| m.iter().map(|s| s.to_string()).collect())
            .collect(),
            currency: "دج د.ج دينار da dzd".into(),
            other_currency: "يورو دولار euro".into(),
            payment: "دفعة دفع خلاص paiement".into(),
            message: "إعلان رسالة تبليغ ولي".into(),
            lesson: "حصة الحصة séance lesson".into(),
            weekdays: ["الاثنين lundi monday", "الثلاثاء mardi", "الأربعاء mercredi wednesday", "الخميس jeudi", "الجمعة vendredi", "السبت samedi", "الأحد dimanche"].map(String::from).to_vec(),
            guardians: "أولياء اولياء الأولياء ولي الولي parents".into(),
            students: "تلاميذ التلاميذ طلاب élèves".into(),
        }
    }

    fn at(q: &str, today: NaiveDate, minor: u8) -> Read {
        read(q, today, minor, &words())
    }

    fn on(q: &str) -> Read {
        at(q, day(TODAY.0, TODAY.1, TODAY.2), 2)
    }

    fn date(q: &str) -> Date {
        on(q).date.expect(q).value
    }

    fn money(q: &str, minor: u8) -> Amount {
        at(q, day(TODAY.0, TODAY.1, TODAY.2), minor).amount.expect(q).value
    }

    #[test]
    fn relative_words_are_school_days_and_leave_the_rest() {
        let read = on("غياب مريم أمس");
        assert_eq!(read.date.as_ref().unwrap().value, Date::On(day(2026, 12, 21)));
        assert_eq!((read.rest.as_str(), read.date.unwrap().without.as_str()), ("غياب مريم", "غياب مريم"));
        assert_eq!(date("جدول أحمد غدا"), Date::On(day(2026, 12, 23)));
        assert_eq!(date("demain جدول"), Date::On(day(2026, 12, 23)));
        assert_eq!(date("اليوم"), Date::On(day(2026, 12, 22)));
        assert_eq!(on("جدول أحمد").date, None);
    }

    #[test]
    fn explicit_dates_in_both_digit_sets() {
        assert_eq!(date("جدول أحمد 25/12"), Date::On(day(2026, 12, 25)));
        assert_eq!(date("جدول أحمد ٢٥/١٢"), Date::On(day(2026, 12, 25)));
        assert_eq!(date("5/1/2027"), Date::On(day(2027, 1, 5)));
        assert_eq!(date("5/1/27"), Date::On(day(2027, 1, 5)));
        assert_eq!(date("2027-01-05"), Date::On(day(2027, 1, 5)));
        assert_eq!(date("١٠ ديسمبر"), Date::On(day(2026, 12, 10)));
        assert_eq!(date("5 janvier 2027"), Date::On(day(2027, 1, 5)));
        let read = on("جدول 10 ديسمبر أحمد");
        assert_eq!((read.rest.as_str(), read.date.unwrap().typed.as_str()), ("جدول أحمد", "10 ديسمبر"));
    }

    #[test]
    fn a_day_closer_in_the_next_year_is_asked() {
        let read = on("جدول أحمد 2/1").date.unwrap();
        assert_eq!(read.value, Date::Year(day(2026, 1, 2), day(2027, 1, 2)));
        assert_eq!(read.choices, ["جدول أحمد 2026-01-02", "جدول أحمد 2027-01-02"]);
        assert_eq!((read.typed.as_str(), read.without.as_str()), ("2/1", "جدول أحمد"));
        assert!(matches!(date("2 جانفي"), Date::Year(..)));
        // And in January, a day of late December is closer last year.
        let january = at("30/12", day(2027, 1, 3), 2).date.unwrap().value;
        assert_eq!(january, Date::Year(day(2027, 12, 30), day(2026, 12, 30)));
    }

    #[test]
    fn impossible_and_conflicting_dates_are_problems() {
        assert_eq!(date("جدول أحمد 31/2"), Date::Invalid);
        assert_eq!(date("2026-02-30"), Date::Invalid);
        let two = on("غياب أمس غدا مريم").date.unwrap();
        assert_eq!(two.value, Date::Two(vec![day(2026, 12, 21), day(2026, 12, 23)]));
        assert_eq!(two.choices, ["غياب أمس مريم", "غياب غدا مريم"]);
        assert_eq!(two.without, "غياب مريم");
        // A school number or a phone is not a date.
        assert_eq!(on("D26-001").date, None);
        assert_eq!(on("0555123456").date, None);
    }

    fn hm(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn time(q: &str) -> Time {
        on(q).time.expect(q).value
    }

    #[test]
    fn typed_times_in_every_form() {
        for q in ["حصة 08:30", "حصة 8:30", "حصة 8h30", "حصة 8H30", "حصة ٨:٣٠", "حصة ۰۸:۳۰", "حصة الثامنة والنصف", "حصة على الساعة الثامنة و النصف"] {
            assert_eq!(time(q), Time::At(hm(8, 30)), "{q}");
            assert_eq!(on(q).rest, "حصة", "{q}");
        }
        assert_eq!(time("séance 14h"), Time::At(hm(14, 0)));
        assert_eq!(time("حصة الساعة العاشرة"), Time::At(hm(10, 0)));
        assert_eq!(time("حصة الحادية عشرة والربع"), Time::At(hm(11, 15)));
        assert_eq!(time("حصة الساعة الثانية عشرة"), Time::At(hm(12, 0)));
        assert_eq!(time("حصة الثانية والنصف"), Time::At(hm(14, 30)));
    }

    #[test]
    fn a_time_in_any_order_beside_a_date_and_names() {
        for q in ["حصة 8h30 غدا أحمد", "أحمد 8h30 حصة غدا", "غدا حصة أحمد الثامنة والنصف"] {
            let read = on(q);
            assert_eq!(read.time.unwrap().value, Time::At(hm(8, 30)), "{q}");
            assert_eq!(read.date.unwrap().value, Date::On(day(2026, 12, 23)), "{q}");
            assert!(read.rest == "حصة أحمد" || read.rest == "أحمد حصة", "{q}: {}", read.rest);
        }
    }

    #[test]
    fn a_day_name_beside_a_lesson_word_is_the_next_such_day() {
        // TODAY is a Tuesday (FR-042).
        let read = on("حصة الثالثة أ الأربعاء 09:15");
        assert_eq!((read.date.unwrap().value, read.time.unwrap().value), (Date::On(day(2026, 12, 23)), Time::At(hm(9, 15))));
        assert_eq!(read.rest, "حصة الثالثة أ");
        assert_eq!(date("séance mardi"), Date::On(day(2026, 12, 22)));
        assert_eq!(date("lesson monday"), Date::On(day(2026, 12, 28)));
        // Without a lesson word it may be a name.
        assert_eq!(on("أحمد الخميس").date, None);
        // Agreeing with a typed date it says nothing new; disagreeing, the person is asked.
        let agree = on("حصة الأربعاء 23/12");
        assert_eq!((agree.date.unwrap().value, agree.rest.as_str()), (Date::On(day(2026, 12, 23)), "حصة"));
        assert!(matches!(date("حصة الخميس 23/12"), Date::Two(_)));
    }

    #[test]
    fn what_is_not_a_time_stays_typed() {
        // A year group, a bare number, the name Ali and a time with no lesson word.
        for q in ["حصة الثالثة", "حصة 8", "حصة 8h3", "حصة علي", "أحمد 8h30", "الثامنة والنصف"] {
            let read = on(q);
            assert_eq!((read.time, read.rest.as_str()), (None, q), "{q}");
        }
        assert_eq!(on("حصة علي الساعة التاسعة").rest, "حصة علي");
    }

    #[test]
    fn impossible_and_conflicting_times_are_problems() {
        assert_eq!(time("حصة 25:00"), Time::Invalid);
        assert_eq!(time("حصة 8h75"), Time::Invalid);
        let two = on("حصة 8h 10h أحمد").time.unwrap();
        assert_eq!(two.value, Time::Two(vec![hm(8, 0), hm(10, 0)]));
        assert_eq!(two.choices, ["حصة 8h أحمد", "حصة 10h أحمد"]);
        assert_eq!((two.typed.as_str(), two.without.as_str()), ("8h 10h", "حصة أحمد"));
    }

    #[test]
    fn a_number_is_an_amount_only_beside_a_payment_word() {
        let read = on("دفعة أحمد 5000");
        assert_eq!((read.amount.as_ref().unwrap().value.clone(), read.rest.as_str()), (Amount::Minor(500_000), "دفعة أحمد"));
        assert_eq!(money("٥٠٠٠ دفعة احمد", 2), Amount::Minor(500_000));
        assert_eq!(on("أحمد 5000").amount, None);
        assert_eq!(on("أحمد 5000").rest, "أحمد 5000");
        assert_eq!(on("دفعة أحمد").amount, None);
    }

    #[test]
    fn amounts_follow_the_currency_minor_units() {
        assert_eq!(money("دفعة 12.5", 2), Amount::Minor(1250));
        assert_eq!(money("دفعة 12.345", 2), Amount::Precision);
        assert_eq!(money("دفعة 12.345", 3), Amount::Minor(12_345));
        assert_eq!(money("دفعة 1250", 0), Amount::Minor(1250));
        assert_eq!(money("دفعة 12.5", 0), Amount::Precision);
        assert_eq!(money("دفعة ١٢٫٥", 2), Amount::Minor(1250));
    }

    #[test]
    fn refused_amounts_are_problems_not_rounded() {
        assert_eq!(money("دفعة أحمد 0", 2), Amount::Zero);
        assert_eq!(money("دفعة أحمد -5", 2), Amount::Negative);
        assert_eq!(money("دفعة أحمد 99999999999999999999", 2), Amount::Range);
        assert_eq!(money("دفعة أحمد 50 يورو", 2), Amount::Currency);
        let two = on("دفعة أحمد 5000 300").amount.unwrap();
        assert_eq!((two.value, two.choices), (Amount::Two(vec![500_000, 30_000]), vec!["دفعة أحمد 5000".to_string(), "دفعة أحمد 300".to_string()]));
    }

    #[test]
    fn digits_grouped_by_spaces_are_one_amount() {
        // FR-015: «12 000» is twelve thousand, not two numbers.
        let read = on("دفعة أحمد 12 000");
        let amount = read.amount.unwrap();
        assert_eq!((amount.value, amount.typed.as_str(), amount.without.as_str(), read.rest.as_str()), (Amount::Minor(1_200_000), "12 000", "دفعة أحمد", "دفعة أحمد"));
        assert_eq!(money("دفعة ١ ٢٠٠ ٠٠٠", 0), Amount::Minor(1_200_000));
        assert_eq!(money("دفعة 12 000 دج", 2), Amount::Minor(1_200_000));
        // A group that is not three digits, or a first group of four, is a second number.
        assert_eq!(money("دفعة 12 00", 2), Amount::Two(vec![1200]));
        assert_eq!(money("دفعة 1200 000", 2), Amount::Two(vec![120_000]));
        let apart = on("دفعة 12 أحمد 000").amount.unwrap();
        assert!(matches!(apart.value, Amount::Two(_)), "{apart:?}");
    }

    #[test]
    fn a_comma_that_could_group_is_asked() {
        let read = on("دفعة أحمد 1,500").amount.unwrap();
        assert_eq!(read.value, Amount::Separator(150_000, 150));
        assert_eq!(read.choices, ["دفعة أحمد 1500", "دفعة أحمد 1.5"]);
        assert_eq!((read.typed.as_str(), read.without.as_str()), ("1,500", "دفعة أحمد"));
        // Too precise as decimals: thousands is the only reading.
        assert_eq!(money("دفعة 1,234", 2), Amount::Minor(123_400));
        assert_eq!(money("دفعة 12,5", 2), Amount::Minor(1250));
    }

    #[test]
    fn the_school_currency_word_goes_with_the_amount() {
        let read = on("دفعة أحمد 5000 دج");
        assert_eq!(read.amount.as_ref().unwrap().value, Amount::Minor(500_000));
        assert_eq!((read.rest.as_str(), read.amount.unwrap().without.as_str()), ("دفعة أحمد", "دفعة أحمد"));
        assert_eq!(insert_after("دفعة 1024", 1, "دج"), "دفعة 1024 دج");
    }

    #[test]
    fn recipients_beside_a_message_word() {
        let read = on("رسالة لأولياء الثالثة");
        assert_eq!(read.recipients.as_ref().unwrap().value, GroupRecipients::Guardians);
        assert_eq!((read.rest.as_str(), read.recipients.unwrap().without.as_str(), read.message), ("رسالة الثالثة", "رسالة الثالثة", Some(0)));
        assert_eq!(on("رسالة لتلاميذ وأولياء الثالثة").recipients.unwrap().value, GroupRecipients::Both);
        assert_eq!(on("إعلان للتلاميذ").recipients.unwrap().value, GroupRecipients::Students);
        let missing = on("رسالة الثالثة");
        assert_eq!((missing.recipients, missing.message), (None, Some(0)));
        // «ولي أحمد» is the guardian of Ahmed: one word cannot be both the message and its recipients.
        assert_eq!(on("ولي أحمد").recipients, None);
        assert_eq!(on("أولياء الثالثة").recipients, None);
    }

    #[test]
    fn recipients_choices_read_back_as_typed() {
        let w = words();
        let today = day(TODAY.0, TODAY.1, TODAY.2);
        for r in [GroupRecipients::Guardians, GroupRecipients::Students, GroupRecipients::Both] {
            let q = with_recipients("رسالة الثالثة", 0, r, &w);
            assert_eq!(read(&q, today, 2, &w).recipients.unwrap().value, r, "{q}");
        }
        assert_eq!(with_recipients("رسالة الثالثة", 0, GroupRecipients::Guardians, &w), "رسالة لأولياء الثالثة");
        assert_eq!(with_recipients("رسالة الثالثة", 0, GroupRecipients::Both, &w), "رسالة لتلاميذ وأولياء الثالثة");
    }
}
