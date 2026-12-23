import QuickLook
import SwiftUI

/// One pupil's progress, read only (029 FR-031; web `progress/report.html`, `absences.html`, `map.html` and
/// `static/css/progress.css`): the results of a month, term or year, the absences, and the two Qur'an maps. The
/// school words every value in its language and digits, so the screen shows them as sent; access is the school's
/// (403 and 404 reach the banner).
struct StudentProgressPage: View {
    let page: StudentPageContext
    let studentId: String

    @State private var model: StudentProgressModel
    @State private var art: ProgressArtStore
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(page: StudentPageContext, studentId: String) {
        self.page = page
        self.studentId = studentId
        _model = State(initialValue: StudentProgressModel(
            studentId: studentId,
            service: StudentProgressService(client: page.app.api.progress, membershipId: page.membershipId),
            onFailure: { page.report($0) }
        ))
        _art = State(initialValue: ProgressArtStore(studentId: studentId))
    }

    var body: some View {
        VStack(spacing: 0) {
            if let name = model.studentName { band(name) }
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                        if model.report != nil || model.hasContent { controls }
                        if let failure = model.failure {
                            MbBanner(
                                kind: .error, text: failure.message(l10n), actionLabel: l10n.t("sync-retry"),
                                onAction: { Task { await model.load() } }
                            )
                        }
                        if model.hasContent {
                            content(proxy).opacity(model.loading ? 0.5 : 1)
                        } else if model.failure == nil {
                            MbSkeleton(rows: 4)
                        }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.vertical, Tokens.Space.s4)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(theme.colors.bg)
        .mbLoad(id: studentId, owner: model) {
            art.prewarm()
            await model.load()
            return model.failure == nil
        }
    }

    private func band(_ name: String) -> some View {
        MbHeaderBand(bottomPadding: Tokens.Space.s4) {
            Text(verbatim: name)
                .mbText(theme.type.heading).foregroundStyle(theme.colors.onMain)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("progress.student")
        }
    }

    private func label(_ tab: ProgressTab) -> String {
        switch tab {
        case .report: l10n.t("progress-report")
        case .absence: l10n.t("progress-absence")
        case .memorization: l10n.t("progress-map-memorization")
        case .repetition: l10n.t("progress-map-repetition")
        }
    }

    /// The web's controls: on a map, its period (repetition only) and unit above the four destinations.
    @ViewBuilder private var controls: some View {
        if model.tab == .repetition { ProgressPeriodTabs(model: model) }
        if model.tab.isMap, let unit = model.map?.unit {
            HStack(spacing: Tokens.Space.s2) {
                MbIconImage(name: "book-open", color: theme.colors.mainText)
                Text(verbatim: unit).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
            }
            .padding(.horizontal, Tokens.Space.s4)
            .frame(maxWidth: .infinity, minHeight: Tokens.Size.control)
            .background(theme.colors.mainTint, in: RoundedRectangle(cornerRadius: theme.radius.control))
            .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(theme.colors.neutrals.lineStrong, lineWidth: Tokens.Size.hair))
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("progress.unit")
        }
        ProgressTabs(options: model.tabs.map { MbOption(id: $0.rawValue, label: label($0)) }, selectedId: model.tab.rawValue) { id in
            if let next = ProgressTab(rawValue: id) { Task { await model.select(next) } }
        }
        .accessibilityLabel(l10n.t("progress-destinations"))
    }

    @ViewBuilder private func content(_ proxy: ScrollViewProxy) -> some View {
        switch model.tab {
        case .report:
            if let report = model.report { ProgressReportView(model: model, report: report) }
        case .absence:
            if let absences = model.absences { ProgressAbsencesView(model: model, absences: absences) }
        case .memorization, .repetition:
            if let map = model.map { ProgressMapView(model: model, map: map, art: art) { proxy.scrollTo($0, anchor: .top) } }
        }
    }
}

// MARK: - Shared pieces

/// The web's progress tabs (`.progress-page .tabs`, `.progress-halves`): a sunken track without border, each choice
/// an equal share; the chosen one a raised white pill, or filled with `fill` (the hizb tabs).
struct ProgressTabs: View {
    let options: [MbOption]
    let selectedId: String
    var fill: Color?
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let colors = theme.colors
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: Tokens.Space.s1))
            : AnyLayout(HStackLayout(spacing: Tokens.Space.s1))
        layout {
            ForEach(options) { option in
                let selected = option.id == selectedId
                let shape = RoundedRectangle(cornerRadius: theme.radius.control)
                Button { onSelect(option.id) } label: {
                    Text(verbatim: option.label)
                        .mbText(theme.type.bodyStrong)
                        .foregroundStyle(selected ? (fill == nil ? colors.fg : .white) : colors.fg2)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(Tokens.Space.s1)
                        .frame(maxWidth: .infinity, minHeight: Tokens.Size.control)
                        .background {
                            if selected {
                                shape.fill(fill ?? colors.raised)
                                    .shadow(color: colors.fg.opacity(fill == nil ? 0.12 : 0), radius: 2, y: 1)
                            }
                        }
                        .contentShape(shape)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
            }
        }
        .padding(Tokens.Space.s1)
        .background(colors.neutrals.sunken, in: RoundedRectangle(cornerRadius: theme.radius.card))
        .accessibilityElement(children: .contain)
    }
}

/// A round arrow of the web (`.progress-step`): 48 points, a hairline ring.
struct ProgressStepButton: View {
    let icon: String
    let label: String
    var enabled = true
    let action: () -> Void
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Button(action: action) {
            MbIconImage(name: icon, size: Tokens.Size.iconSm, color: theme.colors.mainText)
                .frame(width: Tokens.Size.control, height: Tokens.Size.control)
                .overlay(Circle().strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .opacity(enabled ? 1 : 0.35)
        .disabled(!enabled)
        .accessibilityLabel(label)
    }
}

/// A titled card, as the web's `progress-card`.
struct ProgressCard<Content: View>: View {
    var title: String?
    var id: String?
    @ViewBuilder var content: () -> Content
    @Environment(\.mbTheme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let title {
                Text(verbatim: title).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
            }
            content()
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .progressPanel()
        .id(id)
    }
}

/// A card that opens on its title, as the web's `<details class="progress-card">`.
struct ProgressDisclosure<Content: View>: View {
    let title: String
    @ViewBuilder var content: () -> Content
    @State private var open = false
    @Environment(\.mbTheme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Button { open.toggle() } label: {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: open ? "chevron-down" : "chevron-right", size: Tokens.Size.iconSm, color: theme.colors.fg)
                    Text(verbatim: title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(minHeight: Tokens.Size.control)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(open ? [.isButton, .isSelected] : .isButton)
            if open { content() }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.bottom, open ? Tokens.Space.s4 : 0)
        .frame(maxWidth: .infinity, alignment: .leading)
        .progressPanel()
    }
}

extension View {
    /// The white panel of the web's progress cards: surface, hairline, panel radius.
    func progressPanel(shadow: Bool = false) -> some View { modifier(ProgressPanel(shadow: shadow)) }
}

private struct ProgressPanel: ViewModifier {
    let shadow: Bool
    @Environment(\.mbTheme) private var theme

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        content
            .background {
                shape.fill(theme.colors.surface)
                    .shadow(color: theme.colors.fg.opacity(shadow ? 0.1 : 0), radius: theme.elevation.card, y: theme.elevation.card / 2)
            }
            .clipShape(shape)
            .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
    }
}

/// The web's empty state inside a card: the book and a sentence.
struct ProgressEmpty: View {
    let text: String
    var body: some View { MbEmptyState(text: text, icon: "book-open").frame(maxWidth: .infinity) }
}

/// A sentence of the school's, read in its own direction.
struct ProgressLine: View {
    let text: String
    var strong = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.layoutDirection) private var direction

    var body: some View {
        Text(verbatim: text)
            .mbText(strong ? theme.type.bodyStrong : theme.type.body).foregroundStyle(theme.colors.fg)
            .environment(\.layoutDirection, mbContentDirection(of: text, fallback: direction))
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The month, term and year tabs.
struct ProgressPeriodTabs: View {
    let model: StudentProgressModel
    @Environment(\.l10n) private var l10n

    var body: some View {
        ProgressTabs(
            options: [
                MbOption(id: ProgressPeriod.month.rawValue, label: l10n.t("progress-period-month")),
                MbOption(id: ProgressPeriod.term.rawValue, label: l10n.t("progress-period-term")),
                MbOption(id: ProgressPeriod.year.rawValue, label: l10n.t("progress-period-year")),
            ],
            selectedId: model.period.rawValue
        ) { id in
            if let next = ProgressPeriod(rawValue: id) { Task { await model.setPeriod(next) } }
        }
        .accessibilityLabel(l10n.t("progress-period-label"))
    }
}

/// The school's own label for the period shown, between the arrows to its neighbours (web `_stepper.html`).
struct ProgressStepper: View {
    let model: StudentProgressModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let period = model.shownPeriod
        HStack(spacing: Tokens.Space.s4) {
            ProgressStepButton(icon: "chevron-left", label: l10n.t("progress-period-earlier"), enabled: period?.earlierOn != nil) {
                if let on = period?.earlierOn { Task { await model.open(on: on) } }
            }
            Text(verbatim: period?.label ?? l10n.t("progress-no-period"))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                .multilineTextAlignment(.center)
                .frame(minWidth: 160)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("progress.period")
            ProgressStepButton(icon: "chevron-right", label: l10n.t("progress-period-later"), enabled: period?.laterOn != nil) {
                if let on = period?.laterOn { Task { await model.open(on: on) } }
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// A bar of `done` out of `target`, as the web's `<progress>`: 5 points, the late colour (the present one when full).
struct ProgressMeter: View {
    let done: Int
    let target: Int
    var complete = false
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let share = target > 0 ? min(max(Double(done) / Double(target), 0), 1) : 0
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule().fill(theme.colors.neutrals.sunken)
                Capsule().fill(complete ? theme.colors.present : theme.colors.late).frame(width: geo.size.width * share)
            }
        }
        .frame(height: 5)
        .accessibilityHidden(true)
    }
}

// MARK: - الحصيلة

private struct ProgressReportView: View {
    let model: StudentProgressModel
    let report: ProgressWire.Report

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        @Bindable var model = model
        let hasPeriod = report.period.label != nil
        return VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            VStack(alignment: .trailing, spacing: Tokens.Space.s3) {
                ProgressPeriodTabs(model: model)
                if hasPeriod {
                    MbButton(l10n.t("progress-print"), variant: .secondary, icon: "printer", loading: model.printing) {
                        Task { await model.printReport(jobName: [report.student.name, report.period.label].compactMap { $0 }.joined(separator: " · ")) }
                    }
                    .quickLookPreview($model.document)
                    .accessibilityIdentifier("progress.print")
                }
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
            ProgressStepper(model: model)
            ProgressHero(model: model, report: report, showsResults: hasPeriod)
            goals
            note
            comparison
            awards
            homework
            lessons
        }
    }

    private var goals: some View {
        ProgressCard(title: l10n.t("progress-goals")) {
            if report.goals.isEmpty {
                ProgressEmpty(text: l10n.t("progress-goals-empty"))
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(report.goals.enumerated()), id: \.offset) { _, goal in
                        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                            ProgressLine(text: goal.label)
                            ProgressMeter(done: goal.done, target: goal.target)
                        }
                        .padding(.vertical, Tokens.Space.s2)
                        .overlay(alignment: .top) { MbHairline() }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        }
    }

    private var note: some View {
        ProgressCard(title: l10n.t("progress-note")) {
            let feedback = report.note?.feedback ?? ""
            let activity = report.note?.homeActivity ?? ""
            if feedback.isEmpty && activity.isEmpty {
                ProgressEmpty(text: l10n.t("progress-note-empty"))
            }
            if !feedback.isEmpty { ProgressLine(text: feedback) }
            if !activity.isEmpty {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    HStack(spacing: Tokens.Space.s2) {
                        MbIconImage(name: "house", size: Tokens.Size.iconSm, color: ProgressArt.tipText)
                        Text(verbatim: l10n.t("progress-home-activity")).mbText(theme.type.bodyStrong)
                    }
                    Text(verbatim: activity).mbText(theme.type.body)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .foregroundStyle(ProgressArt.tipText)
                .padding(Tokens.Space.s3)
                .background(ProgressArt.tip, in: RoundedRectangle(cornerRadius: theme.radius.control))
            }
        }
    }

    /// The period's results beside the previous one's (web `.progress-compare`).
    @ViewBuilder private var comparison: some View {
        if let previous = report.previousLabel, report.results.contains(where: { $0.previous != nil }) {
            ProgressCard(title: previous) {
                Grid(horizontalSpacing: 0, verticalSpacing: 0) {
                    GridRow {
                        cell(l10n.t("progress-result"), first: true, strong: true)
                        cell(report.period.label ?? "", strong: true)
                        cell(previous, strong: true)
                    }
                    ForEach(report.results, id: \.key) { result in
                        GridRow {
                            cell(result.label, first: true)
                            cell(result.value, strong: true, color: theme.colors.mainText)
                            cell(result.previous ?? "")
                        }
                    }
                }
            }
        }
    }

    private func cell(_ text: String, first: Bool = false, strong: Bool = false, color: Color? = nil) -> some View {
        Text(verbatim: text)
            .mbText(strong ? theme.type.bodyStrong : theme.type.body).foregroundStyle(color ?? theme.colors.fg)
            .multilineTextAlignment(first ? .leading : .center)
            .fixedSize(horizontal: false, vertical: true)
            .padding(Tokens.Space.s2)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: first ? .leading : .center)
            .overlay(alignment: .bottom) { MbHairline() }
    }

    private var awards: some View {
        ProgressDisclosure(title: l10n.t("progress-awards")) {
            if report.awards.isEmpty {
                ProgressEmpty(text: l10n.t("progress-awards-empty"))
            }
            ForEach(Array(report.awards.enumerated()), id: \.offset) { _, award in
                HStack(spacing: Tokens.Space.s3) {
                    MbIconImage(name: "circle-check", color: ProgressArt.medalText)
                        .frame(width: 40, height: 40)
                        .background(ProgressArt.medal, in: Circle())
                    ProgressLine(text: award, strong: true)
                }
                .padding(.vertical, Tokens.Space.s2)
                .overlay(alignment: .top) { MbHairline() }
            }
        }
    }

    private var homework: some View {
        ProgressDisclosure(title: l10n.t("progress-homework")) {
            if report.subjects.isEmpty {
                ProgressEmpty(text: l10n.t("progress-homework-empty"))
            } else {
                facts(report.subjects)
                if !report.outstanding.isEmpty {
                    Text(verbatim: l10n.t("progress-outstanding")).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    facts(report.outstanding)
                }
            }
        }
    }

    private func facts(_ lines: [String]) -> some View {
        VStack(spacing: 0) {
            ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                ProgressLine(text: line)
                    .padding(.vertical, Tokens.Space.s2)
                    .overlay(alignment: .top) { MbHairline() }
            }
        }
    }

    private var lessons: some View {
        ProgressCard(title: l10n.t("progress-lessons")) {
            if report.lessons.isEmpty {
                ProgressEmpty(text: l10n.t("progress-empty"))
            }
            VStack(spacing: 0) {
                ForEach(Array(report.lessons.enumerated()), id: \.offset) { _, lesson in
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s2) {
                            ProgressLine(text: lesson.passage, strong: true)
                            if lesson.corrected { MbStatusChip(kind: .excused, label: l10n.t("progress-corrected"), showsIcon: false) }
                        }
                        Text(verbatim: [lesson.date, lesson.kind, lesson.mark, lesson.slips, lesson.repetition].filter { !$0.isEmpty }.joined(separator: " · "))
                            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.vertical, Tokens.Space.s2)
                    .overlay(alignment: .top) { MbHairline() }
                    .accessibilityElement(children: .combine)
                }
            }
        }
    }
}

/// The dark green hero of the web's report (`.progress-hero`): the pupil and the unit, then the three results side
/// by side between thin rules, each a way into its own tab.
private struct ProgressHero: View {
    let model: StudentProgressModel
    let report: ProgressWire.Report
    let showsResults: Bool

    @Environment(\.mbTheme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s5) {
            HStack(spacing: Tokens.Space.s4) {
                Text(verbatim: MbAvatar(name: report.student.name).initial)
                    .mbText(theme.type.title).fontWeight(.bold).foregroundStyle(ProgressArt.avatarText)
                    .frame(width: 56, height: 56)
                    .background(ProgressArt.avatar, in: Circle())
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: report.student.name).mbText(theme.type.heading).fontWeight(.bold).foregroundStyle(ProgressArt.heroText)
                        .accessibilityAddTraits(.isHeader)
                    Text(verbatim: report.unit).mbText(theme.type.small).foregroundStyle(ProgressArt.heroSoft)
                }
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if showsResults && !report.results.isEmpty {
                let stacked = typeSize.isAccessibilitySize
                let layout = stacked ? AnyLayout(VStackLayout(alignment: .leading, spacing: Tokens.Space.s3)) : AnyLayout(ProgressResultsRow())
                layout {
                    ForEach(Array(report.results.enumerated()), id: \.element.key) { index, result in
                        resultView(result, first: index == 0, stacked: stacked)
                    }
                }
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(ProgressArt.hero, in: RoundedRectangle(cornerRadius: theme.radius.panel))
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("progress.summary")
    }

    private func resultView(_ result: ProgressWire.Result, first: Bool, stacked: Bool) -> some View {
        let tab = ProgressTab(rawValue: result.key.rawValue)
        return Button {
            if let tab, model.tabs.contains(tab) { Task { await model.select(tab) } }
        } label: {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                Text(verbatim: result.label).mbText(theme.type.small).foregroundStyle(ProgressArt.heroSoft)
                Text(verbatim: result.value)
                    .font(theme.style.headingFamily.font(size: Tokens.TypeScale.body.size, weight: 700))
                    .foregroundStyle(ProgressArt.heroAccent)
            }
            .fixedSize(horizontal: false, vertical: true)
            .padding(.leading, first || stacked ? 0 : Tokens.Space.s2)
            .padding(.trailing, stacked ? 0 : Tokens.Space.s2)
            .frame(maxWidth: .infinity, minHeight: Tokens.Size.control, alignment: .topLeading)
            .overlay(alignment: .leading) {
                if !first && !stacked { Rectangle().fill(ProgressArt.heroRule).frame(width: Tokens.Size.hair) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
    }
}

/// The hero's results in one row, as the web's flex row: with three, the first (the absences, the longest words)
/// takes twice the share of the others (`progress.css`, `li:first-child:nth-last-child(3)`).
private struct ProgressResultsRow: Layout {
    private func widths(_ total: CGFloat, count: Int) -> [CGFloat] {
        let weights: [CGFloat] = (0..<count).map { $0 == 0 && count == 3 ? 2 : 1 }
        let sum = weights.reduce(0, +)
        return weights.map { total * $0 / sum }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let total = proposal.width ?? 320
        let height = zip(subviews, widths(total, count: subviews.count))
            .map { $0.sizeThatFits(ProposedViewSize(width: $1, height: nil)).height }.max() ?? 0
        return CGSize(width: total, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX
        for (subview, width) in zip(subviews, widths(bounds.width, count: subviews.count)) {
            subview.place(at: CGPoint(x: x, y: bounds.minY), proposal: ProposedViewSize(width: width, height: bounds.height))
            x += width
        }
    }
}

// MARK: - الغياب

private struct ProgressAbsencesView: View {
    let model: StudentProgressModel
    let absences: ProgressWire.Absences

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            ProgressPeriodTabs(model: model)
            ProgressStepper(model: model)
            if absences.period.label != nil {
                ProgressCard(title: l10n.t("progress-absence")) {
                    VStack(spacing: 0) {
                        ForEach(Array(absences.counts.enumerated()), id: \.offset) { _, count in
                            HStack {
                                Text(verbatim: count.label).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                Text(verbatim: count.value).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
                                    .padding(.horizontal, Tokens.Space.s2).padding(.vertical, Tokens.Space.s1)
                                    .background(theme.colors.neutrals.sunken, in: RoundedRectangle(cornerRadius: theme.radius.control))
                            }
                            .padding(.vertical, Tokens.Space.s3)
                            .overlay(alignment: .top) { MbHairline() }
                            .accessibilityElement(children: .combine)
                        }
                    }
                    Text(verbatim: l10n.t("progress-deducted-help")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                }
                ProgressCard(title: l10n.t("progress-absent-days")) {
                    if absences.days.isEmpty {
                        ProgressEmpty(text: l10n.t("progress-no-absence"))
                    }
                    ForEach(Array(absences.days.enumerated()), id: \.offset) { _, day in
                        HStack {
                            Text(verbatim: day.date).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            MbStatusChip(kind: day.excused ? .excused : .absent, label: day.label)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        }
    }
}
