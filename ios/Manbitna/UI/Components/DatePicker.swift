import SwiftUI

// Port of Android `ui/components/DatePicker.kt` (009 component 9, research R6): a custom calendar so
// the school's first teaching day, weekend, month names, digits and Hijri day all apply.

/// The calendar arithmetic of the picker, apart from the drawing.
enum MbCalendarLogic {
    private static let utc: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC")!
        return calendar
    }()

    static func daysIn(_ month: YearMonth) -> Int {
        var components = DateComponents()
        components.year = month.year
        components.month = month.month
        components.day = 1
        guard let date = utc.date(from: components), let days = utc.range(of: .day, in: .month, for: date)
        else { return 30 }
        return days.count
    }

    static func adding(_ months: Int, to month: YearMonth) -> YearMonth {
        let index = month.year * 12 + (month.month - 1) + months
        return YearMonth(year: Int((Double(index) / 12).rounded(.down)), month: ((index % 12) + 12) % 12 + 1)!
    }

    /// The month grid, row by row: blanks before the first day, then every day. `firstDayOfWeek` is a
    /// `Calendar` weekday (1 is Sunday, 7 is Saturday).
    static func cells(for month: YearMonth, firstDayOfWeek: Int) -> [LocalDate?] {
        guard let first = LocalDate(year: month.year, month: month.month, day: 1) else { return [] }
        let leading = (first.weekday - firstDayOfWeek + 7) % 7
        let days = (1...daysIn(month)).compactMap { LocalDate(year: month.year, month: month.month, day: $0) }
        return Array(repeating: nil, count: leading) + days
    }

    /// The seven weekdays in column order, starting from `firstDayOfWeek`.
    static func orderedWeekdays(firstDayOfWeek: Int) -> [Int] {
        (0..<7).map { (firstDayOfWeek - 1 + $0) % 7 + 1 }
    }

    /// Picking a day in range mode: the first pick (or any pick before the start, or a pick after a
    /// finished range) starts a new range; the next one ends it.
    static func rangeSelection(start: LocalDate?, end: LocalDate?, picked: LocalDate) -> (LocalDate, LocalDate?) {
        if let start, end == nil, picked >= start { return (start, picked) }
        return (picked, nil)
    }

    /// The Hijri (Umm al-Qura) day of the month shown under a Gregorian day; the Gregorian day when
    /// the calendar is unavailable.
    static func hijriDay(of date: LocalDate) -> Int {
        var components = DateComponents()
        components.year = date.year
        components.month = date.month
        components.day = date.day
        guard let instant = utc.date(from: components) else { return date.day }
        var hijri = Calendar(identifier: .islamicUmmAlQura)
        hijri.timeZone = TimeZone(identifier: "UTC")!
        return hijri.component(.day, from: instant)
    }

    static func today() -> LocalDate {
        let parts = Calendar.current.dateComponents([.year, .month, .day], from: Date())
        return LocalDate(year: parts.year ?? 2000, month: parts.month ?? 1, day: parts.day ?? 1)
            ?? LocalDate(year: 2000, month: 1, day: 1)!
    }

    static func shortWeekday(_ weekday: Int, language: String) -> String {
        if language == "ar" {
            return ["أح", "إث", "ثل", "أر", "خم", "جم", "سب"][weekday - 1]
        }
        var calendar = Calendar(identifier: .gregorian)
        calendar.locale = Locale(identifier: language)
        return calendar.shortWeekdaySymbols[weekday - 1]
    }
}

/// #9 Date picker · منتقي التاريخ. A field showing the formatted date (never ISO syntax) that opens a
/// calendar: the school's month names and digits, weekends in `fg2` on `surface`, today ringed in
/// `main`, the selected day filled `main`, and the Hijri day under each Gregorian day in Arabic.
/// Weekdays are `Calendar` weekdays (1 is Sunday, 7 is Saturday).
struct MbDatePicker: View {
    let label: String
    var value: LocalDate?
    var range = false
    var rangeEnd: LocalDate?
    var today: LocalDate = MbCalendarLogic.today()
    var firstDayOfWeek = 1
    var weekendDays: Set<Int> = [6, 7]
    var monthStyle: MonthStyle = .maghreb
    var showHijri = true
    var expandedInitially = false
    var error: String?
    let onChange: (LocalDate) -> Void
    var onRangeChange: ((LocalDate, LocalDate?) -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @ScaledMetric(relativeTo: .body) private var control = Tokens.Size.control
    @State private var expanded: Bool
    @State private var visibleMonth: YearMonth

    init(
        label: String, value: LocalDate?, range: Bool = false, rangeEnd: LocalDate? = nil,
        today: LocalDate = MbCalendarLogic.today(), firstDayOfWeek: Int = 1, weekendDays: Set<Int> = [6, 7],
        monthStyle: MonthStyle = .maghreb, showHijri: Bool = true, expandedInitially: Bool = false,
        error: String? = nil, onChange: @escaping (LocalDate) -> Void,
        onRangeChange: ((LocalDate, LocalDate?) -> Void)? = nil
    ) {
        self.label = label
        self.value = value
        self.range = range
        self.rangeEnd = rangeEnd
        self.today = today
        self.firstDayOfWeek = firstDayOfWeek
        self.weekendDays = weekendDays
        self.monthStyle = monthStyle
        self.showHijri = showHijri
        self.expandedInitially = expandedInitially
        self.error = error
        self.onChange = onChange
        self.onRangeChange = onRangeChange
        let shown = value ?? today
        _expanded = State(initialValue: expandedInitially)
        _visibleMonth = State(initialValue: YearMonth(year: shown.year, month: shown.month)!)
    }

    private var hasError: Bool { !(error ?? "").isEmpty }

    private var formatted: String {
        let language = l10n.language.rawValue
        let setting = monthStyle.setting
        guard let value else { return l10n.t("android-date-choose") }
        let start = formatFullDate(value, language: language, monthNames: setting, digits: digits)
        if range, let rangeEnd {
            return "\(start) — \(formatFullDate(rangeEnd, language: language, monthNames: setting, digits: digits))"
        }
        return start
    }

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: label).mbText(theme.type.caption).foregroundStyle(colors.fg)
                .accessibilityHidden(true)
            Button { expanded.toggle() } label: {
                HStack {
                    Text(verbatim: formatted)
                        .mbText(theme.type.body).monospacedDigit()
                        .foregroundStyle(value == nil ? colors.fg2 : colors.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    MbIconImage(name: "calendar", color: colors.fg2)
                }
                .padding(.horizontal, Tokens.Space.s3)
                .padding(.vertical, Tokens.Space.s2)
                .frame(minHeight: control)
                .mbFieldSurface(
                    fill: colors.bg, border: hasError ? colors.absent : colors.stone,
                    width: hasError ? Tokens.Size.focusRing : Tokens.Size.hair
                )
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .ignore)
            .accessibilityAddTraits(.isButton)
            .accessibilityLabel(label)
            .accessibilityValue(formatted)
            .accessibilityHint(hasError ? (error ?? "") : "")
            if hasError, let error { MbFieldMessage(text: error, isError: true) }
            if expanded { panel }
        }
        .onChange(of: value) { _, new in
            if let new { visibleMonth = YearMonth(year: new.year, month: new.month)! }
        }
    }

    private var panel: some View {
        MbCalendarPanel(
            month: $visibleMonth, selected: value, rangeEnd: rangeEnd, today: today,
            firstDayOfWeek: firstDayOfWeek, weekendDays: weekendDays, monthStyle: monthStyle, showHijri: showHijri
        ) { picked in
            if range, let onRangeChange {
                let next = MbCalendarLogic.rangeSelection(start: value, end: rangeEnd, picked: picked)
                onRangeChange(next.0, next.1)
            } else {
                onChange(picked)
            }
        }
    }
}

/// The calendar of the date picker: month title and arrows, weekday headers, the day grid.
struct MbCalendarPanel: View {
    @Binding var month: YearMonth
    var selected: LocalDate?
    var rangeEnd: LocalDate?
    var today: LocalDate
    var firstDayOfWeek: Int
    var weekendDays: Set<Int>
    var monthStyle: MonthStyle
    var showHijri: Bool
    let onPickDay: (LocalDate) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.layoutDirection) private var direction
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ScaledMetric(relativeTo: .body) private var cellHeight = Tokens.Size.touchTarget

    private func step(_ months: Int) {
        let change = { month = MbCalendarLogic.adding(months, to: month) }
        if reduceMotion { change() } else { withAnimation(Tokens.Motion.ease.animation(duration: Double(Tokens.Motion.fastMs) / 1000), change) }
    }

    var body: some View {
        let colors = theme.colors
        let language = l10n.language.rawValue
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        VStack(spacing: Tokens.Space.s2) {
            HStack {
                MbIconButton(icon: "chevron-left", label: l10n.t("date-prev-month")) { step(-1) }
                Text(verbatim: formatMonthYear(month, language: language, monthNames: monthStyle.setting, digits: digits))
                    .mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                    .frame(maxWidth: .infinity)
                    .accessibilityAddTraits(.isHeader)
                MbIconButton(icon: "chevron-right", label: l10n.t("date-next-month")) { step(1) }
            }
            HStack(spacing: 2) {
                ForEach(MbCalendarLogic.orderedWeekdays(firstDayOfWeek: firstDayOfWeek), id: \.self) { weekday in
                    Text(verbatim: MbCalendarLogic.shortWeekday(weekday, language: language))
                        .mbText(theme.type.caption).foregroundStyle(colors.fg2)
                        .frame(maxWidth: .infinity)
                }
            }
            .accessibilityHidden(true)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 7), spacing: 2) {
                ForEach(Array(MbCalendarLogic.cells(for: month, firstDayOfWeek: firstDayOfWeek).enumerated()), id: \.offset) { _, day in
                    if let day { cell(day, language: language) } else { Color.clear.frame(height: cellHeight) }
                }
            }
            .simultaneousGesture(
                DragGesture(minimumDistance: 40).onEnded { drag in
                    // Swiping toward the start of the line goes forward, as paging does in either direction.
                    let forward = (drag.translation.width < 0) == (direction == .leftToRight)
                    if abs(drag.translation.width) > abs(drag.translation.height) { step(forward ? 1 : -1) }
                }
            )
        }
        .padding(Tokens.Space.s3)
        .background(colors.raised, in: shape)
        .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
    }

    private func cell(_ day: LocalDate, language: String) -> some View {
        let colors = theme.colors
        let isSelected = day == selected || day == rangeEnd
        let inRange: Bool = {
            guard let selected, let rangeEnd else { return false }
            return day > selected && day < rangeEnd
        }()
        let isToday = day == today
        let isWeekend = weekendDays.contains(day.weekday)
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        let fill: Color = isSelected ? colors.main : inRange ? colors.mainTint : isWeekend ? colors.surface : .clear
        let ink: Color = isSelected ? colors.onMain : isWeekend ? colors.fg2 : colors.fg
        return Button { onPickDay(day) } label: {
            VStack(spacing: 0) {
                Text(verbatim: digits.format(day.day)).mbText(theme.type.small).monospacedDigit().foregroundStyle(ink)
                // The Hijri day beside a Gregorian one is an Arabic-calendar convention only.
                if showHijri && language == "ar" {
                    Text(verbatim: digits.format(MbCalendarLogic.hijriDay(of: day)))
                        .mbText(theme.type.caption).monospacedDigit()
                        .foregroundStyle(isSelected ? colors.onMain : colors.fg2)
                }
            }
            .frame(maxWidth: .infinity, minHeight: cellHeight)
            .background(fill, in: shape)
            .overlay { if isToday && !isSelected { shape.strokeBorder(colors.main, lineWidth: Tokens.Size.focusRing) } }
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(formatFullDate(day, language: language, monthNames: monthStyle.setting, digits: digits))
        .accessibilityAddTraits(isSelected ? [.isButton, .isSelected] : .isButton)
    }
}

#Preview("Date picker · RTL · Waha") {
    @Previewable @State var date: LocalDate? = LocalDate(year: 2026, month: 12, day: 3)
    return MbDatePicker(label: "تاريخ الغياب", value: date, expandedInitially: true) { date = $0 }
        .padding()
        .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
        .environment(\.layoutDirection, .rightToLeft)
        .environment(\.schoolDigits, SchoolDigits(arabicIndic: true))
}

#Preview("Date picker · RTL · Daftar dark range") {
    @Previewable @State var start: LocalDate? = LocalDate(year: 2026, month: 12, day: 3)
    @Previewable @State var end: LocalDate? = LocalDate(year: 2026, month: 12, day: 9)
    return MbDatePicker(
        label: "الفترة", value: start, range: true, rangeEnd: end, expandedInitially: true, error: nil,
        onChange: { _ in }, onRangeChange: { start = $0; end = $1 }
    )
    .padding()
    .background(Color.black)
    .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
    .environment(\.layoutDirection, .rightToLeft)
}
