import SwiftUI

// 046: the one data view of every list. It draws; the screen loads, filters and prints.
// Port of Android `DataView.kt`, with the same parts and names.

/// What one list is showing. Keep it in the screen's model or `@State`, so that rotation and a visit to
/// a record keep it; nothing is stored between launches. `all` means every result, loaded or not.
struct MbDataViewState: Equatable, Hashable, Sendable {
    var view: String?
    var q = ""
    var filters: [String: String] = [:]
    var sort: String?
    var ids: Set<String> = []
    var all = false
    var selecting = false
    /// The title typed for one printout (056 FR-019); only the state handed to `onPrint` carries it.
    var title = ""
    /// The extra columns a printout adds (056 FR-016); only the state handed to `onPrint` carries them.
    var columns: [String] = []

    /// A new view, search or filter clears the selection (FR-022); the same value changes nothing.
    func withView(_ key: String?) -> Self {
        if key == view { return self }
        var next = leaveSelection()
        next.view = key
        return next
    }

    func withQuery(_ text: String) -> Self {
        if text == q { return self }
        var next = leaveSelection()
        next.q = text
        return next
    }

    func withFilters(_ values: [String: String]) -> Self { withFilters(values, order: sort) }

    func withFilters(_ values: [String: String], order: String?) -> Self {
        let used = values.filter { !$0.value.isEmpty }
        var next = used == filters ? self : leaveSelection()
        next.filters = used
        next.sort = order
        return next
    }

    func without(_ name: String) -> Self { withFilters(filters.filter { $0.key != name }) }

    /// Search and filters off; the view and the order stay.
    func cleared() -> Self { withQuery("").withFilters([:]) }

    var narrowed: Bool { !q.isEmpty || !filters.isEmpty }

    func startSelecting(_ id: String? = nil) -> Self {
        var next = self
        next.selecting = true
        if let id { next.ids.insert(id) }
        return next
    }

    /// Unticking a row of "every result" keeps the other `loaded` rows: the API cannot exclude ids.
    func toggle(_ id: String, loaded: [String]) -> Self {
        var next = self
        next.selecting = true
        if all {
            next.all = false
            next.ids = Set(loaded).subtracting([id])
        } else if next.ids.remove(id) == nil {
            next.ids.insert(id)
        }
        return next
    }

    func selectAll() -> Self {
        var next = leaveSelection()
        next.all = true
        next.selecting = true
        return next
    }

    func leaveSelection() -> Self {
        var next = self
        next.ids = []
        next.all = false
        next.selecting = false
        return next
    }

    func isSelected(_ id: String) -> Bool { all || ids.contains(id) }

    func selectedCount(total: Int) -> Int { all ? total : ids.count }
}

/// A row button or ⋯ item. `done` shows that the row button did its job.
struct MbDataAction {
    let label: String
    /// An icon name from `Icons.xcassets`.
    let icon: String
    /// False keeps a bulk action in its place, greyed out.
    var enabled = true
    var danger = false
    var done = false
    var action: () -> Void = {}
}

struct MbDataChip {
    let kind: MbStatusKind
    let label: String
}

struct MbDataRow: Identifiable {
    let id: String
    let title: String
    /// The second line; wrap phone numbers, ids and times in `mbLtr`.
    var second = ""
    /// As the money formatter gives it: already isolated, so it is not wrapped again.
    var amount: String?
    var amountDanger = false
    var chip: MbDataChip?
    /// The column that carries `chip`: the chip goes when a person hides that column.
    var chipColumn: String? = nil
    var button: MbDataAction?
    var menu: [MbDataAction] = []
    /// The two answers of a row that waits for one, under its text: the usual one first.
    var answers: [MbDataAction] = []
    /// Day heading of day lists; a heading is drawn where it changes.
    var day: String?
    /// 056: the parts of the second line a person can choose, by field key.
    var details: [String: String] = [:]

    /// A chip and a button leave no room for the name beside them (009 FR-040).
    var isCrowded: Bool { chip != nil && button != nil }
}

struct MbViewTab: Identifiable {
    let key: String
    let label: String
    /// Nil hides the number.
    let count: Int?
    var id: String { key }
}

/// A filter of the sheet: a choice, or an ISO date when `date`.
struct MbDataFilter: Identifiable {
    let name: String
    let label: String
    var choices: [MbOption] = []
    var date = false
    /// What the empty choice says when it does not mean everything.
    var any: String?
    var id: String { name }
}

enum MbDataPhase { case ready, loading, failed }

/// Keeps a phone number, id or time left to right inside Arabic text.
func mbLtr(_ text: String) -> String { "\u{2066}\(text)\u{2069}" }

/// The card of 046, drawn slice by slice so that rows stay lazy.
private struct MbCardSlice: ViewModifier {
    var top = false
    var bottom = false
    @Environment(\.mbTheme) private var theme

    func body(content: Content) -> some View {
        let radius = theme.radius.card
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: top ? radius : 0, bottomLeadingRadius: bottom ? radius : 0,
            bottomTrailingRadius: bottom ? radius : 0, topTrailingRadius: top ? radius : 0
        )
        content
            .frame(maxWidth: .infinity)
            .background(theme.colors.raised)
            .overlay {
                // An open side is pushed past the slice and clipped away.
                RoundedRectangle(cornerRadius: radius)
                    .strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair)
                    .padding(.top, top ? 0 : -radius - 1)
                    .padding(.bottom, bottom ? 0 : -radius - 1)
                    .allowsHitTesting(false)
            }
            .clipShape(shape)
    }
}

/// Views, bar, chips, rows, footer, selection bar and the empty, loading and failed states of a list.
/// It scrolls by itself. `total` counts every result of `state`; `rows` are those loaded.
/// `onPrint` gets the state to print (ids, or all, or neither, and a typed title); `printTitle` is the
/// usual title it offers to change. `views` start with the default.
struct MbDataView<Header: View>: View {
    @Binding var state: MbDataViewState
    let rows: [MbDataRow]
    let total: Int
    let emptyText: String
    /// The way out of an empty list: adding what it lacks (008 FR-012).
    var emptyAction: MbDataAction?
    var views: [MbViewTab] = []
    /// Nil on lists without search.
    var searchLabel: String?
    var filters: [MbDataFilter] = []
    /// Orders offered in the filter sheet besides the usual one; the id is the `sort` value.
    var sorts: [MbOption] = []
    var phase = MbDataPhase.ready
    var onRetry: () -> Void = {}
    var loadingMore = false
    var onLoadMore: () -> Void = {}
    /// Nil when rows do not open.
    var onOpen: ((MbDataRow) -> Void)?
    var bulk: [MbDataAction]
    /// Results the sheet's pending choice would give; nil hides the number.
    var draftCount: Int?
    var onDraftChange: (MbDataViewState) -> Void = { _ in }
    /// The one line of totals of a money list, above the footer (046 FR-003).
    var totals: String?
    var cut = false
    /// 056: the details a person can choose; empty leaves the list without a picker.
    var fields: [MbColumn] = []
    /// Which list the choice is kept for.
    var choiceList = ""
    let printTitle: String
    let onPrint: (MbDataViewState) -> Void
    /// Scrolls above the card: a money total line.
    @ViewBuilder var header: () -> Header

    @WrittenDates private var dates
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var menuFor: String?
    @State private var sheetOpen = false
    /// The title being typed before a print; nil when nothing is asked.
    @State private var naming: String?
    @State private var choosing = false
    @State private var choice = ""
    @Environment(\.columnScope) private var columnScope
    @State private var barHeight: CGFloat = 0

    var body: some View {
        ScrollView {
            // Not lazy: near its end a lazy stack kept swapping its measured height for an estimate, for ever, and froze
            // (as 051 FR-018); a list reads 25 rows at a time.
            VStack(spacing: 0) {
                header()
                top.modifier(MbCardSlice(top: true))
                content
            }
            // The card keeps off whatever sits above and below it (046 FR-001).
            .padding(Tokens.Space.s3)
        }
        .scrollDismissesKeyboard(.interactively)
        .environment(\.mbSurfaceFill, theme.colors.raised)
        .accessibilityAction(.escape) { state = state.leaveSelection() }
        .mbBottomSheet(isPresented: menuOpen, title: menuRow?.title) {
            if let row = menuRow { MbRowMenu(row: row) { menuFor = nil } }
        }
        .mbBottomSheet(
            isPresented: Binding(get: { naming != nil }, set: { if !$0 { naming = nil } }),
            title: l10n.t("progress-print-action")
        ) {
            VStack(spacing: Tokens.Space.s3) {
                MbTextField(
                    label: l10n.t("dv-print-title"),
                    text: Binding(get: { naming ?? "" }, set: { if naming != nil { naming = String($0.prefix(120)) } })
                )
                .submitLabel(.done)
                .onSubmit(printNamed)
                MbSheetButtons(confirm: l10n.t("progress-print-action"), onConfirm: printNamed)
            }
            .padding(Tokens.Space.s4)
        }
        .mbBottomSheet(isPresented: $choosing, title: l10n.t("dv-columns")) {
            MbColumnsPicker(
                fields: fields, saved: choice, sample: rows.first,
                onSave: { save($0); choosing = false }, onCancel: { choosing = false }
            )
        }
        .onChange(of: choiceKey, initial: true) { choice = UserDefaults.standard.string(forKey: choiceKey) ?? "" }
        .modifier(MbFilterSheet(
            isPresented: $sheetOpen, state: $state, filters: filters, sorts: sorts,
            resultCount: draftCount, onDraftChange: onDraftChange
        ))
    }

    private var choiceKey: String { "mb_columns/\(columnScope)/\(choiceList)" }

    private func save(_ next: String) {
        choice = next
        if next.isEmpty { UserDefaults.standard.removeObject(forKey: choiceKey) }
        else { UserDefaults.standard.set(next, forKey: choiceKey) }
    }

    private var shownRows: [MbDataRow] {
        guard !fields.isEmpty else { return rows }
        return rows.map { row in
            var next = row
            if !choice.isEmpty { next.second = row.joined(fields, choice) }
            if fields.contains(where: { $0.key == row.chipColumn && !$0.shown(choice) }) { next.chip = nil }
            return next
        }
    }

    private func askTitle() { naming = printTitle }

    private func printNamed() {
        guard let typed = naming?.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        naming = nil
        var printing = state
        printing.title = typed == printTitle ? "" : typed
        // What the printout adds, and `-key` for each recommended detail a person took off (056 FR-016).
        printing.columns = fields.filter { $0.kind == .additional && $0.shown(choice) }.map(\.key)
            + fields.filter { $0.kind == .recommended && !$0.shown(choice) }.map { "-\($0.key)" }
        onPrint(printing)
    }

    private var menuRow: MbDataRow? { shownRows.first { $0.id == menuFor } }

    private var menuOpen: Binding<Bool> {
        Binding(get: { menuRow != nil }, set: { if !$0 { menuFor = nil } })
    }

    private var top: some View {
        VStack(spacing: 0) {
            // The usual view is the one with an empty key, else the first.
            if let first = views.first(where: \.key.isEmpty) ?? views.first {
                MbViewTabs(views: views, selected: state.view ?? first.key) { key in
                    state = state.withView(key == first.key ? nil : key)
                }
            }
            // The two bars trade places at one height and the chips stay, so that no row moves under the finger.
            if state.selecting {
                selectionBar
            } else {
                dataBar.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { barHeight = $0 }
            }
            chips
        }
    }

    @ViewBuilder private var content: some View {
        if phase == .loading {
            MbSkeleton(rows: 5).padding(Tokens.Space.s4).modifier(MbCardSlice(bottom: true))
        } else if phase == .failed {
            stateBlock(l10n.t("mobile-data-view-failed"), icon: "circle-alert") {
                MbButton(l10n.t("sync-retry"), variant: .secondary, icon: "refresh-cw", action: onRetry)
            }
        } else if rows.isEmpty && state.narrowed {
            stateBlock(l10n.t("mobile-data-view-none"), icon: "search", detail: l10n.t("mobile-data-view-none-hint")) {
                MbButton(l10n.t("audit-filter-clear"), variant: .secondary, icon: "x") { state = state.cleared() }
            }
        } else if rows.isEmpty {
            stateBlock(emptyText) {
                if let emptyAction { MbButton(emptyAction.label, variant: .secondary, icon: emptyAction.icon, action: emptyAction.action) }
            }
        } else {
            let rows = shownRows
            let loaded = rows.map(\.id)
            ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                VStack(spacing: 0) {
                    if let day = row.day, index == 0 || rows[index - 1].day != day { dayHeading(day) }
                    dataRow(row, loaded: loaded)
                }
                .modifier(MbCardSlice())
            }
            if let totals {
                Text(verbatim: totals)
                    .mbText(theme.type.bodyStrong)
                    .monospacedDigit()
                    .foregroundStyle(theme.colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.vertical, Tokens.Space.s2)
                    .modifier(MbCardSlice())
            }
            footer.modifier(MbCardSlice(bottom: true))
        }
    }

    // MARK: Bar

    @ViewBuilder private var dataBar: some View {
        // Keep search and icons on one row at normal text sizes using the short placeholder when crowded (046 amendment 2026-12-30).
        let crowded = searchLabel != nil && (!filters.isEmpty || !sorts.isEmpty || !fields.isEmpty)
        let stacked = typeSize.isAccessibilitySize
        let layout = stacked
            ? AnyLayout(VStackLayout(alignment: .trailing, spacing: Tokens.Space.s1))
            : AnyLayout(HStackLayout(spacing: Tokens.Space.s1))
        layout {
            if let searchLabel {
                MbSearchField(
                    label: crowded && !stacked ? l10n.t("action-search") : searchLabel,
                    query: Binding(get: { state.q }, set: { state = state.withQuery($0) }),
                    clearLabel: l10n.t("mobile-data-view-clear"), showsLabel: false
                )
                .accessibilityLabel(searchLabel)
                .frame(maxWidth: .infinity)
            } else {
                Spacer(minLength: 0)
            }
            HStack(spacing: 0) {
                if !filters.isEmpty || !sorts.isEmpty { filterButton }
                if !fields.isEmpty {
                    MbIconButton(icon: "columns", label: l10n.t("dv-columns")) { choosing = true }
                        .background(choice.isEmpty ? .clear : theme.colors.mainTint, in: RoundedRectangle(cornerRadius: theme.radius.control))
                }
                MbIconButton(icon: "printer", label: l10n.t("progress-print-action"), action: askTitle)
                MbIconButton(icon: "circle-check", label: l10n.t("mobile-data-view-select")) {
                    state = state.startSelecting()
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s3)
        .padding(.vertical, Tokens.Space.s2)
    }

    private var filterButton: some View {
        let on = state.filters.count
        return MbIconButton(icon: "funnel", label: l10n.t("inbox-filter"), badgeCount: on) { sheetOpen = true }
            .background(on > 0 ? theme.colors.mainTint : .clear, in: RoundedRectangle(cornerRadius: theme.radius.control))
    }

    private var selectionBar: some View {
        let count = state.selectedCount(total: total)
        return HStack(spacing: Tokens.Space.s1) {
            // The box sits over the rows' boxes and takes every result, as in the web's table header.
            Button {
                var none = state
                none.all = false
                none.ids = []
                state = state.all ? none : state.selectAll()
            } label: {
                HStack(spacing: Tokens.Space.s3) {
                    checkMark(state.all)
                    Text(verbatim: l10n.t("mobile-data-view-selected", digits.format(count)))
                        .mbText(theme.type.bodyStrong)
                        .foregroundStyle(theme.colors.mainText)
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                    Spacer(minLength: 0)
                }
                .padding(.leading, Tokens.Space.s4)
                .frame(minHeight: Tokens.Size.touchTarget)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(l10n.t("mobile-data-view-select-all", digits.format(total)))
            .accessibilityValue(l10n.t("mobile-data-view-selected", digits.format(count)))
            .accessibilityAddTraits(state.all ? .isSelected : [])
            // More than three icons push the count out: the first stays, the others go behind «⋮».
            ForEach(Array((bulk.count > 3 ? Array(bulk.prefix(1)) : bulk).enumerated()), id: \.offset) { _, item in
                // Icons only: labels push the count out of the one row, sooner in French.
                MbIconButton(
                    icon: item.icon, label: item.label, variant: item.danger ? .danger : .plain,
                    enabled: item.enabled && count > 0, action: item.action
                )
            }
            if bulk.count > 3 {
                Menu {
                    ForEach(Array(bulk.dropFirst().enumerated()), id: \.offset) { _, item in
                        Button(item.label, role: item.danger ? .destructive : nil, action: item.action).disabled(!item.enabled)
                    }
                } label: {
                    MbIconImage(name: "ellipsis-vertical", color: count > 0 ? theme.colors.fg : theme.colors.stone)
                        .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                        .contentShape(Rectangle())
                }
                .disabled(count == 0)
                .accessibilityLabel(l10n.t("nav-more"))
            }
            MbIconButton(icon: "printer", label: l10n.t("mobile-data-view-print-selected"), enabled: count > 0, action: askTitle)
            MbIconButton(icon: "x", label: l10n.t("mobile-data-view-unselect")) { state = state.leaveSelection() }
        }
        .padding(.trailing, Tokens.Space.s3)
        .padding(.vertical, Tokens.Space.s1)
        .frame(maxWidth: .infinity, minHeight: max(0, barHeight - Tokens.Space.s2), alignment: .leading)
        .background(theme.colors.mainTint)
        // The gap keeps the tint off the selected view, which has the same one.
        .padding(.top, Tokens.Space.s2)
    }

    @ViewBuilder private var chips: some View {
        let on = filters.filter { state.filters[$0.name] != nil }
        if !on.isEmpty {
            MbChipFlowLayout(spacing: Tokens.Space.s2) {
                ForEach(on) { filter in chip(filter) }
                if on.count > 1 {
                    MbIconButton(icon: "x", label: l10n.t("audit-filter-clear")) { state = state.withFilters([:]) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.bottom, Tokens.Space.s2)
        }
    }

    private func chip(_ filter: MbDataFilter) -> some View {
        let value = state.filters[filter.name] ?? ""
        let shown = filter.date ? dates.date(value) : filter.choices.first { $0.id == value }?.label ?? value
        let text = "\(filter.label): \(shown)"
        return Button { state = state.without(filter.name) } label: {
            HStack(spacing: Tokens.Space.s1) {
                Text(verbatim: text).mbText(theme.type.small).fontWeight(.semibold)
                MbIconImage(name: "x", size: Tokens.Size.iconSm, color: theme.colors.mainText)
            }
            .foregroundStyle(theme.colors.mainText)
            .padding(.horizontal, Tokens.Space.s3)
            .frame(minHeight: 36)
            .background(theme.colors.mainTint, in: Capsule())
            .frame(minHeight: Tokens.Size.touchTarget)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(l10n.t("mobile-data-view-remove", text))
    }

    // MARK: Rows

    private func dayHeading(_ text: String) -> some View {
        Text(verbatim: text)
            .mbText(theme.type.small).fontWeight(.semibold)
            .foregroundStyle(theme.colors.fg)
            .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
            .padding(.horizontal, Tokens.Space.s4)
            .background(theme.colors.bg)
            .accessibilityAddTraits(.isHeader)
    }

    private func dataRow(_ row: MbDataRow, loaded: [String]) -> some View {
        let selecting = state.selecting
        let selected = selecting && state.isSelected(row.id)
        let button = selecting ? nil : row.button
        // Beside a chip and a button, or at large sizes, the name is cut: they move under the text (009 FR-040).
        let stacked = typeSize > .xLarge || (!selecting && row.isCrowded)
        let hasExtra = row.amount != nil || row.chip != nil || button != nil
        let select: () -> Void = { state = state.startSelecting(row.id) }
        let tick: () -> Void = { state = state.toggle(row.id, loaded: loaded) }
        var actions: [MbRowAction] = []
        if !selecting {
            actions.append(MbRowAction(name: l10n.t("mobile-data-view-select"), run: select))
            // Under the text the row button is part of the row for VoiceOver, so it is an action too.
            if stacked, let button, !button.done { actions.append(MbRowAction(name: button.label, run: button.action)) }
            actions += row.answers.map { MbRowAction(name: $0.label, run: $0.action) }
            actions += row.menu.map { MbRowAction(name: $0.label, run: $0.action) }
        }
        let answering = !row.answers.isEmpty && !selecting
        let under: AnyView? = answering ? AnyView(answers(row)) : stacked && hasExtra ? AnyView(
            // A long chip (who comes, and when) sends the button to the next line.
            MbChipFlowLayout { extra(row, button: button) }
        ) : nil
        let beside = (!stacked || answering) && hasExtra
        let onTap: (() -> Void)? = selecting ? tick : onOpen.map { fn in { fn(row) } }
        let hold: (() -> Void)? = selecting ? nil : select
        return MbListRow(
            primary: row.title, secondary: row.second, selected: selected, trailingIsAction: true,
            onTap: onTap,
            dataRow: true, onLongPress: hold, actions: actions, below: under,
            leading: { leading(selecting: selecting, selected: selected) },
            trailing: { trailing(row, extra: beside, button: button) }
        )
    }

    @ViewBuilder private func leading(selecting: Bool, selected: Bool) -> some View {
        if selecting { checkMark(selected) }
    }

    private func trailing(_ row: MbDataRow, extra beside: Bool, button: MbDataAction?) -> some View {
        HStack(spacing: 0) {
            if beside { HStack(spacing: Tokens.Space.s2) { extra(row, button: button) }.fixedSize() }
            if !state.selecting && !row.menu.isEmpty {
                MbIconButton(icon: "ellipsis-vertical", label: l10n.t("mobile-data-view-more", row.title)) {
                    menuFor = row.id
                }
            }
        }
    }

    @ViewBuilder private func extra(_ row: MbDataRow, button: MbDataAction?) -> some View {
        if let amount = row.amount {
            Text(verbatim: amount)
                .mbText(theme.type.bodyStrong)
                .monospacedDigit()
                .foregroundStyle(row.amountDanger ? theme.colors.absent : theme.colors.fg)
        }
        if let chip = row.chip { MbStatusChip(kind: chip.kind, label: chip.label) }
        if let button { rowButton(button) }
    }

    private func answers(_ row: MbDataRow) -> some View {
        MbButtonRow {
            ForEach(Array(row.answers.enumerated()), id: \.offset) { index, answer in
                let variant: MbButtonVariant = answer.danger ? .danger : (index == 0 ? .tinted : .secondary)
                MbButton(answer.label, variant: variant, icon: answer.icon, size: .wide, action: answer.action)
            }
        }
    }

    /// The school-tinted row button; once done it is a word with a tick.
    @ViewBuilder private func rowButton(_ button: MbDataAction) -> some View {
        if button.done {
            HStack(spacing: Tokens.Space.s1) {
                MbIconImage(name: "check", size: Tokens.Size.iconSm, color: theme.colors.fg2)
                Text(verbatim: button.label).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
        } else {
            MbButton(button.label, variant: .tinted, icon: button.icon, action: button.action)
        }
    }

    /// The box of #10 without its label: the whole row is the target.
    private func checkMark(_ checked: Bool) -> some View {
        RoundedRectangle(cornerRadius: 4)
            .fill(checked ? theme.colors.main : theme.colors.bg)
            .overlay(RoundedRectangle(cornerRadius: 4)
                .strokeBorder(checked ? theme.colors.main : theme.colors.stone, lineWidth: Tokens.Size.hair))
            .overlay { if checked { MbIconImage(name: "check", size: 14, color: theme.colors.onMain) } }
            .frame(width: 20, height: 20)
            .accessibilityHidden(true)
    }

    // MARK: Footer and states

    private var footer: some View {
        MbDataFooter(
            shown: rows.count, total: total, more: rows.count < total, loadingMore: loadingMore, cut: cut, onLoadMore: onLoadMore
        )
    }

    private func stateBlock<Action: View>(
        _ text: String, icon: String? = nil, detail: String? = nil, @ViewBuilder action: () -> Action
    ) -> some View {
        VStack(spacing: 0) {
            MbEmptyState(text: text, detail: detail, icon: icon)
            action()
        }
        .padding(.bottom, Tokens.Space.s4)
        .modifier(MbCardSlice(bottom: true))
    }
}

extension MbDataView where Header == EmptyView {
    init(
        state: Binding<MbDataViewState>, rows: [MbDataRow], total: Int, emptyText: String, emptyAction: MbDataAction? = nil,
        views: [MbViewTab] = [], searchLabel: String? = nil, filters: [MbDataFilter] = [], sorts: [MbOption] = [],
        phase: MbDataPhase = .ready, onRetry: @escaping () -> Void = {}, loadingMore: Bool = false,
        onLoadMore: @escaping () -> Void = {}, onOpen: ((MbDataRow) -> Void)? = nil, bulk: [MbDataAction] = [],
        draftCount: Int? = nil, onDraftChange: @escaping (MbDataViewState) -> Void = { _ in },
        fields: [MbColumn] = [], choiceList: String = "",
        printTitle: String, onPrint: @escaping (MbDataViewState) -> Void
    ) {
        self.init(
            state: state, rows: rows, total: total, emptyText: emptyText, emptyAction: emptyAction, views: views, searchLabel: searchLabel,
            filters: filters, sorts: sorts, phase: phase, onRetry: onRetry, loadingMore: loadingMore,
            onLoadMore: onLoadMore, onOpen: onOpen, bulk: bulk, draftCount: draftCount,
            onDraftChange: onDraftChange, fields: fields, choiceList: choiceList, printTitle: printTitle, onPrint: onPrint, header: { EmptyView() }
        )
    }
}

/// «shown of total» and the next page; the foot of a data view, also used alone.
struct MbDataFooter: View {
    let shown: Int
    let total: Int
    let more: Bool
    var loadingMore = false
    /// `total` is a lower bound: the list stopped at its row limit.
    var cut = false
    let onLoadMore: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        HStack {
            Text(verbatim: l10n.t("mobile-data-view-count", digits.format(shown), digits.format(total) + (cut ? "+" : "")))
                .mbText(theme.type.small)
                .monospacedDigit()
                .foregroundStyle(theme.colors.fg2)
            Spacer(minLength: Tokens.Space.s2)
            if more {
                MbButton(
                    l10n.t("directory-more"), variant: .secondary, icon: "chevron-down",
                    loading: loadingMore, action: onLoadMore
                )
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s1)
        .frame(minHeight: 56)
    }
}

/// The views, with a fade and a chevron on each side that has more (FR-004).
struct MbViewTabs: View {
    let views: [MbViewTab]
    let selected: String
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.layoutDirection) private var direction
    /// The left and right edges only: a frame's height on screen changes with every step of the page's scroll, and
    /// storing it laid the list out again without end.
    @State private var frame = [CGFloat.zero, 0]
    @State private var content = [CGFloat.zero, 0]

    private nonisolated static func edges(_ geometry: GeometryProxy) -> [CGFloat] {
        let frame = geometry.frame(in: .global)
        return [frame.minX, frame.maxX]
    }

    var body: some View {
        // Global frames are physical, so which side is the start depends on the direction.
        let pastLeft = content[0] < frame[0] - 1
        let pastRight = content[1] > frame[1] + 1
        let rtl = direction == .rightToLeft
        ScrollViewReader { proxy in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: Tokens.Space.s1) {
                    ForEach(views) { tab($0).id($0.key) }
                }
                .padding(.horizontal, Tokens.Space.s3)
                .onGeometryChange(for: [CGFloat].self) { Self.edges($0) } action: { content = $0 }
            }
            .onGeometryChange(for: [CGFloat].self) { Self.edges($0) } action: { frame = $0 }
            // A view chosen from another page may start off screen.
            .onAppear { proxy.scrollTo(selected, anchor: .center) }
            // The counts arrive later and widen the row, which would leave its start off screen.
            .onChange(of: (content[1] - content[0]).rounded()) { proxy.scrollTo(selected, anchor: .center) }
            .overlay(alignment: .leading) {
                if rtl ? pastRight : pastLeft {
                    more(start: true) { withAnimation { proxy.scrollTo(views.first?.key, anchor: .leading) } }
                }
            }
            .overlay(alignment: .trailing) {
                if rtl ? pastLeft : pastRight {
                    more(start: false) { withAnimation { proxy.scrollTo(views.last?.key, anchor: .trailing) } }
                }
            }
        }
        .padding(.top, Tokens.Space.s2)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(l10n.t("mobile-data-view-views"))
    }

    private func tab(_ view: MbViewTab) -> some View {
        let on = view.key == selected
        let ink = on ? theme.colors.mainText : theme.colors.fg2
        return Button { onSelect(view.key) } label: {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: view.label).mbText(theme.type.bodyStrong)
                if let count = view.count { Text(verbatim: digits.format(count)).mbText(theme.type.small).monospacedDigit() }
            }
            .foregroundStyle(ink)
            .fixedSize()
            .padding(.horizontal, Tokens.Space.s3)
            .frame(minHeight: Tokens.Size.touchTarget)
            .background(on ? theme.colors.mainTint : .clear, in: RoundedRectangle(cornerRadius: theme.radius.control))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// Hidden from VoiceOver, which scrolls the row by itself. The chevrons mirror themselves.
    private func more(start: Bool, action: @escaping () -> Void) -> some View {
        let raised = theme.colors.raised
        // Gradient points are physical: the opaque end is the outer edge.
        let fromLeft = start == (direction == .leftToRight)
        return Button(action: action) {
            MbIconImage(name: start ? "chevron-left" : "chevron-right", size: Tokens.Size.iconMd, color: theme.colors.mainText)
                .padding(.horizontal, Tokens.Space.s1)
                .frame(width: 36, alignment: start ? .leading : .trailing)
                .frame(maxHeight: .infinity)
                .background(LinearGradient(
                    stops: [.init(color: raised, location: 0.30), .init(color: raised.opacity(0), location: 1)],
                    startPoint: fromLeft ? .leading : .trailing, endPoint: fromLeft ? .trailing : .leading
                ))
        }
        .buttonStyle(.plain)
        .accessibilityHidden(true)
    }
}

/// The ⋯ items of one row, inside the bottom sheet: a card of icon rows, as in حسابي. Danger items are tinted, in a
/// card of their own.
struct MbRowMenu: View {
    let row: MbDataRow
    let onDone: () -> Void

    var body: some View {
        VStack(spacing: Tokens.Space.s3) {
            card(row.menu.filter { !$0.danger })
            card(row.menu.filter(\.danger))
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.top, Tokens.Space.s2)
        .padding(.bottom, Tokens.Space.s4)
    }

    @ViewBuilder private func card(_ items: [MbDataAction]) -> some View {
        if !items.isEmpty {
            MbListCard {
                ForEach(Array(items.enumerated()), id: \.offset) { index, item in
                    MbListRow(
                        primary: item.label, showDivider: index < items.count - 1, danger: item.danger,
                        onTap: { onDone(); item.action() },
                        leading: { MbIconTile(icon: item.icon, danger: item.danger) }, trailing: { MbChevron() }
                    )
                }
            }
        }
    }
}

/// The filters and the order, in a bottom sheet; nothing applies until «عرض النتائج».
struct MbFilterSheet: ViewModifier {
    @Binding var isPresented: Bool
    @Binding var state: MbDataViewState
    let filters: [MbDataFilter]
    let sorts: [MbOption]
    let resultCount: Int?
    let onDraftChange: (MbDataViewState) -> Void

    @State private var draft = MbDataViewState()

    func body(content: Content) -> some View {
        content
            .onChange(of: isPresented) { _, open in if open { draft = state } }
            .mbBottomSheet(isPresented: $isPresented, title: nil) {
                MbFilterFields(draft: change, filters: filters, sorts: sorts, showsTitle: true)
            } footer: {
                MbFilterFooter(resultCount: resultCount) {
                    state = draft
                    isPresented = false
                } onClear: {
                    change.wrappedValue = draft.withFilters([:], order: nil)
                }
            }
    }

    private var change: Binding<MbDataViewState> {
        Binding(get: { draft }, set: { draft = $0; onDraftChange($0) })
    }
}

struct MbFilterFields: View {
    @Binding var draft: MbDataViewState
    let filters: [MbDataFilter]
    let sorts: [MbOption]
    var showsTitle = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if showsTitle {
                Text(verbatim: l10n.t("mobile-data-view-sheet"))
                    .mbText(theme.type.heading)
                    .foregroundStyle(theme.colors.fg)
                    .accessibilityAddTraits(.isHeader)
            }
            ForEach(filters) { filter in field(filter) }
            if !sorts.isEmpty {
                MbSelect(
                    label: l10n.t("mobile-data-view-sort"),
                    options: [MbOption(id: "", label: l10n.t("mobile-data-view-sort-default"))] + sorts,
                    selectedId: draft.sort ?? ""
                ) { draft.sort = $0.isEmpty ? nil : $0 }
            }
        }
        .padding(Tokens.Space.s4)
    }

    @ViewBuilder private func field(_ filter: MbDataFilter) -> some View {
        let value = draft.filters[filter.name] ?? ""
        let set = { (next: String) in
            var values = draft.filters
            values[filter.name] = next
            draft = draft.withFilters(values)
        }
        if filter.date {
            MbDatePicker(label: filter.label, value: LocalDate(iso: value)) {
                set($0.iso)
            }
        } else {
            MbSelect(
                label: filter.label,
                options: [MbOption(id: "", label: filter.any ?? l10n.t("behaviour-filter-all"))] + filter.choices,
                selectedId: value, onSelect: set
            )
        }
    }
}

struct MbFilterFooter: View {
    let resultCount: Int?
    let onApply: () -> Void
    let onClear: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        MbButtonRow {
            MbButton(l10n.t("mobile-data-view-clear"), variant: .secondary, size: .wide, action: onClear)
            MbButton(
                resultCount.map { l10n.t("mobile-data-view-results", digits.format($0)) }
                    ?? l10n.t("mobile-data-view-results-plain"),
                size: .wide, action: onApply
            )
        }
    }
}
