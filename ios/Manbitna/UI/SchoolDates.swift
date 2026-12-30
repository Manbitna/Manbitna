import SwiftUI

/// A calendar day with no time and no zone (Java `LocalDate`): what a person picked, or the day a
/// register belongs to. Months are 1 to 12.
struct LocalDate: Equatable, Hashable, Comparable, Sendable {
    let year: Int
    let month: Int
    let day: Int

    /// Nil when the day does not exist (for example 31 February).
    init?(year: Int, month: Int, day: Int) {
        var components = DateComponents()
        components.year = year
        components.month = month
        components.day = day
        guard let date = Calendar.utc.date(from: components),
              Calendar.utc.dateComponents([.year, .month, .day], from: date) == components
        else { return nil }
        self.year = year
        self.month = month
        self.day = day
    }

    /// Reads `YYYY-MM-DD`; nil for anything else.
    init?(iso: String) {
        let parts = iso.split(separator: "-", omittingEmptySubsequences: false)
        guard parts.count == 3, parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
              let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2])
        else { return nil }
        self.init(year: year, month: month, day: day)
    }

    /// The day an instant falls on in a zone.
    init(_ instant: Date, zone: TimeZone) {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone
        let parts = calendar.dateComponents([.year, .month, .day], from: instant)
        year = parts.year ?? 1970
        month = parts.month ?? 1
        day = parts.day ?? 1
    }

    /// `YYYY-MM-DD`, as the API reads and writes a day.
    var iso: String { String(format: "%04d-%02d-%02d", year, month, day) }

    /// `Calendar` weekday: 1 is Sunday, 7 is Saturday.
    var weekday: Int {
        var components = DateComponents()
        components.year = year
        components.month = month
        components.day = day
        return Calendar.utc.date(from: components).map { Calendar.utc.component(.weekday, from: $0) } ?? 1
    }

    static func < (lhs: LocalDate, rhs: LocalDate) -> Bool {
        (lhs.year, lhs.month, lhs.day) < (rhs.year, rhs.month, rhs.day)
    }
}

/// A calendar month (Java `YearMonth`), for a calendar header.
struct YearMonth: Equatable, Hashable, Sendable {
    let year: Int
    let month: Int

    init?(year: Int, month: Int) {
        guard (1...12).contains(month) else { return nil }
        self.year = year
        self.month = month
    }
}

/// The school's `month_names` setting (`maghreb`, `mashreq`, `egyptian`); Maghreb when unknown.
enum MonthStyle: Equatable, Hashable, Sendable {
    case maghreb
    case mashreq
    case egyptianGulf

    init(setting: String?) {
        switch setting {
        case "mashreq": self = .mashreq
        case "egyptian": self = .egyptianGulf
        default: self = .maghreb
        }
    }

    var setting: String {
        switch self {
        case .maghreb: "maghreb"
        case .mashreq: "mashreq"
        case .egyptianGulf: "egyptian"
        }
    }

    fileprivate var names: [String] {
        switch self {
        case .maghreb:
            ["جانفي", "فيفري", "مارس", "أفريل", "ماي", "جوان",
             "جويلية", "أوت", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"]
        case .mashreq:
            ["كانون الثاني", "شباط", "آذار", "نيسان", "أيار", "حزيران",
             "تموز", "آب", "أيلول", "تشرين الأول", "تشرين الثاني", "كانون الأول"]
        case .egyptianGulf:
            ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو",
             "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"]
        }
    }
}

/// Arabic month name (1 to 12) in the school's month-name style.
func arabicMonthName(_ month: Int, style: MonthStyle) -> String {
    style.names[month - 1]
}

/// The languages the app ships (ar is the default); anything else reads as Arabic.
private let shippedLanguages: Set<String> = ["ar", "fr", "en"]

/// The language the strings on screen are in. Only the first preference counts, as on Android:
/// resources follow the same locale, so a date built from this and a string beside it agree (FR-037).
func uiLanguage(preferred: [String] = Bundle.main.preferredLocalizations) -> String {
    guard let first = preferred.first,
          let language = Locale(identifier: first).language.languageCode?.identifier,
          shippedLanguages.contains(language)
    else { return "ar" }
    return language
}

private func calendar(language: String) -> Calendar {
    var calendar = Calendar(identifier: .gregorian)
    calendar.locale = Locale(identifier: language)
    return calendar
}

/// Weekday name in the app language ("الخميس", "jeudi", "Thursday").
func weekdayName(_ date: LocalDate, language: String) -> String {
    calendar(language: language).weekdaySymbols[date.weekday - 1]
}

/// Month name in the app language; Arabic follows the school's month-name style.
func monthName(_ month: Int, language: String, monthNames: String?) -> String {
    if language == "ar" {
        return arabicMonthName(month, style: MonthStyle(setting: monthNames))
    }
    return calendar(language: language).standaloneMonthSymbols[month - 1]
}

/// "الخميس 3 ديسمبر" with the school's Arabic month names; "jeudi 3 décembre" otherwise.
func formatDayDate(
    _ date: LocalDate, language: String, monthNames: String?, digits: SchoolDigits = SchoolDigits()
) -> String {
    "\(weekdayName(date, language: language)) \(digits.format(date.day)) \(monthName(date.month, language: language, monthNames: monthNames))"
}

/// "3 ديسمبر" / "3 décembre".
func formatShortDate(
    _ date: LocalDate, language: String, monthNames: String?, digits: SchoolDigits = SchoolDigits()
) -> String {
    "\(digits.format(date.day)) \(monthName(date.month, language: language, monthNames: monthNames))"
}

/// "الخميس 3 ديسمبر 2026": the date a person picked, never ISO syntax.
func formatFullDate(
    _ date: LocalDate, language: String, monthNames: String?, digits: SchoolDigits = SchoolDigits()
) -> String {
    "\(formatDayDate(date, language: language, monthNames: monthNames, digits: digits)) \(digits.format(date.year))"
}

/// "ديسمبر 2026" for a calendar header.
func formatMonthYear(
    _ month: YearMonth, language: String, monthNames: String?, digits: SchoolDigits = SchoolDigits()
) -> String {
    "\(monthName(month.month, language: language, monthNames: monthNames)) \(digits.format(month.year))"
}

/// "3 ديسمبر 2026": a record date (birth, since, period), always with its year (009 FR-036).
func formatRecordDate(
    _ date: LocalDate, language: String, monthNames: String?, digits: SchoolDigits = SchoolDigits()
) -> String {
    "\(formatShortDate(date, language: language, monthNames: monthNames, digits: digits)) \(digits.format(date.year))"
}

/// "الخميس 3 ديسمبر": the day of a session, with the year when it is not the one of `today` (009 FR-036).
func formatSessionDay(
    _ date: LocalDate, language: String, monthNames: String?, digits: SchoolDigits = SchoolDigits(),
    today: LocalDate = MbCalendarLogic.today()
) -> String {
    date.year == today.year
        ? formatDayDate(date, language: language, monthNames: monthNames, digits: digits)
        : formatFullDate(date, language: language, monthNames: monthNames, digits: digits)
}

/// A moment as the school's local date and time, for example "الخميس 3 ديسمبر 14:30"; another year is named.
func formatMoment(
    _ instant: Date, zone timeZone: TimeZone, language: String, monthNames: String?,
    digits: SchoolDigits = SchoolDigits(), today: LocalDate? = nil
) -> String {
    var local = Calendar(identifier: .gregorian)
    local.timeZone = timeZone
    let parts = local.dateComponents([.hour, .minute], from: instant)
    let time = String(format: "%02d:%02d", parts.hour ?? 0, parts.minute ?? 0)
    let day = formatSessionDay(
        LocalDate(instant, zone: timeZone), language: language, monthNames: monthNames, digits: digits,
        today: today ?? LocalDate(Date(), zone: timeZone)
    )
    return "\(day) \(isolate(digits.format(time)))"
}

/// A server timestamp (RFC 3339) as `formatMoment` writes it, never `2026-12-03T13:30:00Z`. The original text is
/// returned only when it cannot be read (or the zone is unknown), so nothing is hidden.
func formatMoment(
    _ timestamp: String, zone: String, language: String, monthNames: String?,
    digits: SchoolDigits = SchoolDigits(), today: LocalDate? = nil
) -> String {
    guard let instant = parseRFC3339(timestamp), let timeZone = TimeZone(identifier: zone) else {
        return timestamp
    }
    return formatMoment(instant, zone: timeZone, language: language, monthNames: monthNames, digits: digits, today: today)
}

/// "08:00–09:00", start first in either direction and either digit style: Arabic-Indic digits need the
/// left-to-right marks round the dash as well as the isolate (009 FR-037).
func timeRange(_ start: some StringProtocol, _ end: some StringProtocol, _ digits: SchoolDigits = SchoolDigits()) -> String {
    "\u{2066}\(digits.format(String(start.prefix(5))))\u{200E}–\u{2060}\u{200E}\(digits.format(String(end.prefix(5))))\u{2069}"
}

/// The school's `month_names` and time zone, set once at the root beside the digits.
struct SchoolCalendar: Equatable, Sendable {
    var monthNames: String?
    var zone: String?

    /// The school's zone; the phone's while no school is open.
    var timeZone: TimeZone { zone.flatMap(TimeZone.init(identifier:)) ?? .current }
    var today: LocalDate { LocalDate(Date(), zone: timeZone) }
}

extension EnvironmentValues {
    @Entry var schoolCalendar = SchoolCalendar()
}

/// The functions above with the school's settings filled in, for ISO text from the API. Unreadable text stays as it came.
struct SchoolDates {
    let language: String
    let calendar: SchoolCalendar
    let digits: SchoolDigits

    func date(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatRecordDate($0, language: language, monthNames: calendar.monthNames, digits: digits) } ?? iso
    }

    func day(_ iso: String) -> String {
        LocalDate(iso: iso).map {
            formatSessionDay($0, language: language, monthNames: calendar.monthNames, digits: digits, today: calendar.today)
        } ?? iso
    }

    func moment(_ instant: Date) -> String {
        formatMoment(instant, zone: calendar.timeZone, language: language, monthNames: calendar.monthNames, digits: digits)
    }
}

/// `@WrittenDates private var dates`: the school's dates for a view.
@propertyWrapper
struct WrittenDates: DynamicProperty {
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.schoolCalendar) private var calendar

    var wrappedValue: SchoolDates { SchoolDates(language: l10n.language.rawValue, calendar: calendar, digits: digits) }
}

/// Bidi-isolates times, IDs and numbers inside text in either direction (contracts/ui-screens.md
/// rule 4): first strong isolate, then pop directional isolate.
func isolate(_ text: String) -> String {
    // An empty value stays empty: an isolate with nothing in it reads as stray marks (017 FR-040).
    text.isEmpty ? "" : "\u{2068}\(text)\u{2069}"
}

extension Calendar {
    fileprivate static let utc: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC")!
        return calendar
    }()
}

/// ISO-8601 date and time with a mandatory offset (Java `OffsetDateTime.parse`): optional seconds
/// and fraction, `Z` or `±hh:mm[:ss]`.
private func parseRFC3339(_ text: String) -> Date? {
    let pattern =
        #"^(\d{4})-(\d{2})-(\d{2})[Tt](\d{2}):(\d{2})(?::(\d{2})(?:\.(\d{1,9}))?)?([Zz]|[+-]\d{2}:\d{2}(?::\d{2})?)$"#
    guard let match = try? Regex(pattern).wholeMatch(in: text) else { return nil }

    func int(_ index: Int) -> Int? {
        match.output[index].substring.flatMap { Int($0) }
    }
    guard let year = int(1), let month = int(2), let day = int(3), let hour = int(4), let minute = int(5),
          let offset = match.output[8].substring.flatMap(offsetSeconds)
    else { return nil }
    let second = int(6) ?? 0
    guard hour < 24, minute < 60, second < 60, LocalDate(year: year, month: month, day: day) != nil
    else { return nil }

    var components = DateComponents()
    components.year = year
    components.month = month
    components.day = day
    components.hour = hour
    components.minute = minute
    components.second = second
    guard let utc = Calendar.utc.date(from: components) else { return nil }
    return utc.addingTimeInterval(-TimeInterval(offset))
}

private func offsetSeconds(_ text: Substring) -> Int? {
    if text == "Z" || text == "z" { return 0 }
    let sign = text.first == "-" ? -1 : 1
    let parts = text.dropFirst().split(separator: ":").compactMap { Int($0) }
    guard parts.count >= 2, parts[0] <= 18, parts[1] < 60 else { return nil }
    let seconds = parts.count == 3 ? parts[2] : 0
    guard seconds < 60 else { return nil }
    return sign * (parts[0] * 3600 + parts[1] * 60 + seconds)
}
