import SwiftUI

/// The child's week (P41; Android `FamilyWeekScreen`, `schedule/WeekTimetable.kt`, 015 FR-033, FR-035): the week as
/// a seven-day table on a time axis (a day switcher on a phone), previous, next and current week, and the
/// child's whole stored name. Only an answer from the school may say the week is empty; no answer says unavailable.
struct FamilyWeekContent: View {
    let monthNames: String?

    @MbKept private var model: FamilyWeekModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(subject: FamilySubject, context: PageContext) {
        monthNames = context.app.context?.school.monthNames
        let focus = context.route.date.flatMap { LocalDate(iso: $0) }
        _model = MbKept(wrappedValue: FamilyWeekModel(
            subject: subject, reader: context.familyReader, membershipId: context.familyMembershipId,
            today: FamilyClock.today(zone: context.app.context?.school.timezone), focus: focus,
            weekendDays: context.app.weekendDays, onFailure: context.familyFailure
        ), "family.week.\(subject.id)" + (focus.map { ".\(FamilyWeekLogic.iso($0))" } ?? ""))
    }

    var body: some View {
        let colors = theme.colors
        let days = model.days
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure = model.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.load() } }
                    )
                }
                MbWeekNavigator(
                    days: days, monthNames: monthNames, showsCurrent: model.offset != 0, identifier: "family.week.label",
                    onPrevious: model.previous, onCurrent: model.current, onNext: model.next
                )
                table(days: days)
            }
            .padding(Tokens.Space.s4)
        }
        .mbLoad(id: model.offset, owner: model) { await model.load(); return model.failure == nil }
    }

    @ViewBuilder private func table(days: [LocalDate]) -> some View {
        let lessons = FamilyWeekLogic.lessons(
            sessions: model.sessions, days: days, l10n: l10n, digits: digits, monthNames: monthNames
        )
        if !lessons.isEmpty {
            MbWeekTable(
                days: SchoolWeek.tableDays(
                    days: days, today: model.today, weekendDays: model.weekendDays,
                    language: l10n.language.rawValue, monthNames: monthNames, digits: digits
                ),
                lessons: lessons, weekKey: FamilyWeekLogic.iso(days[0]),
                initialDay: model.focus.flatMap { days.firstIndex(of: $0) }
            )
        } else {
            switch model.answer {
            case .received:
                MbEmptyState(text: l10n.t("schedule-family-empty"), icon: "calendar-days")
                    .frame(maxWidth: .infinity, minHeight: 240)
            case .unavailable:
                MbEmptyState(text: l10n.t("android-schedule-unavailable"), icon: "calendar-days")
                    .frame(maxWidth: .infinity, minHeight: 240)
            case .waiting:
                MbSkeleton(rows: 4)
            }
        }
    }
}
