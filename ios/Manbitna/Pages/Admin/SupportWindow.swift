import Foundation

// The window of a support grant, read on the school's clock (port of Android `admin/support/SupportWindow.kt`).

/// When a support grant starts and ends, as the instants the school's API takes.
struct SupportWindow: Equatable, Sendable {
    var startsAt: Date
    var endsAt: Date
}

/// The first values of the creation form, as the school's wall clock reads them.
struct SupportFormDefaults: Equatable, Sendable {
    var startDay: LocalDate
    var startClock: AbsenceClock
    var endDay: LocalDate
    var endClock: AbsenceClock
}

/// Why a time of day on a date names no single moment on the school's clock.
enum ClockProblem: Equatable, Sendable {
    /// The clocks skip this time that day (they go forward): no moment has it.
    case skipped
    /// The clocks show this time twice that day (they go back): two moments have it.
    case repeated
}

/// What a date and a time of day mean on the school's clock.
enum ClockChoice: Equatable, Sendable {
    /// Exactly one moment.
    case at(Date)
    /// No moment, or two: the person has to choose another time.
    case unclear(ClockProblem)
    /// The date or the time has not been chosen.
    case incomplete
}

/// The form opens on the current quarter hour of the school's clock and runs for two hours. The times are chosen
/// from quarter hours, so the first values are always among the choices. The two hours are real time: across a
/// change of the clocks the wall clock moves by more or less.
func defaultSupportWindow(now: Date, zone: TimeZone) -> SupportFormDefaults {
    let calendar = absenceCalendar(zone)
    let parts = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: now)
    var start = DateComponents()
    start.year = parts.year
    start.month = parts.month
    start.day = parts.day
    start.hour = parts.hour
    start.minute = (parts.minute ?? 0) / 15 * 15
    let startInstant = calendar.date(from: start) ?? now
    let end = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: startInstant.addingTimeInterval(2 * 3600))
    func day(_ c: DateComponents) -> LocalDate {
        LocalDate(year: c.year ?? 2000, month: c.month ?? 1, day: c.day ?? 1) ?? MbCalendarLogic.today()
    }
    func clock(_ c: DateComponents) -> AbsenceClock {
        AbsenceClock(hour: c.hour ?? 0, minute: c.minute ?? 0) ?? AbsenceClock(hour: 0, minute: 0)!
    }
    let startParts = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: startInstant)
    return SupportFormDefaults(startDay: day(startParts), startClock: clock(startParts), endDay: day(end), endClock: clock(end))
}

/// Reads a date and a time of day on the school's clock without guessing. `Calendar` would quietly move a skipped
/// time forward and quietly take one of two repeated times, which would grant access for a window the person did
/// not choose; here such a choice is reported so the person can choose another time.
func supportClockChoice(day: LocalDate?, clock: AbsenceClock?, zone: TimeZone) -> ClockChoice {
    guard let day, let clock else { return .incomplete }
    var utc = Calendar(identifier: .gregorian)
    utc.timeZone = TimeZone(secondsFromGMT: 0)!
    var parts = DateComponents()
    parts.year = day.year
    parts.month = day.month
    parts.day = day.day
    parts.hour = clock.hour
    parts.minute = clock.minute
    guard let wall = utc.date(from: parts) else { return .incomplete }
    // The offsets in force a day before and a day after; an offset is valid when the clock really shows that
    // time at the instant it gives.
    let candidates = Set([zone.secondsFromGMT(for: wall.addingTimeInterval(-86_400)), zone.secondsFromGMT(for: wall.addingTimeInterval(86_400))])
    let valid = candidates.filter { zone.secondsFromGMT(for: wall.addingTimeInterval(-TimeInterval($0))) == $0 }
    switch valid.count {
    case 1: return .at(wall.addingTimeInterval(-TimeInterval(valid.first ?? 0)))
    case 0: return .unclear(.skipped)
    default: return .unclear(.repeated)
    }
}

/// The window the person chose: a date and a time of day for each end, read on the school's clock and turned into
/// instants. Nil when something is missing, when a time is skipped or repeated on its day, or when the end does not
/// come after the start. The school's own limit (seven days) and its other checks are not repeated here: it
/// rechecks every grant and explains a refusal in the person's language.
func supportWindow(
    startDay: LocalDate?, startClock: AbsenceClock?, endDay: LocalDate?, endClock: AbsenceClock?, zone: TimeZone
) -> SupportWindow? {
    guard case .at(let start) = supportClockChoice(day: startDay, clock: startClock, zone: zone),
          case .at(let end) = supportClockChoice(day: endDay, clock: endClock, zone: zone), end > start
    else { return nil }
    return SupportWindow(startsAt: start, endsAt: end)
}
