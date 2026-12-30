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

    /// A `Calendar` weekday (1 is Sunday) as the ISO day the school's settings use (1 is Monday).
    static func isoWeekday(_ weekday: Int) -> Int { (weekday + 5) % 7 + 1 }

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
/// `firstDayOfWeek` is a `Calendar` weekday (1 is Sunday, 7 is Saturday); `weekendDays` are the school's, ISO days (1 is Monday, 7 is Sunday).
struct MbDatePicker: View {
    let label: String
    var value: LocalDate?
    var range = false
    var rangeEnd: LocalDate?
    var today: LocalDate = MbCalendarLogic.today()
    var firstDayOfWeek = 1
    var weekendDays: Set<Int> = [5, 6]
    /// Nil takes the school's own month names.
    var monthStyle: MonthStyle?
    var showHijri = true
    var expandedInitially = false
    var help: String?
    var error: String?
    var required = false
    /// Set when the date may stay empty: a quiet button under the field empties it.
    var onClear: (() -> Void)?
    /// Days before it cannot be picked (039 FR-008).
    var minDate: LocalDate?
    let onChange: (LocalDate) -> Void
    var onRangeChange: ((LocalDate, LocalDate?) -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.schoolCalendar) private var calendar
    @Environment(\.isEnabled) private var enabled
    @State private var expanded: Bool
    @State private var visibleMonth: YearMonth

    init(
        label: String, value: LocalDate?, range: Bool = false, rangeEnd: LocalDate? = nil,
        today: LocalDate = MbCalendarLogic.today(), firstDayOfWeek: Int = 1, weekendDays: Set<Int> = [5, 6],
        monthStyle: MonthStyle? = nil, showHijri: Bool = true, expandedInitially: Bool = false,
        help: String? = nil, error: String? = nil, required: Bool = false, onClear: (() -> Void)? = nil,
        minDate: LocalDate? = nil, onChange: @escaping (LocalDate) -> Void,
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
        self.help = help
        self.error = error
        self.required = required
        self.onClear = onClear
        self.minDate = minDate
        self.onChange = onChange
        self.onRangeChange = onRangeChange
        let shown = value ?? today
        _expanded = State(initialValue: expandedInitially)
        _visibleMonth = State(initialValue: YearMonth(year: shown.year, month: shown.month)!)
    }

    private var style: MonthStyle { monthStyle ?? MonthStyle(setting: calendar.monthNames) }

    private var formatted: String {
        let language = l10n.language.rawValue
        let setting = style.setting
        guard let value else { return l10n.t("date-choose") }
        let start = formatFullDate(value, language: language, monthNames: setting, digits: digits)
        if range, let rangeEnd {
            return "\(start) — \(formatFullDate(rangeEnd, language: language, monthNames: setting, digits: digits))"
        }
        return start
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbPickerField(
                label: label, text: formatted, isEmpty: value == nil, icon: "calendar", help: help, error: error, required: required
            ) { expanded.toggle() }
            if let onClear, value != nil, enabled {
                MbButton(l10n.t("date-clear"), variant: .quiet, action: onClear)
            }
            if expanded, enabled { panel }
        }
        .onChange(of: value) { _, new in
            if let new { visibleMonth = YearMonth(year: new.year, month: new.month)! }
        }
    }

    private var panel: some View {
        MbCalendarPanel(
            month: $visibleMonth, selected: value, rangeEnd: rangeEnd, today: today,
            firstDayOfWeek: firstDayOfWeek, weekendDays: weekendDays, monthStyle: style, showHijri: showHijri, minDate: minDate
        ) { picked in
            if range, let onRangeChange {
                let next = MbCalendarLogic.rangeSelection(start: value, end: rangeEnd, picked: picked)
                onRangeChange(next.0, next.1)
            } else {
                onChange(picked)
                expanded = false
            }
        }
    }
}

/// The date picker for a form that keeps its day as the API's ISO text; blank is no day, which `optional` allows.
struct MbDateField: View {
    let label: String
    @Binding var iso: String
    var help: String?
    var error: String?
    var required = false
    var optional = false

    @Environment(\.schoolCalendar) private var calendar

    var body: some View {
        MbDatePicker(
            label: label, value: LocalDate(iso: iso), today: calendar.today, help: help, error: error, required: required,
            onClear: optional ? { iso = "" } : nil
        ) { iso = $0.iso }
    }
}

/// The closed control of both pickers: the label, then the chosen value or what to choose.
private struct MbPickerField: View {
    let label: String
    let text: String
    let isEmpty: Bool
    let icon: String
    var help: String?
    var error: String?
    var required = false
    let action: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.isEnabled) private var enabled
    @ScaledMetric(relativeTo: .body) private var control = Tokens.Size.control

    var body: some View {
        let colors = theme.colors
        let hasError = !(error ?? "").isEmpty
        Text(verbatim: required ? "\(label) *" : label).mbText(theme.type.caption).foregroundStyle(colors.fg)
            .accessibilityHidden(true)
        Button(action: action) {
            HStack {
                Text(verbatim: text)
                    .mbText(theme.type.body).monospacedDigit()
                    .foregroundStyle(!enabled ? colors.stone : isEmpty ? colors.fg2 : colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
                MbIconImage(name: icon, color: colors.fg2)
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2)
            .frame(minHeight: control)
            .mbFieldSurface(
                fill: enabled ? colors.bg : colors.surface, border: hasError ? colors.absent : colors.stone,
                width: hasError ? Tokens.Size.focusRing : Tokens.Size.hair
            )
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(.isButton)
        .accessibilityLabel(label)
        .accessibilityValue(text)
        .accessibilityHint(hasError ? (error ?? "") : "")
        if hasError, let error {
            MbFieldMessage(text: error, isError: true)
        } else if let help, !help.isEmpty {
            MbFieldMessage(text: help)
        }
    }
}

enum MbTimeLogic {
    /// The hour and minute of `HH:MM`; nil for anything else.
    static func parts(_ text: String) -> (hour: Int, minute: Int)? {
        let parts = text.split(separator: ":").prefix(2).compactMap { Int($0) }
        guard parts.count == 2, (0..<24).contains(parts[0]), (0..<60).contains(parts[1]) else { return nil }
        return (parts[0], parts[1])
    }

    static func text(_ hour: Int, _ minute: Int) -> String { String(format: "%02d:%02d", hour, minute) }

    /// The minutes offered: every five, plus the stored one when it is off that grid (009 FR-038).
    static func minutes(current: Int?) -> [Int] {
        Set(stride(from: 0, to: 60, by: 5)).union(current.map { [$0] } ?? []).sorted()
    }

    /// A century back, for a birth date, and ten years on; a date outside that keeps its own year.
    static func years(today: Int, shown: Int) -> [Int] { Array(min(today - 100, shown)...max(today + 10, shown)) }
}

/// Time picker · منتقي الوقت (009 FR-038): the hour, then the minute, never typed. `time` is `HH:MM`, or empty.
struct MbTimePicker: View {
    let label: String
    @Binding var time: String
    var error: String?
    var required = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.isEnabled) private var enabled
    @State private var expanded: Bool

    init(label: String, time: Binding<String>, error: String? = nil, required: Bool = false, expandedInitially: Bool = false) {
        self.label = label
        _time = time
        self.error = error
        self.required = required
        _expanded = State(initialValue: expandedInitially)
    }

    var body: some View {
        let chosen = MbTimeLogic.parts(time)
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbPickerField(
                label: label, text: chosen.map { digits.format(MbTimeLogic.text($0.hour, $0.minute)) } ?? l10n.t("time-choose"),
                isEmpty: chosen == nil, icon: "clock", error: error, required: required
            ) { expanded.toggle() }
            if expanded, enabled {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    heading("time-hour")
                    MbChoiceCells(choices: Array(0..<24), columns: 6, chosen: chosen?.hour, text: two) {
                        time = MbTimeLogic.text($0, chosen?.minute ?? 0)
                    }
                    heading("time-minute")
                    // A minute alone is no time: the hour comes first.
                    MbChoiceCells(choices: MbTimeLogic.minutes(current: chosen?.minute), columns: 6, chosen: chosen?.minute, text: two) {
                        time = MbTimeLogic.text(chosen?.hour ?? 0, $0)
                        expanded = false
                    }
                    .disabled(chosen == nil)
                }
                .padding(Tokens.Space.s3)
                .background(theme.colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.panel))
                .overlay(RoundedRectangle(cornerRadius: theme.radius.panel).strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
            }
        }
    }

    private func two(_ number: Int) -> String { digits.format(String(format: "%02d", number)) }

    private func heading(_ key: String) -> some View {
        Text(verbatim: l10n.t(key)).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2).accessibilityAddTraits(.isHeader)
    }
}

/// A few numbers or names side by side, one of them chosen.
private struct MbChoiceCells: View {
    let choices: [Int]
    let columns: Int
    let chosen: Int?
    let text: (Int) -> String
    let onPick: (Int) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.isEnabled) private var enabled
    @ScaledMetric(relativeTo: .body) private var height = Tokens.Size.touchTarget

    var body: some View {
        let colors = theme.colors
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: columns), spacing: 2) {
            ForEach(choices, id: \.self) { choice in
                let shape = RoundedRectangle(cornerRadius: theme.radius.control)
                Button { onPick(choice) } label: {
                    Text(verbatim: text(choice)).mbText(theme.type.small).monospacedDigit()
                        .foregroundStyle(!enabled ? colors.stone : choice == chosen ? colors.onMain : colors.fg)
                        .frame(maxWidth: .infinity, minHeight: height)
                        .background(choice == chosen ? colors.main : .clear, in: shape)
                        .contentShape(shape)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(choice == chosen ? [.isButton, .isSelected] : .isButton)
                .id(choice)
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
    var minDate: LocalDate?
    let onPickDay: (LocalDate) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.layoutDirection) private var direction
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ScaledMetric(relativeTo: .body) private var cellHeight = Tokens.Size.touchTarget

    @State private var choosing = false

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
                let shown = formatMonthYear(month, language: language, monthNames: monthStyle.setting, digits: digits)
                Button { choosing.toggle() } label: {
                    HStack(spacing: Tokens.Space.s1) {
                        Text(verbatim: shown).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                        MbIconImage(name: "chevron-down", color: colors.fg2).rotationEffect(.degrees(choosing ? 180 : 0))
                    }
                    .frame(maxWidth: .infinity, minHeight: cellHeight)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(l10n.t("date-choose-month"))
                .accessibilityValue(shown)
                MbIconButton(icon: "chevron-right", label: l10n.t("date-next-month")) { step(1) }
            }
            if choosing { yearAndMonth(language: language) } else { days(language: language) }
        }
        .padding(Tokens.Space.s3)
        .background(colors.raised, in: shape)
        .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
    }

    /// Any year in a scroll and a tap, then the month (009 FR-038): a birth year is a hundred arrows away.
    private func yearAndMonth(language: String) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: l10n.t("date-year")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
            ScrollViewReader { proxy in
                ScrollView {
                    MbChoiceCells(
                        choices: MbTimeLogic.years(today: today.year, shown: month.year), columns: 4, chosen: month.year,
                        text: { digits.format($0) }
                    ) { month = YearMonth(year: $0, month: month.month)! }
                }
                // Cut mid-row, so that it shows there is more.
                .frame(height: cellHeight * 4.5)
                .onAppear { proxy.scrollTo(month.year, anchor: .center) }
            }
            Text(verbatim: l10n.t("date-month")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
            MbChoiceCells(
                choices: Array(1...12), columns: 3, chosen: month.month,
                text: { monthName($0, language: language, monthNames: monthStyle.setting) }
            ) {
                month = YearMonth(year: month.year, month: $0)!
                choosing = false
            }
        }
    }

    @ViewBuilder private func days(language: String) -> some View {
        let colors = theme.colors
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

    private func cell(_ day: LocalDate, language: String) -> some View {
        let colors = theme.colors
        let isSelected = day == selected || day == rangeEnd
        let inRange: Bool = {
            guard let selected, let rangeEnd else { return false }
            return day > selected && day < rangeEnd
        }()
        let isToday = day == today
        let isWeekend = weekendDays.contains(MbCalendarLogic.isoWeekday(day.weekday))
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        let fill: Color = isSelected ? colors.main : inRange ? colors.mainTint : isWeekend ? colors.surface : .clear
        let open = minDate.map { day >= $0 } ?? true
        let ink: Color = !open ? colors.stone : isSelected ? colors.onMain : isWeekend ? colors.fg2 : colors.fg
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
        .disabled(!open)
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
