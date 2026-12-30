import SwiftUI

/// One dated class meeting, as Today and the week agenda list it (028 M02, M03; Android `SessionBlocks`).
struct DatedLesson: Identifiable, Equatable, Sendable {
    var id: String
    var groupId: String
    var group: String
    var date: String
    var start: String
    var end: String
    var teacher: String?
    var room: String?
    var cancelled: Bool
    var notes: [String] = []
    /// 039 FR-017: an extra session's type and note.
    var extra: ExtraMark? = nil

    /// Its own screen; the group and date describe it before its register exists (028 FR-005, R3).
    var route: SchoolRoute { SchoolRoute(.Register, id: id, relatedId: groupId, date: date) }
    var from: String { String(start.prefix(5)) }
    var to: String { String(end.prefix(5)) }
}

enum LessonTag: Equatable { case cancelled, late, now, done }

/// `outstanding` is the registers not yet sent for the days shown, nil when unknown: then nothing is claimed
/// late or done. A daily register keeps its group's other lessons of that day untagged.
func lessonTag(_ lesson: DatedLesson, today: String, time: String, outstanding: [OutstandingRegister]?) -> LessonTag? {
    if lesson.cancelled { return .cancelled }
    if outstanding?.contains(where: { $0.sessionId == lesson.id && $0.overdue }) == true { return .late }
    if lesson.date == today, lesson.from <= time, time < lesson.to { return .now }
    let ended = lesson.date < today || lesson.date == today && lesson.to <= time
    let pending = outstanding?.contains { $0.groupId == lesson.groupId && $0.sessionDate == lesson.date }
    return ended && pending == false ? .done : nil
}

/// The school's date (`2026-12-17`) and clock (`18:05`) now.
func schoolClock(_ zone: TimeZone, now: Date = Date()) -> (date: String, time: String) {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = zone
    let p = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: now)
    return (
        String(format: "%04d-%02d-%02d", p.year ?? 0, p.month ?? 0, p.day ?? 0),
        String(format: "%02d:%02d", p.hour ?? 0, p.minute ?? 0)
    )
}

/// One block per exact interval, in time order, so partly overlapping lessons keep their own headings (M03).
struct LessonBlocks: View {
    let lessons: [DatedLesson]
    let tag: (DatedLesson) -> LessonTag?
    /// Reminds the teacher of a late register; nil for a lesson that has nothing to remind about.
    var remind: (DatedLesson) -> (() -> Void)? = { _ in nil }
    let open: (DatedLesson) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var blocks: [(key: String, lessons: [DatedLesson])] {
        Dictionary(grouping: lessons) { timeRange($0.from, $0.to, digits) }
            .sorted { $0.key < $1.key }
            .map { ($0.key, $0.value.sorted { $0.group.localizedStandardCompare($1.group) == .orderedAscending }) }
    }

    var body: some View {
        ForEach(blocks, id: \.key) { block in
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: [block.key, digits.format(l10n.t("sessions-count", block.lessons.count))].joined(separator: " · "))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
                        .accessibilityAddTraits(.isHeader)
                        .layoutPriority(1)
                    MbHairline()
                }
                MbListCard {
                    ForEach(block.lessons) { lesson in row(lesson, last: lesson.id == block.lessons.last?.id) }
                }
            }
        }
    }

    private func row(_ lesson: DatedLesson, last: Bool) -> some View {
        let detail = [lesson.teacher ?? l10n.t("schedule-no-teacher"), lesson.room, lesson.extra?.type].compactMap { $0 } + lesson.notes
        return MbListRow(
            primary: lesson.group, secondary: detail.joined(separator: " · "), showDivider: !last,
            trailingIsAction: remind(lesson) != nil,
            onTap: { open(lesson) },
            trailing: {
                HStack(spacing: Tokens.Space.s2) {
                    if lesson.extra != nil && !lesson.cancelled { ExtraMarkChip() }
                    if let tag = tag(lesson) { LessonChip(tag: tag) }
                    if let remind = remind(lesson) {
                        MbIconButton(icon: "bell", label: l10n.t("home-remind"), action: remind).accessibilityIdentifier("lesson.remind")
                    } else {
                        MbChevron()
                    }
                }
            }
        )
        .accessibilityIdentifier("lesson.row")
    }
}

struct LessonChip: View {
    let tag: LessonTag
    @Environment(\.l10n) private var l10n

    /// The words and colours «اليوم» uses for the same states.
    static func look(_ tag: LessonTag) -> (kind: MbStatusKind, key: String) {
        switch tag {
        case .cancelled: (.neutral, "schedule-chip-cancelled")
        case .late: (.absent, "outstanding-overdue")
        case .now: (.present, "home-running-tag")
        case .done: (.present, "register-status-submitted")
        }
    }

    var body: some View {
        let look = Self.look(tag)
        MbStatusChip(kind: look.kind, label: l10n.t(look.key), showsIcon: false)
    }
}

/// 039 FR-017: «حصة إضافية» with a plus in the school's second colour, so colour is never the only signal.
struct ExtraMarkChip: View {
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        HStack(spacing: 4) {
            MbIconImage(name: "plus", size: 12, color: colors.fg)
            Text(verbatim: l10n.t("extra-mark")).mbText(theme.type.caption).fontWeight(.semibold).foregroundStyle(colors.fg).lineLimit(1)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 3)
        .background(colors.secondUi.opacity(0.14), in: Capsule())
        .overlay(Capsule().strokeBorder(colors.secondUi, lineWidth: 1))
        .accessibilityElement(children: .combine)
    }
}
