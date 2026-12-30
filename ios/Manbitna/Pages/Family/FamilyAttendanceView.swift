import SwiftUI

/// The child's attendance (P41; Android `family/FamilyAttendanceScreens.kt` and the today card of
/// `home/family/FamilyHomeScreens.kt`, 015 FR-004, FR-033, FR-035): what today says, the week so far and the
/// released history, newest first, scrolling. States and dates are written in the app language and the
/// school's digits; loading, nothing published and unavailable are told apart: loading never says "no attendance".
struct FamilyAttendanceContent: View {
    let monthNames: String?
    private let app: AppModel
    private let several: Bool
    private let source: any QueueSource

    @MbKept private var model: FamilyAttendanceModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(subject: FamilySubject, several: Bool = false, context: PageContext) {
        let zone = context.app.context?.school.timezone
        monthNames = context.app.context?.school.monthNames
        app = context.app
        self.several = several
        source = LiveQueueSource(api: context.app.api, membershipId: context.familyMembershipId)
        _model = MbKept(wrappedValue: FamilyAttendanceModel(
            subject: subject, reader: context.familyReader, membershipId: context.familyMembershipId,
            today: FamilyClock.today(zone: zone), weekendDays: context.app.weekendDays, onFailure: context.familyFailure
        ), "family.attendance.\(subject.id)")
    }

    private var words: MbAttendanceWords {
        let catalog = MbAttendanceWords.localized(l10n)
        return model.attendance?.words(fallback: catalog) ?? catalog
    }

    private var stripWords: MbAttendanceWords {
        let catalog = MbAttendanceWords.localized(l10n)
        return model.attendance?.stripWords(fallback: catalog, full: .full(l10n)) ?? catalog
    }

    var body: some View {
        let subject = model.subject
        RowsView(
            source: source, path: subject.isOwn ? "my-attendance" : "children/\(subject.id)/attendance",
            printPath: subject.isOwn ? "/me/attendance/print" : "/children/\(subject.id)/attendance/print",
            title: l10n.t("sessions-title"), emptyText: l10n.t("family-attendance-empty"),
            header: AnyView(header), onRefresh: { await model.load() }
        )
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let failure = model.failure {
                MbBanner(
                    kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                    onAction: { Task { await model.load() } }
                )
            }
            todayCard
            // 059: the same button as on Home.
            if !model.subject.isOwn {
                ReportAbsenceBlock(app: app, studentId: model.subject.id, childName: several ? model.subject.name : nil)
            }
            MbSectionHeader(text: l10n.t("sessions-title"))
        }
        .padding(.top, Tokens.Space.s3)
    }

    // MARK: Today and the week

    private var todayCard: some View {
        let colors = theme.colors
        let language = l10n.language.rawValue
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: l10n.t(
                "family-today-overline", formatDayDate(model.today, language: language, monthNames: monthNames, digits: digits)
            ))
            .mbText(theme.type.small).foregroundStyle(colors.fg2)
            todayStatus
            MbHairline()
            weekSummary
            MbWeekStrip(days: stripDays)
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, 14)
        .mbCard()
        // The tab and the band's switcher name the page and the child; screen readers still hear whose it is.
        .accessibilityElement(children: .contain)
        .accessibilityLabel(model.attendance?.studentName ?? model.subject.name)
        .accessibilityIdentifier("family.attendance.child")
    }

    @ViewBuilder private var todayStatus: some View {
        let colors = theme.colors
        switch model.todayStatus {
        case .marked:
            let mark = FamilyAttendanceLogic.dayMark(model.todayEntries)
            HStack(spacing: 10) {
                MbStatusChip(kind: MbStatusKind(mark: mark), label: words.label(of: mark))
                if let arrival = FamilyAttendanceLogic.arrival(model.todayEntries) {
                    Text(verbatim: FamilyAttendanceLogic.arrivalLine(arrival, l10n: l10n, digits: digits))
                        .mbText(theme.type.body).foregroundStyle(colors.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        case .notPublished:
            // A class is scheduled but its mark is not released: never read as absent or present.
            HStack(spacing: 10) {
                MbStatusChip(kind: .unmarked, label: l10n.t("family-not-published-short"))
                Text(verbatim: l10n.t("family-today-not-published"))
                    .mbText(theme.type.body).foregroundStyle(colors.fg2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        case .noClass:
            // A closure, a rest day or a cancelled class: nothing was scheduled, so nothing is missing.
            Text(verbatim: l10n.t("family-today-no-class")).mbText(theme.type.body).foregroundStyle(colors.fg)
        case .loading:
            MbSkeleton(rows: 1)
        case .unavailable:
            Text(verbatim: l10n.t("android-family-unavailable")).mbText(theme.type.body).foregroundStyle(colors.fg2)
        }
    }

    private var weekSummary: some View {
        let counts = MbMarkCounts.of(model.week.filter { $0 <= model.today }.compactMap { model.marks(on: $0) }.map { Optional($0) })
        let marks = MbAttendanceMark.allCases.filter { counts.of($0) > 0 }
            .map { "\(isolate(digits.format(counts.of($0)))) \(words.label(of: $0))" }
            .joined(separator: " · ")
        return HStack(alignment: .firstTextBaseline) {
            Text(verbatim: l10n.t("family-this-week")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Spacer(minLength: Tokens.Space.s2)
            Text(verbatim: marks).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
    }

    private var stripDays: [MbWeekDay] {
        let language = l10n.language.rawValue
        let classDays = model.classDays
        let known = model.todaySessions != nil
        return model.stripDays.map { day in
            let mark = model.marks(on: day)
            let word: String =
                if let mark { stripWords.label(of: mark) }
                else if day > model.today { "–" }
                else if known, !classDays.contains(day) { l10n.t("android-family-no-class-short") }
                else { l10n.t("family-not-published-short") }
            return MbWeekDay(
                label: day == model.today ? l10n.t("family-today-short") : weekdayName(day, language: language),
                mark: mark, word: word, isToday: day == model.today
            )
        }
    }
}
