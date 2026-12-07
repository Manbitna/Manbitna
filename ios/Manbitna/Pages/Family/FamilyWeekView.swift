import SwiftUI

/// The child's week (P41; Android `FamilyWeekScreen`, `schedule/WeekTimetable.kt`, 015 FR-033, FR-035): the week as
/// a seven-day table on a time axis (a day switcher on a phone), previous, next and current week, and the
/// child's whole stored name. Only an answer from the school may say the week is empty; no answer says unavailable.
struct FamilyWeekContent: View {
    let monthNames: String?

    @State private var model: FamilyWeekModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(subject: FamilySubject, context: PageContext) {
        monthNames = context.app.context?.school.monthNames
        _model = State(initialValue: FamilyWeekModel(
            subject: subject, reader: context.familyReader, membershipId: context.familyMembershipId,
            today: FamilyClock.today(zone: context.app.context?.school.timezone),
            weekendDays: context.app.weekendDays, onFailure: context.familyFailure
        ))
    }

    var body: some View {
        let colors = theme.colors
        let days = model.days
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: l10n.t("schedule-family-title"))
                        .mbText(theme.type.title).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    Text(verbatim: model.subject.name)
                        .mbText(theme.type.body).foregroundStyle(colors.fg2)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityIdentifier("family.week.child")
                }
                if let failure = model.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.load() } }
                    )
                }
                navigator(days: days)
                table(days: days)
            }
            .padding(Tokens.Space.s4)
        }
        .refreshable { await model.load() }
        .task(id: model.offset) { await model.load() }
    }

    private func navigator(days: [LocalDate]) -> some View {
        let language = l10n.language.rawValue
        let label = l10n.t(
            "schedule-week-label",
            formatShortDate(days[0], language: language, monthNames: monthNames, digits: digits),
            formatShortDate(days[days.count - 1], language: language, monthNames: monthNames, digits: digits)
        )
        return VStack(alignment: .leading, spacing: 6) {
            Text(verbatim: label)
                .mbText(theme.type.bodyStrong).fontWeight(.semibold).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("family.week.label")
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                MbButton(l10n.t("schedule-week-prev"), variant: .secondary) { model.previous() }
                if model.offset != 0 { MbButton(l10n.t("wg-current-week"), variant: .secondary) { model.current() } }
                MbButton(l10n.t("schedule-week-next"), variant: .secondary) { model.next() }
            }
        }
    }

    @ViewBuilder private func table(days: [LocalDate]) -> some View {
        let lessons = FamilyWeekLogic.lessons(sessions: model.sessions, days: days, l10n: l10n, digits: digits)
        if !lessons.isEmpty {
            MbWeekTable(
                days: SchoolWeek.tableDays(
                    days: days, today: model.today, weekendDays: model.weekendDays,
                    language: l10n.language.rawValue, monthNames: monthNames, digits: digits
                ),
                lessons: lessons, weekKey: FamilyWeekLogic.iso(days[0])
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
