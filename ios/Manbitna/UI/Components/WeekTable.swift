import SwiftUI

// Port of Android `ui/components/WeekTable.kt` (013 FR-001..FR-007; 015 FR-033) and of the school-week
// helpers its callers use (`weekStart`, `schoolWeekDays`): all seven days on one time axis.

/// A day of the week a table shows, in the school's week order.
struct MbWeekTableDay: Equatable, Sendable {
    /// The full day name, never abbreviated: it is what the switcher and the headers read.
    var label: String
    /// The date in a dated week, in the school's digits; nil for a recurring week.
    var dateLabel: String?
    /// The day of the month alone, for the one-row switcher; the full date stays in the spoken label.
    var dayNumber: String? = nil
    var isToday = false
    /// A weekly rest day, shaded with its reason. Lessons on it (a weekend programme) still show.
    var restDay = false
}

/// The school's week (`weekend_days`, ISO weekdays 1 Monday to 7 Sunday): where it starts and which
/// days it holds. Ports Android `weekStart`, `schoolWeekDays` and the table-day mapping.
enum SchoolWeek {
    /// First teaching day as an ISO weekday: the day after the school's longest weekend block, Monday
    /// without a weekend (port of `domain::calendar::week_start`).
    static func start(weekendDays: [Int]) -> Int {
        let weekend = Set(weekendDays)
        func next(_ day: Int) -> Int { day == 7 ? 1 : day + 1 }
        var best: (length: Int, after: Int)?
        for first in 1...7 where weekend.contains(first) {
            let previous = first == 1 ? 7 : first - 1
            if weekend.contains(previous) { continue }
            var length = 0
            var day = first
            while weekend.contains(day), length < 7 {
                length += 1
                day = next(day)
            }
            if length == 7 { break }
            if best == nil || length > best!.length { best = (length, day) }
        }
        return best?.after ?? 1
    }

    /// The seven days of the school week that holds `anchor`, starting on the first day of the week,
    /// weekend days included (013 FR-002).
    static func days(anchor: LocalDate, weekendDays: [Int]) -> [LocalDate] {
        let offset = (isoWeekday(anchor) - start(weekendDays: weekendDays) + 7) % 7
        let first = adding(-offset, to: anchor)
        return (0..<7).map { adding($0, to: first) }
    }

    /// The table's days for `days`: full weekday names, short dates in the school's digits, today
    /// marked and weekly rest days shaded.
    static func tableDays(
        days: [LocalDate], today: LocalDate?, weekendDays: [Int], language: String, monthNames: String?,
        digits: SchoolDigits = SchoolDigits()
    ) -> [MbWeekTableDay] {
        days.map { day in
            MbWeekTableDay(
                label: weekdayName(day, language: language),
                dateLabel: formatShortDate(day, language: language, monthNames: monthNames, digits: digits),
                dayNumber: digits.format(String(day.day)),
                isToday: day == today,
                restDay: weekendDays.contains(isoWeekday(day))
            )
        }
    }

    /// ISO weekday: 1 Monday to 7 Sunday.
    static func isoWeekday(_ date: LocalDate) -> Int {
        date.weekday == 1 ? 7 : date.weekday - 1
    }

    static func adding(_ days: Int, to date: LocalDate) -> LocalDate {
        var components = DateComponents()
        components.year = date.year
        components.month = date.month
        components.day = date.day
        guard let start = utc.date(from: components),
              let moved = utc.date(byAdding: .day, value: days, to: start)
        else { return date }
        let parts = utc.dateComponents([.year, .month, .day], from: moved)
        guard let year = parts.year, let month = parts.month, let day = parts.day else { return date }
        return LocalDate(year: year, month: month, day: day) ?? date
    }

    private static let utc: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC") ?? .gmt
        return calendar
    }()
}

private let wideFrom: CGFloat = 600
private let touchTarget: CGFloat = 44
private let minLane: CGFloat = 96
private let hourBase: CGFloat = 64
private let clusterPrefix = "cluster:"

private struct WidthKey: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

/// Week table · جدول الأسبوع (013 FR-001..FR-007; 015 FR-033): all seven days on one time axis.
/// From 600 points up every day is a column. Below it, one day is shown on the axis with a switcher
/// of the seven days (full names, dates, shaded rest days; today selected first), which wraps instead
/// of scrolling so no day is hidden. Overlapping lessons sit side by side and each is a 44-point target
/// that opens its details; when more overlap than fit, the cell says how many and opens them all. The
/// axis grows with the person's text size so nothing is cut off.
struct MbWeekTable: View {
    let days: [MbWeekTableDay]
    let lessons: [MbLesson]
    /// Identifies the week; changing it resets the selected day and lesson.
    var weekKey = ""
    var initialDay: Int?
    /// Optional server-supplied lesson counts per day index (067 FR-025); falls back to non-cancelled lessons when nil.
    var dayCounts: [Int: Int]? = nil
    /// Optional tap handler (067: opens the 066 edit sheet on editable office timetables).
    var onSelectLesson: ((String) -> Void)? = nil

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @ScaledMetric(relativeTo: .body) private var scaledHour: CGFloat = hourBase
    @State private var chosenDay: Int?
    @State private var selection: String?
    @State private var width: CGFloat = 0

    init(
        days: [MbWeekTableDay], lessons: [MbLesson], weekKey: String = "", initialDay: Int? = nil,
        dayCounts: [Int: Int]? = nil, onSelectLesson: ((String) -> Void)? = nil
    ) {
        self.days = days
        self.lessons = lessons
        self.weekKey = weekKey
        self.initialDay = initialDay
        self.dayCounts = dayCounts
        self.onSelectLesson = onSelectLesson
    }

    /// How much taller than the base the axis is at the person's text size (1 to 2).
    private var scale: CGFloat { min(max(scaledHour / hourBase, 1), 2) }
    private var hourHeight: CGFloat { hourBase * scale }
    private var minMinutes: Int { Int((touchTarget / (hourHeight / 60)).rounded(.up)) }
    private var separator: String { l10n.language == .ar ? "، " : ", " }

    private var byDay: [Int: [PlacedLesson]] {
        Dictionary(uniqueKeysWithValues: days.indices.map { index in
            (index, placeLessons(lessons.filter { $0.dayIndex == index }, minMinutes: minMinutes))
        })
    }

    var body: some View {
        if days.isEmpty {
            EmptyView()
        } else {
            let placed = byDay
            let hours = axisHours(placed.values.flatMap { $0 })
            let first = weekTableFirstDay(days: days, lessonCounts: placed.mapValues(\.count), initialDay: initialDay)
            let shown = min(max(chosenDay ?? first, 0), days.count - 1)
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if width >= wideFrom {
                    wideTable(placed: placed, hours: hours)
                } else {
                    oneDay(placed: placed, hours: hours, shown: shown)
                }
                let details = selectedLessons(placed: placed)
                if !details.isEmpty {
                    VStack(spacing: Tokens.Space.s2) {
                        ForEach(details) { lessonDetails($0) }
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(GeometryReader { Color.clear.preference(key: WidthKey.self, value: $0.size.width) })
            .onPreferenceChange(WidthKey.self) { width = $0 }
            .onChange(of: weekKey) { _, _ in
                chosenDay = nil
                selection = nil
            }
        }
    }

    // MARK: Selection

    /// The lessons a selection stands for: one lesson, or every lesson of an overflow cell.
    private func selectedLessons(placed: [Int: [PlacedLesson]]) -> [MbLesson] {
        guard let selection else { return [] }
        if selection.hasPrefix(clusterPrefix) {
            let parts = selection.dropFirst(clusterPrefix.count).split(separator: ":")
            guard parts.count == 2, let day = Int(parts[0]), let cluster = Int(parts[1]) else { return [] }
            return clusterOf(placed[day] ?? [], cluster: cluster)
        }
        return placed.values.flatMap { $0 }.first { $0.lesson.id == selection }.map { [$0.lesson] } ?? []
    }

    private func toggle(_ key: String) {
        selection = selection == key ? nil : key
    }

    // MARK: Phone: one day

    private func oneDay(placed: [Int: [PlacedLesson]], hours: ClosedRange<Int>, shown: Int) -> some View {
        let day = days[shown]
        let dayLessons = placed[shown] ?? []
        let counts = Dictionary(uniqueKeysWithValues: days.indices.map { index in
            (index, dayCounts?[index] ?? (placed[index] ?? []).filter { !$0.lesson.cancelled }.count)
        })
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: l10n.t("wg-choose-day"))
                .mbText(theme.type.caption)
                .foregroundStyle(theme.colors.fg2)
                .accessibilityAddTraits(.isHeader)
            daySwitcher(counts: counts, shown: shown)
            if dayLessons.isEmpty {
                emptyDay(day)
            } else {
                HStack(alignment: .top, spacing: 0) {
                    timeAxis(hours: hours)
                    dayBody(dayIndex: shown, placed: dayLessons, hours: hours, shaded: day.restDay)
                }
            }
        }
    }

    /// One row of equal cells, which scrolls to the chosen day when large text makes the names wider (009 FR-031).
    private func daySwitcher(counts: [Int: Int], shown: Int) -> some View {
        ViewThatFits(in: .horizontal) {
            dayCells(counts: counts, shown: shown)
            ScrollViewReader { proxy in
                ScrollView(.horizontal, showsIndicators: false) { dayCells(counts: counts, shown: shown) }
                    .onAppear { proxy.scrollTo(shown, anchor: .center) }
                    .onChange(of: shown) { _, day in proxy.scrollTo(day, anchor: .center) }
            }
        }
    }

    private func dayCells(counts: [Int: Int], shown: Int) -> some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        // The weekday, and under it the day of the month (no month: the week is one page).
        return HStack(spacing: 4) {
            ForEach(Array(days.enumerated()), id: \.offset) { index, day in
                let on = index == shown
                Button {
                    chosenDay = index
                    selection = nil
                } label: {
                    VStack(spacing: 2) {
                        Text(verbatim: day.label)
                            .mbText(theme.type.caption).fontWeight(.semibold)
                            .foregroundStyle(on ? colors.onMain : day.restDay ? colors.fg2 : colors.fg)
                            .lineLimit(1)
                        if let number = day.dayNumber {
                            Text(verbatim: number)
                                .mbText(theme.type.bodyStrong)
                                .foregroundStyle(on ? colors.onMain : colors.fg2)
                                .lineLimit(1)
                        }
                        if let count = counts[index], count > 0 {
                            Text(verbatim: digits.format(String(count)))
                                .mbText(theme.type.caption).fontWeight(.semibold)
                                .monospacedDigit()
                                .foregroundStyle(on ? colors.onMain : colors.mainText)
                                .padding(.horizontal, 5)
                                .frame(minWidth: 18, minHeight: 16)
                                .background(on ? colors.onMain.opacity(0.20) : colors.mainTint, in: Capsule())
                        }
                    }
                    .padding(.horizontal, 2)
                    .padding(.vertical, 6)
                    .frame(maxWidth: .infinity, minHeight: touchTarget)
                    .background(on ? colors.main : day.restDay ? colors.surface : colors.raised, in: shape)
                    .overlay(
                        shape.strokeBorder(
                            day.isToday ? colors.main : colors.line, lineWidth: day.isToday ? 2 : Tokens.Size.hair
                        )
                    )
                    .contentShape(shape)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(spoken(day, lessonCount: counts[index] ?? 0))
                .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
            }
        }
    }

    /// "الأحد، 6 ديسمبر، اليوم، عطلة أسبوعية، 3 حصص".
    private func spoken(_ day: MbWeekTableDay, lessonCount: Int?) -> String {
        [
            day.label, day.dateLabel,
            day.isToday ? l10n.t("wg-today") : nil,
            day.restDay ? l10n.t("wg-rest-day") : nil,
            lessonCount.map { $0 == 0 ? l10n.t("wg-day-empty") : digits.format(l10n.t("wg-cluster-count", $0)) },
        ].compactMap { $0 }.joined(separator: separator)
    }

    private func emptyDay(_ day: MbWeekTableDay) -> some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        return VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: day.label).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
            Text(verbatim: l10n.t(day.restDay ? "wg-rest-day" : "wg-day-empty"))
                .mbText(theme.type.small).foregroundStyle(colors.fg2)
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(day.restDay ? colors.surface : colors.raised, in: shape)
        .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
        .accessibilityElement(children: .combine)
    }

    // MARK: Axis and days

    private var axisWidth: CGFloat { 44 * scale }

    private func timeAxis(hours: ClosedRange<Int>) -> some View {
        ZStack(alignment: .topLeading) {
            ForEach(Array(hours.lowerBound..<hours.upperBound), id: \.self) { hour in
                Text(verbatim: digits.format(String(format: "%02d:00", hour)))
                    .mbText(theme.type.caption)
                    .monospacedDigit()
                    .foregroundStyle(theme.colors.fg2)
                    .lineLimit(1)
                    .fixedSize()
                    .padding(.top, hourHeight * CGFloat(hour - hours.lowerBound) + 2)
            }
        }
        .frame(width: axisWidth, height: hourHeight * CGFloat(hours.upperBound - hours.lowerBound), alignment: .topLeading)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(l10n.t("wg-time-axis"))
    }

    private func wideTable(placed: [Int: [PlacedLesson]], hours: ClosedRange<Int>) -> some View {
        let colors = theme.colors
        return VStack(spacing: 0) {
            HStack(spacing: 0) {
                Color.clear.frame(width: axisWidth, height: 1)
                ForEach(Array(days.enumerated()), id: \.offset) { _, day in
                    VStack(spacing: 0) {
                        Text(verbatim: day.label)
                            .mbText(theme.type.small).fontWeight(.semibold)
                            .foregroundStyle(day.isToday ? colors.mainText : colors.fg)
                            .multilineTextAlignment(.center)
                            .lineLimit(2)
                        if let date = day.dateLabel {
                            Text(verbatim: date).mbText(theme.type.caption).foregroundStyle(colors.fg2).lineLimit(1)
                        }
                        if day.isToday {
                            Text(verbatim: l10n.t("wg-today")).mbText(theme.type.caption).foregroundStyle(colors.mainText).lineLimit(1)
                        }
                    }
                    .padding(.horizontal, 2)
                    .padding(.vertical, 4)
                    .frame(maxWidth: .infinity)
                    .background(day.restDay ? colors.surface : colors.bg)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(spoken(day, lessonCount: nil))
                }
            }
            HStack(alignment: .top, spacing: 0) {
                timeAxis(hours: hours)
                ForEach(Array(days.enumerated()), id: \.offset) { index, day in
                    dayBody(dayIndex: index, placed: placed[index] ?? [], hours: hours, shaded: day.restDay)
                        .frame(maxWidth: .infinity)
                }
            }
        }
    }

    /// One day's lessons on the shared axis: hour lines, then each lesson in its lane or its overflow cell.
    private func dayBody(dayIndex: Int, placed: [PlacedLesson], hours: ClosedRange<Int>, shaded: Bool) -> some View {
        let colors = theme.colors
        let totalHeight = hourHeight * CGFloat(hours.upperBound - hours.lowerBound)
        let perMinute = hourHeight / 60
        let clusters = Dictionary(grouping: placed, by: \.cluster)
        return GeometryReader { proxy in
            let fit = max(Int(proxy.size.width / minLane), 1)
            ZStack(alignment: .topLeading) {
                ForEach(Array(hours.lowerBound..<hours.upperBound), id: \.self) { hour in
                    Rectangle().fill(colors.line)
                        .frame(height: Tokens.Size.hair)
                        .padding(.top, hourHeight * CGFloat(hour - hours.lowerBound))
                        .frame(maxWidth: .infinity, alignment: .top)
                        .accessibilityHidden(true)
                }
                ForEach(clusters.keys.sorted(), id: \.self) { cluster in
                    let members = clusters[cluster] ?? []
                    let lanes = members.first?.lanes ?? 1
                    if lanes <= fit {
                        ForEach(members, id: \.lesson.id) { member in
                            let laneWidth = proxy.size.width / CGFloat(lanes)
                            lessonBlock(member)
                                .frame(width: laneWidth, height: perMinute * CGFloat(member.visualEnd - member.lesson.startMinute))
                                .padding(.leading, laneWidth * CGFloat(member.lane))
                                .padding(.top, perMinute * CGFloat(member.lesson.startMinute - hours.lowerBound * 60))
                        }
                    } else {
                        let start = members.map(\.lesson.startMinute).min() ?? 0
                        let end = members.map(\.visualEnd).max() ?? start
                        overflowCell(count: members.count, key: "\(clusterPrefix)\(dayIndex):\(cluster)")
                            .frame(width: proxy.size.width, height: perMinute * CGFloat(end - start))
                            .padding(.top, perMinute * CGFloat(start - hours.lowerBound * 60))
                    }
                }
            }
            .frame(width: proxy.size.width, height: totalHeight, alignment: .topLeading)
        }
        .frame(height: totalHeight)
        .background(shaded ? colors.surface : colors.bg)
        .overlay(Rectangle().strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
    }

    private func lessonBlock(_ placed: PlacedLesson) -> some View {
        let colors = theme.colors
        let lesson = placed.lesson
        let selected = selection == lesson.id
        // 039 FR-017: an extra session keeps its own accent (the second colour); a cancelled one keeps the cancelled style.
        let extra = lesson.extra && !lesson.cancelled
        let flagged = lesson.statusWord != nil && !extra
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        let words = [lesson.group, lesson.timeLabel, lesson.room, lesson.teacher, lesson.statusWord, lesson.extraType].compactMap { $0 }
        return Button {
            if let onSelectLesson { onSelectLesson(lesson.id) } else { toggle(lesson.id) }
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                Text(verbatim: lesson.group)
                    .mbText(theme.type.small).fontWeight(.semibold)
                    .strikethrough(lesson.cancelled)
                    .foregroundStyle(lesson.cancelled ? colors.fg2 : colors.mainText)
                    .lineLimit(2)
                Text(verbatim: isolate(lesson.timeLabel))
                    .mbText(theme.type.caption).monospacedDigit()
                    .foregroundStyle(colors.fg2)
                    .lineLimit(1)
                // Before the room, so an hour-long block still shows it.
                if let word = lesson.statusWord {
                    // An extra session's type rides on its word's line, so a one-hour block still shows it (039 FR-017).
                    HStack(spacing: 2) {
                        if extra { MbIconImage(name: "plus", size: 12, color: colors.fg).accessibilityHidden(true) }
                        Text(verbatim: [word, extra ? lesson.extraType : nil].compactMap { $0 }.joined(separator: " · "))
                            .mbText(theme.type.caption).fontWeight(.semibold)
                            .foregroundStyle(colors.fg).lineLimit(1)
                    }
                }
                if let room = lesson.room {
                    Text(verbatim: room).mbText(theme.type.caption).foregroundStyle(colors.fg2).lineLimit(1)
                }
            }
            .padding(.horizontal, 4)
            .padding(.vertical, 2)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(lesson.cancelled ? colors.surface : extra ? colors.secondUi.opacity(0.14) : colors.mainTint, in: shape)
            .overlay(
                shape.strokeBorder(
                    selected ? colors.main : extra ? colors.secondUi : flagged ? colors.late : colors.line,
                    lineWidth: selected ? 2 : (flagged || extra) ? 1.5 : Tokens.Size.hair
                )
            )
            .clipShape(shape)
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .padding(1)
        .accessibilityLabel(words.joined(separator: separator))
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }

    private func overflowCell(count: Int, key: String) -> some View {
        let colors = theme.colors
        let selected = selection == key
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        let label = l10n.t("wg-overflow", count)
        return Button { toggle(key) } label: {
            Text(verbatim: label)
                .mbText(theme.type.small).fontWeight(.semibold)
                .foregroundStyle(colors.mainText)
                .multilineTextAlignment(.center)
                .padding(4)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(colors.mainTint, in: shape)
                .overlay(shape.strokeBorder(selected ? colors.main : colors.late, lineWidth: selected ? 2 : 1.5))
                .contentShape(shape)
        }
        .buttonStyle(.plain)
        .padding(1)
        .accessibilityLabel(label)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }

    // MARK: Details

    @ViewBuilder private func lessonDetails(_ lesson: MbLesson) -> some View {
        let colors = theme.colors
        let card = VStack(alignment: .leading, spacing: 4) {
            Text(verbatim: l10n.t("wg-session-details"))
                .mbText(theme.type.caption).foregroundStyle(colors.fg2)
                .accessibilityAddTraits(.isHeader)
            Text(verbatim: lesson.group).mbText(theme.type.heading).foregroundStyle(colors.fg)
            if let word = lesson.statusWord { MbStatusChip(kind: .neutral, label: word) }
            if let type = lesson.extraType { detailLine(l10n.t("extra-detail-type"), type) }
            Text(verbatim: isolate(lesson.timeLabel)).mbText(theme.type.body).monospacedDigit().foregroundStyle(colors.fg)
            if let room = lesson.room { detailLine(l10n.t("timetable-field-room"), room) }
            if let teacher = lesson.teacher { detailLine(l10n.t("timetable-field-teacher"), teacher) }
            ForEach(lesson.notes, id: \.self) {
                Text(verbatim: $0).mbText(theme.type.small).foregroundStyle(colors.fg2)
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
        if let onSelectLesson {
            Button { onSelectLesson(lesson.id) } label: { card }
                .buttonStyle(.plain)
                .accessibilityElement(children: .combine)
        } else {
            card.accessibilityElement(children: .contain)
        }
    }

    private func detailLine(_ label: String, _ value: String) -> some View {
        HStack(spacing: 6) {
            Text(verbatim: label).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Text(verbatim: value).mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(theme.colors.fg)
        }
        .accessibilityElement(children: .combine)
    }
}
