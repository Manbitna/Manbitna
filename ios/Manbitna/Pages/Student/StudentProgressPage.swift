import QuickLook
import SwiftUI

/// One pupil's progress, where an assigned teacher records too (029 FR-031; web `progress/report.html`, `absences.html`, `map.html` and
/// `static/css/progress.css`): the results of a month, term or year, the absences, and the two Qur'an maps. The
/// school words every value in its language and digits, so the screen shows them as sent; access is the school's
/// (403 and 404 reach the banner).
struct StudentProgressPage: View {
    let page: StudentPageContext
    let studentId: String

    @State private var model: StudentProgressModel
    @State private var art: ProgressArtStore
    @State private var toasts = MbToastState()
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.dismiss) private var dismiss
    @Environment(\.isPresented) private var isPushed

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
            bar
            if let (path, title, empty) = rows {
                RowsView(
                    source: LiveQueueSource(api: page.app.api, membershipId: page.membershipId), path: "students/\(studentId)/\(path)",
                    printPath: "/students/\(studentId)/progress/\(path)/print", title: l10n.t(title), emptyText: l10n.t(empty),
                    fixed: ["period": model.period.rawValue].merging(model.on.map { ["on": $0] } ?? [:]) { $1 },
                    refresh: model.recorded,
                    header: AnyView(
                        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                            // Out past the list's own padding, so the green runs on from the bar.
                            identity.padding(.horizontal, -Tokens.Space.s3).padding(.top, -Tokens.Space.s3)
                            top
                            content { _ in }
                            MbSectionHeader(text: l10n.t(title))
                            if canRecord {
                                MbButton(l10n.t("progress-add"), size: .wide) { Task { await model.record() } }
                                    .accessibilityIdentifier("progress.record")
                            }
                        }
                    ),
                    onRefresh: { await model.load() },
                    onOpen: canRecord ? { id in Task { await model.correct(id) } } : nil
                )
                .id(path)
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(spacing: 0) {
                            identity
                            VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                                top
                                if model.hasContent {
                                    content { proxy.scrollTo($0, anchor: .top) }
                                } else if model.failure == nil {
                                    MbSkeleton(rows: 4)
                                }
                            }
                            .padding(Tokens.Space.s4)
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(theme.colors.bg)
        .toolbar(.hidden, for: .navigationBar)
        .mbLoad(id: studentId, owner: model) {
            art.prewarm()
            await model.load()
            return model.failure == nil
        }
        .modifier(ProgressRecordSheet(model: model, toasts: toasts))
        .overlay(alignment: .bottom) { MbToastHost(state: toasts).padding(.bottom, Tokens.Space.s6) }
    }

    /// The recitations are on show, and their reader is an assigned teacher.
    private var canRecord: Bool { model.tab == .report && model.report?.canRecord == true }

    /// The list of the tab on screen, once its period is known: the lessons of the report, or the missed days (046).
    private var rows: (path: String, title: String, empty: String)? {
        guard model.shownPeriod?.label != nil else { return nil }
        return switch model.tab {
        case .report: ("lessons", "progress-lessons", "progress-empty")
        case .absence: ("absences", "progress-absent-days", "progress-no-absence")
        case .memorization, .repetition: nil
        }
    }

    @ViewBuilder private var top: some View {
        if model.report != nil || model.hasContent { controls }
        if let failure = model.failure {
            MbBanner(
                kind: .error, text: failure.message(l10n), actionLabel: l10n.t("sync-retry"),
                onAction: { Task { await model.load() } }
            )
        }
    }

    /// Back, the period and printing: the period changes everything under it (029 FR-001).
    private var bar: some View {
        MbHeaderBand(bottomPadding: Tokens.Space.s2, latticeFromBottom: true) {
            HStack(spacing: Tokens.Space.s2) {
                if isPushed { MbBandButton(icon: "arrow-left", label: l10n.t("action-back")) { dismiss() } }
                if model.periodShown != nil { ProgressStepper(model: model) } else { Spacer(minLength: 0) }
                printButton
            }
        }
    }

    @ViewBuilder private var printButton: some View {
        @Bindable var model = model
        if model.tab == .report, let report = model.report, report.period.label != nil {
            MbBandButton(icon: "printer", label: l10n.t("progress-print")) {
                Task { await model.printReport(jobName: [report.student.name, report.period.label].compactMap { $0 }.joined(separator: " · ")) }
            }
            .disabled(model.printing)
            .quickLookPreview($model.document)
            .accessibilityIdentifier("progress.print")
        } else {
            Color.clear.frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
        }
    }

    @ViewBuilder private var identity: some View {
        if let name = model.studentName {
            MbHeaderBand(bottomPadding: Tokens.Space.s4, stretches: true) { ProgressHead(model: model, name: name) }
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

    /// The four destinations.
    @ViewBuilder private var controls: some View {
        ProgressTabs(options: model.tabs.map { MbOption(id: $0.rawValue, label: label($0)) }, selectedId: model.tab.rawValue) { id in
            if let next = ProgressTab(rawValue: id) { Task { await model.select(next) } }
        }
        .accessibilityLabel(l10n.t("progress-destinations"))
    }

    private func content(_ scrollTo: @escaping (String) -> Void) -> some View {
        tabContent(scrollTo).opacity(model.loading ? 0.5 : 1)
    }

    @ViewBuilder private func tabContent(_ scrollTo: @escaping (String) -> Void) -> some View {
        switch model.tab {
        case .report:
            if let report = model.report { ProgressReportView(report: report) }
        case .absence:
            if let absences = model.absences { ProgressAbsencesView(absences: absences) }
        case .memorization, .repetition:
            if let map = model.map { ProgressMapView(model: model, map: map, art: art) { scrollTo($0) } }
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

/// The school's own label for the period shown, between the arrows to its neighbours, on the header's green. The
/// label opens the choice of month, term or year (029 FR-001).
struct ProgressStepper: View {
    let model: StudentProgressModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let period = model.periodShown
        HStack(spacing: 0) {
            step("chevron-left", "progress-period-earlier", on: period?.earlierOn)
            Menu {
                Picker(l10n.t("progress-period-label"), selection: Binding(
                    get: { model.period }, set: { next in Task { await model.setPeriod(next) } }
                )) {
                    Text(verbatim: l10n.t("progress-period-month")).tag(ProgressPeriod.month)
                    Text(verbatim: l10n.t("progress-period-term")).tag(ProgressPeriod.term)
                    Text(verbatim: l10n.t("progress-period-year")).tag(ProgressPeriod.year)
                }
            } label: {
                HStack(spacing: Tokens.Space.s1) {
                    Text(verbatim: period?.label ?? l10n.t("progress-no-period"))
                        .mbText(theme.type.bodyStrong)
                        .lineLimit(2).minimumScaleFactor(0.8)
                        .multilineTextAlignment(.center)
                    MbIconImage(name: "chevron-down", size: Tokens.Size.iconSm, color: theme.colors.onMain)
                }
                .foregroundStyle(theme.colors.onMain)
                .frame(maxWidth: .infinity, minHeight: Tokens.Size.touchTarget)
                .contentShape(Rectangle())
            }
            .accessibilityAddTraits(.isHeader)
            .accessibilityIdentifier("progress.period")
            step("chevron-right", "progress-period-later", on: period?.laterOn)
        }
        .background(theme.colors.onMain.opacity(0.14), in: Capsule())
        .frame(maxWidth: .infinity)
    }

    private func step(_ icon: String, _ label: String, on: String?) -> some View {
        Button {
            if let on { Task { await model.open(on: on) } }
        } label: {
            MbIconImage(name: icon, size: Tokens.Size.iconSm, color: theme.colors.onMain)
                .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .opacity(on == nil ? 0.35 : 1)
        .disabled(on == nil)
        .accessibilityLabel(l10n.t(label))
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
    let report: ProgressWire.Report

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        return VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            goals
            note
            comparison
            awards
            homework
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

}

/// Who the progress is about and the three results of the period, each a way into its own tab (029 FR-001).
private struct ProgressHead: View {
    let model: StudentProgressModel
    let name: String

    @Environment(\.mbTheme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(spacing: Tokens.Space.s3) {
            Text(verbatim: MbAvatar(name: name).initial)
                .mbText(theme.type.title).fontWeight(.bold).foregroundStyle(ProgressArt.avatarText)
                .frame(width: 56, height: 56)
                .background(ProgressArt.avatar, in: Circle())
                .accessibilityHidden(true)
            VStack(spacing: 2) {
                Text(verbatim: name).mbText(theme.type.heading).fontWeight(.bold).foregroundStyle(theme.colors.onMain)
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityIdentifier("progress.student")
                if let unit = model.report?.unit {
                    Text(verbatim: unit).mbText(theme.type.small).foregroundStyle(theme.colors.onMain.opacity(0.8))
                }
            }
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity)
            if let report = model.report, report.period.label != nil, !report.results.isEmpty {
                let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: Tokens.Space.s2))
                    : AnyLayout(HStackLayout(spacing: Tokens.Space.s2))
                layout {
                    ForEach(report.results, id: \.key) { resultView($0) }
                }
                .fixedSize(horizontal: false, vertical: true)
                .opacity(model.loading ? 0.5 : 1)
                .accessibilityElement(children: .contain)
                .accessibilityIdentifier("progress.summary")
            }
        }
    }

    private func resultView(_ result: ProgressWire.Result) -> some View {
        let tab = ProgressTab(rawValue: result.key.rawValue)
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        return Button {
            if let tab, model.tabs.contains(tab) { Task { await model.select(tab) } }
        } label: {
            VStack(spacing: Tokens.Space.s1) {
                Text(verbatim: result.label).mbText(theme.type.small).foregroundStyle(theme.colors.onMain.opacity(0.8))
                Text(verbatim: result.short ?? result.value).mbText(theme.type.bodyStrong).foregroundStyle(ProgressArt.heroAccent)
                if let detail = result.detail {
                    Text(verbatim: detail).mbText(theme.type.caption).foregroundStyle(theme.colors.onMain.opacity(0.8))
                }
            }
            .multilineTextAlignment(.center)
            .padding(Tokens.Space.s2)
            .frame(maxWidth: .infinity, minHeight: Tokens.Size.control, maxHeight: .infinity, alignment: .top)
            .background(theme.colors.onMain.opacity(0.12), in: shape)
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
    }
}

// MARK: - الغياب

private struct ProgressAbsencesView: View {
    let absences: ProgressWire.Absences

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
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
            }
        }
    }
}
