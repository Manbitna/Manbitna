import SwiftUI

/// 019 US1 to US3 (Android `SubjectWeekScreen`): the week of one group, teacher, room or student. The office can
/// switch to an open draft read as that week; the week links to the other subjects the viewer may open;
/// overlapping sessions carry the overlap word; holidays and closures are listed under the table. A refused or
/// unknown subject reads as unavailable, never as an empty week.
struct SubjectWeekView: View {
    @State private var model: SubjectWeekModel
    let monthNames: String?
    let onOpenSubject: (WeekSubject) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(model: SubjectWeekModel, monthNames: String?, onOpenSubject: @escaping (WeekSubject) -> Void) {
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.onOpenSubject = onOpenSubject
    }

    private var language: String { l10n.language.rawValue }

    var body: some View {
        let days = model.days
        SchedPage {
            SchedHeading(text: model.heading.map { l10n.t(model.subject.kind.titleKey, $0.name) } ?? l10n.t("subject-timetable-action"))
                .accessibilityIdentifier("subject.week.title")
            if let draft = model.draft {
                Text(verbatim: l10n.t("subject-week-draft") + " · " + draft.label)
                    .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            }
            FailureBanner(failure: model.failure, onRetry: { Task { await model.load() } }) { model.failure = nil }
            if model.heading?.active == false {
                MbBanner(kind: .info, text: l10n.t("subject-week-inactive"))
            }
            if model.office && !model.drafts.isEmpty { versions }
            navigator(days: days)
            table(days: days)
            ForEach(model.exceptions, id: \.date) { day in
                MbListRow(primary: day.names.joined(separator: " · "), secondary: dateLabel(day.date))
            }
            ForEach(Array(model.links.enumerated()), id: \.offset) { _, link in
                MbListRow(primary: link.1) { onOpenSubject(link.0) }
            }
        }
        .task { await model.loadContext() }
        .task(id: "\(model.offset)|\(model.draftId ?? "")") { await model.load() }
        .refreshable { await model.load() }
    }

    /// The timetable in force, then each open draft (FR-013).
    private var versions: some View {
        VStack(alignment: .leading, spacing: 6) {
            MbSectionHeader(text: l10n.t("subject-week-versions"))
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                MbButton(l10n.t("subject-week-in-force"), variant: model.draftId == nil ? .primary : .secondary) { model.show(draft: nil) }
                ForEach(model.drafts) { draft in
                    MbButton(
                        l10n.t("subject-week-draft-label", draft.label, dateLabel(draft.effectiveFrom, weekday: false)),
                        variant: model.draftId == draft.id ? .primary : .secondary
                    ) { model.show(draft: draft.id) }
                }
            }
        }
    }

    private func navigator(days: [LocalDate]) -> some View {
        let label = l10n.t(
            "schedule-week-label",
            formatShortDate(days[0], language: language, monthNames: monthNames, digits: digits),
            formatShortDate(days[days.count - 1], language: language, monthNames: monthNames, digits: digits)
        )
        return VStack(alignment: .leading, spacing: 6) {
            Text(verbatim: label)
                .mbText(theme.type.bodyStrong).fontWeight(.semibold).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("subject.week.label")
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                MbButton(l10n.t("schedule-week-prev"), variant: .secondary) { model.previous() }
                if model.offset != 0 { MbButton(l10n.t("wg-current-week"), variant: .secondary) { model.current() } }
                MbButton(l10n.t("schedule-week-next"), variant: .secondary) { model.next() }
            }
        }
    }

    @ViewBuilder private func table(days: [LocalDate]) -> some View {
        let week = model.sessions.map(\.week)
        let lessons = FamilyWeekLogic.lessons(
            sessions: week, days: days, l10n: l10n, digits: digits, overlapping: SubjectWeekLogic.overlapping(week)
        )
        if !lessons.isEmpty {
            MbWeekTable(
                days: SchoolWeek.tableDays(
                    days: days, today: model.today, weekendDays: model.weekendDays,
                    language: language, monthNames: monthNames, digits: digits
                ),
                lessons: lessons, weekKey: FamilyWeekLogic.iso(days[0]),
                initialDay: model.focus.flatMap { days.firstIndex(of: $0) }
            )
        } else {
            switch model.answer {
            case .received:
                MbEmptyState(text: l10n.t("subject-week-empty"), icon: "calendar-days").frame(maxWidth: .infinity, minHeight: 240)
            case .unavailable:
                MbEmptyState(text: l10n.t("android-schedule-unavailable"), icon: "calendar-days").frame(maxWidth: .infinity, minHeight: 240)
            case .waiting:
                MbSkeleton(rows: 4)
            }
        }
    }

    private func dateLabel(_ iso: String, weekday: Bool = true) -> String {
        guard let date = LocalDate(iso: iso) else { return iso }
        let short = formatShortDate(date, language: language, monthNames: monthNames, digits: digits)
        return weekday ? weekdayName(date, language: language) + " " + short : short
    }
}
