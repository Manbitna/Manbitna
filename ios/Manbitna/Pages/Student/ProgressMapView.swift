import SwiftUI

/// خريطة الحفظ and خريطة التكرار (029 FR-014 to FR-018; web `progress/map.html`, `progress.css`): the web's own
/// night-sky medallion, then one card with the juz, its two hizb and their units, then the plan, the revision,
/// the log and the sources.
struct ProgressMapView: View {
    let model: StudentProgressModel
    let map: ProgressWire.Map
    let art: ProgressArtStore
    /// Scrolls the page to a card (the footer's «خطة التسميع»).
    let scrollTo: (String) -> Void

    @State private var openUnit: ProgressWire.Unit?
    @State private var logExpanded = false
    @State private var sourcesOpen = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolCalendar) private var calendar

    private var repetition: Bool { map.map == .repetition }
    private static let planId = "progress.plan"

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            ProgressArtView(web: art.web(repetition: repetition), repetition: repetition)
                .task(id: map.artHtml) {
                    art.web(repetition: repetition).onHizb = { hizb in Task { await model.jump(toHizb: hizb) } }
                    art.show(map)
                }
            leaves
            plan
            revise
            log
            Button { sourcesOpen = true } label: {
                Text(verbatim: l10n.t("progress-sources")).mbText(theme.type.body).foregroundStyle(theme.colors.mainText)
                    .underline()
                    .frame(minHeight: Tokens.Size.touchTarget)
            }
            .buttonStyle(.plain)
        }
        .mbBottomSheet(
            isPresented: Binding(get: { openUnit != nil }, set: { if !$0 { openUnit = nil } }),
            title: openUnit?.title
        ) {
            if let unit = openUnit {
                VStack(alignment: .leading, spacing: 0) {
                    unitSheet(unit)
                    if map.canRecord == true, let passage = unit.passage {
                        MbButton(l10n.t("progress-add"), size: .wide) { leaveUnit { await model.record(at: passage) } }
                            .padding([.horizontal, .bottom], Tokens.Space.s4)
                            .accessibilityIdentifier("progress.unit.record")
                    }
                }
            }
        }
        .mbBottomSheet(isPresented: $sourcesOpen, title: l10n.t("progress-sources")) {
            Text(verbatim: map.licence).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(Tokens.Space.s4)
        }
    }

    /// One sheet at a time: the unit's closes before the next opens.
    private func leaveUnit(_ then: @escaping () async -> Void) {
        openUnit = nil
        Task {
            try? await Task.sleep(for: .milliseconds(400))
            await then()
        }
    }

    // MARK: The juz card (`.progress-leaves`)

    /// The juz shown: the selected one of the ring, else the one holding the hizb.
    private var juzIndex: Int {
        map.juz.firstIndex(where: \.selected) ?? min(max((map.hizb - 1) / 2, 0), max(map.juz.count - 1, 0))
    }

    private func openJuz(_ index: Int) {
        let count = max(map.juz.count, 1)
        let number = map.juz.isEmpty ? (index % 30 + 30) % 30 + 1 : map.juz[(index % count + count) % count].number
        Task { await model.jump(toHizb: number * 2 - 1) }
    }

    private var leaves: some View {
        let pale = ProgressArt.pale(repetition: repetition)
        return VStack(alignment: .leading, spacing: 0) {
            turn
            if map.halves.count > 1 {
                ProgressTabs(
                    options: map.halves.map { MbOption(id: String($0.hizb), label: $0.label) },
                    selectedId: String(map.halves.first(where: \.selected)?.hizb ?? map.hizb),
                    fill: ProgressArt.accent(repetition: repetition)
                ) { id in
                    if let hizb = Int(id) { Task { await model.jump(toHizb: hizb) } }
                }
                .accessibilityLabel(l10n.t("progress-hizb-label"))
                .padding(.top, Tokens.Space.s3)
                .padding(.bottom, Tokens.Space.s2)
            }
            Text(verbatim: map.subtotal).mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(theme.colors.fg)
                .padding(.top, Tokens.Space.s1)
                .padding(.bottom, Tokens.Space.s3)
                .accessibilityAddTraits(.isHeader)
            VStack(spacing: 0) {
                ForEach(Array(map.units.enumerated()), id: \.offset) { _, unit in
                    MbHairline()
                    unitRow(unit, pale: pale)
                }
                MbHairline()
            }
            if !map.strip.isEmpty { strip(pale: pale) }
            footer
                .background(pale)
                .padding(.horizontal, -Tokens.Space.s3)
        }
        .padding(.top, Tokens.Space.s4)
        .padding(.horizontal, Tokens.Space.s3)
        .progressPanel(shadow: true)
    }

    /// The juz between its neighbours, the name a picker of all thirty (web `.progress-turn`).
    private var turn: some View {
        let index = juzIndex
        let title = map.juz.indices.contains(index) ? l10n.t("progress-title-juz", map.juz[index].label) : map.hizbTitle
        return HStack(spacing: Tokens.Space.s2) {
            ProgressStepButton(icon: "chevron-left", label: l10n.t("progress-juz-previous")) { openJuz(index - 1) }
            Menu {
                ForEach(Array(map.juz.enumerated()), id: \.offset) { offset, juz in
                    Button { openJuz(offset) } label: {
                        Text(verbatim: l10n.t("progress-title-juz", juz.label))
                    }
                }
            } label: {
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: title)
                        .font(theme.style.headingFamily.font(size: Tokens.TypeScale.title.size, weight: 700))
                        .foregroundStyle(theme.colors.fg)
                    MbIconImage(name: "chevron-down", size: Tokens.Size.iconSm, color: theme.colors.fg2)
                }
                .frame(maxWidth: .infinity, minHeight: Tokens.Size.control)
                .contentShape(Rectangle())
            }
            .accessibilityLabel(l10n.t("progress-juz-choose"))
            .accessibilityValue(title)
            ProgressStepButton(icon: "chevron-right", label: l10n.t("progress-juz-next")) { openJuz(index + 1) }
        }
    }

    private func unitRow(_ unit: ProgressWire.Unit, pale: Color) -> some View {
        Button { openUnit = unit } label: {
            HStack(spacing: Tokens.Space.s3) {
                folio(unit.badge)
                Group {
                    if unit.range.isEmpty {
                        Text(verbatim: unit.title).mbText(theme.type.bodyStrong)
                    } else if unit.division.isEmpty {
                        Text(verbatim: unit.range).mbText(theme.type.bodyStrong)
                    } else {
                        (Text(verbatim: unit.division).bold() + Text(verbatim: "  ") + Text(verbatim: unit.range).font(theme.type.small.font))
                            .mbText(theme.type.body)
                    }
                }
                .foregroundStyle(theme.colors.fg)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                VStack(spacing: 2) {
                    if let meter = unit.meter {
                        Text(verbatim: unit.detail)
                        ProgressMeter(done: meter.done, target: meter.target, complete: unit.mark.state == "complete").frame(width: 60)
                    } else {
                        Text(verbatim: unit.mark.label)
                    }
                }
                .mbText(theme.type.caption)
                .foregroundStyle(unit.mark.state == "revision" ? theme.colors.late : theme.colors.mainText)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                MbIconImage(name: "chevron-right", size: Tokens.Size.iconSm, color: theme.colors.fg2)
            }
            .padding(Tokens.Space.s1)
            .frame(minHeight: Tokens.Size.control)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel([unit.title, unit.range, unit.mark.label, unit.detail].filter { !$0.isEmpty }.joined(separator: " · "))
        .accessibilityAddTraits(.isButton)
    }

    /// The gold eight-pointed badge of a unit's number (web `.progress-folio`).
    private func folio(_ badge: String) -> some View {
        ZStack {
            RoundedRectangle(cornerRadius: 6).strokeBorder(ProgressArt.folio, lineWidth: 1)
            RoundedRectangle(cornerRadius: 6).fill(ProgressArt.folioFill)
                .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(ProgressArt.folio, lineWidth: 1))
                .rotationEffect(.degrees(45))
            Text(verbatim: badge).mbText(theme.type.caption).fontWeight(.bold).foregroundStyle(theme.colors.mainText)
                .environment(\.layoutDirection, .leftToRight)
                .minimumScaleFactor(0.7)
                .lineLimit(1)
        }
        .padding(3)
        .frame(width: 34, height: 34)
        .accessibilityHidden(true)
    }

    /// The hizb in its groups of eighths, each a pale cell in its state's colour (web `.progress-division`).
    private func strip(pale: Color) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s3) {
                Text(verbatim: l10n.t("progress-division")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                Spacer(minLength: 0)
                Text(verbatim: map.hizbTitle).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            }
            HStack(spacing: Tokens.Space.s1) {
                ForEach(Array(map.strip.enumerated()), id: \.offset) { _, part in
                    RoundedRectangle(cornerRadius: 4).fill(ProgressArt.color(forState: part.state))
                        .padding(Tokens.Space.s1)
                        .frame(maxWidth: .infinity, minHeight: Tokens.Size.control)
                        .background(pale, in: RoundedRectangle(cornerRadius: theme.radius.control))
                        .accessibilityElement()
                        .accessibilityLabel(part.title)
                }
            }
            Text(verbatim: l10n.t("progress-division-help")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
        .padding(.vertical, Tokens.Space.s4)
    }

    /// The pale bar under the units: the revision due and the plan, or the period's total and the next passage.
    private var footer: some View {
        HStack(spacing: Tokens.Space.s3) {
            Text(verbatim: repetition ? (map.total ?? "") : "\(l10n.t("progress-revise")) · \(map.due)")
                .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                .frame(maxWidth: .infinity, alignment: .leading)
            if repetition {
                if let next = map.next { MbButton(next.label) { Task { await model.jump(toHizb: next.hizb) } } }
            } else if !map.plan.isEmpty {
                MbButton(l10n.t("progress-plan")) { scrollTo(Self.planId) }
            }
        }
        .padding(Tokens.Space.s3)
    }

    private func unitSheet(_ unit: ProgressWire.Unit) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if !unit.range.isEmpty {
                Text(verbatim: unit.range).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
            Text(verbatim: "\(unit.mark.glyph) \(unit.mark.label)").mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            if !unit.detail.isEmpty { ProgressLine(text: unit.detail) }
            if map.canRecord == true {
                ForEach(unit.assignments ?? [], id: \.lessonId) { assignment in
                    MbHairline()
                    HStack(spacing: Tokens.Space.s3) {
                        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                            Text(verbatim: assignment.line).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                            Text(verbatim: assignment.label).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            ProgressMeter(done: assignment.done, target: assignment.target, complete: assignment.done >= assignment.target)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        if assignment.done < assignment.target {
                            MbButton(l10n.t("progress-add-practice"), variant: .secondary) {
                                leaveUnit {
                                    model.practise(assignment.lessonId, about: "\(assignment.line) · \(assignment.label)", today: calendar.today.iso)
                                }
                            }
                        }
                    }
                }
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    // MARK: Plan, revision, log

    @ViewBuilder private var plan: some View {
        if !map.plan.isEmpty {
            ProgressCard(title: l10n.t("progress-plan"), id: Self.planId) {
                passageList(map.plan, primary: \.label, secondary: \.title) { passage in
                    // A teacher recites the plan with the pupil; the others look the passage up on the map.
                    if map.canRecord == true, let at = passage.passage { await model.record(at: at) } else { await model.jump(toHizb: passage.hizb) }
                }
            }
        }
    }

    @ViewBuilder private var revise: some View {
        if !map.revise.isEmpty {
            ProgressCard(title: l10n.t("progress-revise")) {
                passageList(map.revise, primary: \.title, secondary: \.label) { await model.jump(toHizb: $0.hizb) }
            }
        }
    }

    private func passageList(
        _ passages: [ProgressWire.Passage], primary: KeyPath<ProgressWire.Passage, String>, secondary: KeyPath<ProgressWire.Passage, String>,
        open: @escaping (ProgressWire.Passage) async -> Void
    ) -> some View {
        VStack(spacing: 0) {
            ForEach(Array(passages.enumerated()), id: \.offset) { _, passage in
                Button { Task { await open(passage) } } label: {
                    row(title: passage[keyPath: primary], line: passage[keyPath: secondary], facts: [])
                }
                .buttonStyle(.plain)
                .accessibilityElement(children: .combine)
            }
        }
    }

    /// One line of a card's list (web `.progress-card .progress-units`): bold title, small line, chevron.
    private func row(title: String, line: String, facts: [String]) -> some View {
        HStack(spacing: Tokens.Space.s3) {
            VStack(alignment: .leading, spacing: 0) {
                Text(verbatim: title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                if !line.isEmpty { Text(verbatim: line).mbText(theme.type.small).foregroundStyle(theme.colors.fg2) }
            }
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            ForEach(Array(facts.enumerated()), id: \.offset) { _, fact in
                Text(verbatim: fact).mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(theme.colors.mainText)
            }
            MbIconImage(name: "chevron-right", size: Tokens.Size.iconSm, color: theme.colors.fg2)
        }
        .padding(Tokens.Space.s3)
        .frame(minHeight: Tokens.Size.control)
        .overlay(alignment: .top) { MbHairline() }
        .contentShape(Rectangle())
    }

    @ViewBuilder private var log: some View {
        if !map.log.isEmpty {
            ProgressCard(title: l10n.t("progress-log")) {
                let shown = logExpanded ? map.log : Array(map.log.prefix(5))
                VStack(spacing: 0) {
                    ForEach(Array(shown.enumerated()), id: \.offset) { _, item in
                        row(title: item.title, line: item.line, facts: item.facts)
                            .accessibilityElement(children: .combine)
                    }
                }
                if map.log.count > 5 && !logExpanded {
                    MbButton(l10n.t("history-more"), variant: .secondary, size: .wide) { logExpanded = true }
                }
            }
        }
    }
}
