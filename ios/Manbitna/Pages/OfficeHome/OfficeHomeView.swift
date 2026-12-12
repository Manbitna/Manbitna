import SwiftUI

/// The director, administrator and finance-officer home (parity H01 to H08; 012 FR-044 to FR-051, 017 FR-036):
/// what needs a decision, today's attendance, the rest of today's sessions, group capacity, the last notice
/// and the fee figures. The school decides what exists and in which order; this draws it as given, one action
/// per block. A block the person may not see is not in the answer, so nothing here is hidden by the app.
struct OfficeHomeView: View {
    let model: OfficeHomeModel
    let money: SchoolMoney
    let monthNames: String?
    let open: (SchoolRoute) -> Void
    let openWeb: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @State private var toasts = MbToastState()

    private var number: (Int) -> String { { digits.format(String($0)) } }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            if let failure = model.failure {
                MbBanner(
                    kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                    onAction: { Task { await model.load() } }
                )
            }
            if let summary = model.summary {
                blocks(summary)
            } else if model.loading {
                MbSkeleton(rows: 4)
            }
        }
        .padding(Tokens.Space.s4)
        .overlay(alignment: .bottom) { MbToastHost(state: toasts) }
    }

    @ViewBuilder private func blocks(_ summary: HomeWire.HomeSummary) -> some View {
        if !summary.quickActions.isEmpty { quickActions(summary.quickActions) }
        if let decisions = summary.decisions { decisionsBlock(decisions, uncoveredNone: summary.uncoveredNone == true) }
        if let info = summary.info, !info.isEmpty { infoBlock(info) }
        if let attendance = summary.attendance { attendanceBlock(attendance) }
        if let timeline = summary.timeline { timelineBlock(timeline) }
        if let groups = summary.groups { groupsBlock(groups) }
        if let notice = summary.lastNotice { noticeBlock(notice) }
        if let fees = summary.fees { feesBlock(fees) }
    }

    // MARK: - Actions

    private func go(_ target: HomeWire.Target) {
        let action = HomeAction(target)
        if let route = action.route { open(route) } else { openWeb(action.webPath) }
    }

    private func quickActions(_ actions: [HomeWire.QuickAction]) -> some View {
        MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
            ForEach(actions, id: \.id) { action in
                MbButton(
                    l10n.t(action.id == .enrolStudent ? "home-action-enrol" : "home-action-new-notice"),
                    variant: action.variant == .primary ? .primary : .secondary,
                    icon: action.id == .enrolStudent ? "user-plus" : "plus"
                ) { go(action.target) }
                .accessibilityIdentifier("home.quick.\(action.id.rawValue)")
            }
        }
    }

    // MARK: - Decisions

    private func decisionsBlock(_ decisions: HomeWire.Decisions, uncoveredNone: Bool) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSectionHeader(text: l10n.t("home-decisions-title"))
            if decisions.calm {
                Text(verbatim: l10n.t("home-decisions-calm")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                    .accessibilityIdentifier("home.calm")
            }
            ForEach(decisions.items, id: \.id) { decision in decisionCard(decision) }
            if uncoveredNone {
                Text(verbatim: l10n.t("home-decision-uncovered-none")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
        }
    }

    private func decisionCard(_ decision: HomeWire.Decision) -> some View {
        let words = decisionWords(decision)
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s3) {
                Text(verbatim: number(decision.count)).mbText(theme.type.title).foregroundStyle(theme.colors.fg).monospacedDigit()
                Text(verbatim: words.title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if decision.tone == .overdue { MbStatusChip(kind: .absent, label: l10n.t("tuition-status-overdue")) }
            }
            ForEach(words.details, id: \.self) { line in
                Text(verbatim: line).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                // The first overdue row carries the one filled action (012 FR-045); the others are outlined.
                MbButton(words.action, variant: decision.primary ? .primary : .secondary) { go(decision.action) }
                    .accessibilityIdentifier("home.decision.\(decision.id.rawValue)")
                if decision.id == .registers, let sessionId = decision.remindSessionId { remindButton(sessionId) }
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
        .accessibilityElement(children: .contain)
    }

    private func remindButton(_ sessionId: String) -> some View {
        let done = model.reminded.contains(sessionId)
        return MbButton(l10n.t("home-remind"), variant: .quiet, icon: "bell", enabled: !done) {
            Task {
                await model.remind(sessionId)
                if model.reminded.contains(sessionId) { toasts.show(l10n.t("home-remind-submitted")) }
                else if let failure = model.remindFailure { toasts.show(failure.userMessage(l10n)) }
            }
        }
        .accessibilityIdentifier("home.remind")
    }

    private struct DecisionWords { var title: String; var details: [String]; var action: String }

    private func decisionWords(_ decision: HomeWire.Decision) -> DecisionWords {
        switch decision.id {
        case .uncovered:
            let first = decision.first.map { l10n.t("home-decision-uncovered-first", $0.groupName, isolate(digits.format($0.start))) }
            return DecisionWords(title: l10n.t("home-decision-uncovered"), details: [first].compactMap { $0 }, action: l10n.t("home-decision-uncovered-action"))
        case .registers:
            let oldest = decision.oldest.map {
                l10n.t("home-decision-registers-oldest", $0.value1.groupName, dayLabel($0.value2.date), isolate(digits.format($0.value1.start)))
            }
            return DecisionWords(title: l10n.t("home-decision-registers"), details: [oldest].compactMap { $0 }, action: l10n.t("home-decision-registers-action"))
        case .enrolment:
            var details: [String] = []
            let names = decision.names ?? []
            if !names.isEmpty {
                var line = names.joined(separator: l10n.language == .ar ? "، " : ", ")
                if decision.count > names.count { line += " · " + l10n.t("home-and-more-people", decision.count - names.count) }
                details.append(line)
            }
            if let unverified = decision.unverifiedGuardians, unverified > 0 {
                details.append(l10n.t("home-decision-enrolment-unverified", unverified))
            }
            return DecisionWords(title: l10n.t("home-decision-enrolment"), details: details, action: l10n.t("home-decision-enrolment-action"))
        }
    }

    private func dayLabel(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatShortDate($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) } ?? isolate(iso)
    }

    // MARK: - Information lines

    private func infoBlock(_ lines: [HomeWire.InfoLine]) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(lines, id: \.id) { line in
                let words = infoWords(line)
                MbListRow(
                    primary: words.title, secondary: words.detail, onTap: { go(line.action) },
                    trailing: { Text(verbatim: words.action).mbText(theme.type.small).foregroundStyle(theme.colors.main) }
                )
            }
        }
    }

    private func infoWords(_ line: HomeWire.InfoLine) -> (title: String, detail: String?, action: String) {
        switch line.id {
        case .notice:
            let title = "\(number(line.unread ?? 0)) \(l10n.t("home-decision-notice"))"
            let detail = (line.families).map { l10n.t("home-notice-read", number(line.opened ?? 0), number($0)) }
            return (title, detail, l10n.t("home-decision-notice-action"))
        case .contracts:
            let title = "\(number(line.total ?? 0)) \(l10n.t("home-decision-contracts"))"
            let detail = line.firstName.map { name in
                l10n.t("home-info-contract", name, line.firstEndsOn.map(dayLabel) ?? "")
            }
            return (title, detail, l10n.t("home-decision-contracts-action"))
        }
    }

    // MARK: - Attendance

    private func attendanceBlock(_ today: HomeWire.AttendanceToday) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("home-marks-title"))
            if today.marked == 0 {
                Text(verbatim: l10n.t("home-marks-empty")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            } else {
                Text(verbatim: l10n.t("home-marks-of", number(today.present), number(today.expected)))
                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                AttendanceBar(today: today)
                Text(verbatim: l10n.t("home-marks-unexcused", today.absent)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
            MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                MbButton(l10n.t("home-marks-details"), variant: .secondary) { go(today.detailsTarget) }
                MbButton(l10n.t("home-marks-absent-list"), variant: .secondary) { go(today.absentTarget) }
            }
        }
        .accessibilityElement(children: .contain)
    }

    // MARK: - Timeline

    private func timelineBlock(_ timeline: HomeWire.Timeline) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("home-timeline-title"))
            if timeline.done > 0 {
                Text(verbatim: l10n.t("home-timeline-done", timeline.done)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
            // The "now" marker sits between what is over and what is next.
            HStack(spacing: Tokens.Space.s2) {
                Circle().fill(theme.colors.main).frame(width: 10, height: 10).accessibilityHidden(true)
                Text(verbatim: l10n.t("home-now", isolate(digits.format(timeline.now)))).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.main)
                Rectangle().fill(theme.colors.main).frame(height: 1).accessibilityHidden(true)
            }
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("home.now")
            if timeline.upcoming.isEmpty {
                Text(verbatim: l10n.t("home-timeline-empty")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            }
            ForEach(Array(timeline.upcoming.enumerated()), id: \.offset) { _, session in
                MbListRow(
                    primary: session.groupName,
                    secondary: [session.room, session.teacherName].compactMap { $0 }.joined(separator: " · "),
                    trailing: { Text(verbatim: isolate(digits.format("\(session.start)–\(session.end)"))).mbText(theme.type.small).foregroundStyle(theme.colors.fg2) }
                )
            }
            MbButton(l10n.t("home-open-today"), variant: .secondary) { go(timeline.target) }
        }
    }

    // MARK: - Groups

    private func groupsBlock(_ groups: HomeWire.GroupTiles) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("home-groups-count", groups.total))
            ForEach(groups.tiles, id: \.id) { tile in
                Button { go(tile.target) } label: {
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        HStack {
                            Text(verbatim: tile.label).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            Spacer(minLength: Tokens.Space.s2)
                            if tile.full { MbStatusChip(kind: .late, label: l10n.t("home-groups-full")) }
                            Text(verbatim: capacityText(tile)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2).monospacedDigit()
                        }
                        // No capacity set: draw no bar, it would read as full (012 contract).
                        if let capacity = tile.capacity, capacity > 0 {
                            ProgressView(value: min(Double(tile.enrolled), Double(capacity)), total: Double(capacity))
                                .tint(tile.full ? theme.colors.late : theme.colors.main)
                                .accessibilityHidden(true)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(Tokens.Space.s3)
                    .mbCard()
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isButton)
            }
            Text(verbatim: l10n.t("home-groups-seats", number(groups.seatsTaken), number(groups.groupsFull)))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbButton(l10n.t("home-open-groups"), variant: .secondary) { go(groups.target) }
        }
    }

    private func capacityText(_ tile: HomeWire.GroupTiles.TilesPayloadPayload) -> String {
        tile.capacity.map { "\(number(tile.enrolled)) / \(number($0))" } ?? number(tile.enrolled)
    }

    // MARK: - Last notice

    private func noticeBlock(_ notice: HomeWire.LastNotice) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("home-notice-title"))
            Text(verbatim: notice.quote).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            MbButton(l10n.t("home-open-notice"), variant: .secondary) { go(notice.target) }
        }
    }

    // MARK: - Fees

    private func feesBlock(_ fees: HomeWire.Fees) -> some View {
        let words = TuitionFormat(context: TuitionContext(money: money, monthNames: monthNames), l10n: l10n)
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("tuition-home-title"))
            TuitionFigures(figures: [
                TuitionFigure(label: l10n.t("tuition-outstanding"), value: words.amount(fees.outstanding)),
                TuitionFigure(label: l10n.t("tuition-home-overdue"), value: words.amount(fees.overdue), kind: .absent),
                TuitionFigure(label: l10n.t("tuition-summary-collected"), value: words.amount(fees.collectedThisMonth), kind: .present),
            ])
            .padding(.horizontal, -Tokens.Space.s4)
            if !fees.recentPayments.isEmpty {
                MbSectionHeader(text: l10n.t("tuition-home-recent"))
                ForEach(Array(fees.recentPayments.enumerated()), id: \.offset) { _, payment in
                    MbListRow(
                        primary: payment.payerName,
                        secondary: [words.day(payment.receivedOn), words.method(payment.kind)].compactMap { $0 }.joined(separator: " · "),
                        onTap: { go(payment.target) },
                        trailing: { Text(verbatim: words.amount(payment.amount)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).monospacedDigit() }
                    )
                }
            }
            MbButton(l10n.t("tuition-home-open"), variant: .secondary) { go(fees.target) }
        }
    }
}

/// Today's marks as one bar of present, late, excused and absent, each with its own shape through the text under
/// it so colour never carries the meaning alone.
private struct AttendanceBar: View {
    let today: HomeWire.AttendanceToday
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let total = max(today.expected, today.marked, 1)
        let parts: [(Int, Color)] = [
            (today.present, theme.colors.present), (today.late, theme.colors.late),
            (today.excused, theme.colors.excused), (today.absent, theme.colors.absent),
        ]
        GeometryReader { proxy in
            HStack(spacing: 2) {
                ForEach(Array(parts.enumerated()), id: \.offset) { _, part in
                    if part.0 > 0 {
                        Rectangle().fill(part.1).frame(width: proxy.size.width * CGFloat(part.0) / CGFloat(total))
                    }
                }
                Spacer(minLength: 0)
            }
            .background(theme.colors.line)
            .clipShape(Capsule())
        }
        .frame(height: 10)
        .accessibilityHidden(true)
    }
}
