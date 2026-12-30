import SwiftUI

// Port of Android `ui/components/Content.kt` (009 components 22 to 26, 30, 31): list rows, section
// headers, status chips, badges, avatars, details and tables.

// MARK: - Shared layout

/// Wraps its children onto new lines, like Compose `FlowRow`. SwiftUI mirrors the result itself in
/// right-to-left layouts, so the first child sits at the reading start.
struct MbChipFlowLayout: Layout {
    var spacing: CGFloat = Tokens.Space.s2
    var lineSpacing: CGFloat = Tokens.Space.s1

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let lines = arrange(width: proposal.width ?? .infinity, subviews: subviews)
        let width = lines.map(\.width).max() ?? 0
        let height = lines.reduce(0) { $0 + $1.height } + lineSpacing * CGFloat(max(0, lines.count - 1))
        return CGSize(width: proposal.width.map { min($0, max(width, 0)) } ?? width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for line in arrange(width: bounds.width, subviews: subviews) {
            var x = bounds.minX
            for item in line.items {
                let size = subviews[item].sizeThatFits(.unspecified)
                subviews[item].place(at: CGPoint(x: x, y: y + (line.height - size.height) / 2), proposal: ProposedViewSize(size))
                x += size.width + spacing
            }
            y += line.height + lineSpacing
        }
    }

    private struct Line {
        var items: [Int] = []
        var width: CGFloat = 0
        var height: CGFloat = 0
    }

    private func arrange(width: CGFloat, subviews: Subviews) -> [Line] {
        var lines: [Line] = []
        var line = Line()
        for index in subviews.indices {
            let size = subviews[index].sizeThatFits(.unspecified)
            let needed = line.items.isEmpty ? size.width : line.width + spacing + size.width
            if needed > width, !line.items.isEmpty {
                lines.append(line)
                line = Line()
            }
            line.width = line.items.isEmpty ? size.width : line.width + spacing + size.width
            line.height = max(line.height, size.height)
            line.items.append(index)
        }
        if !line.items.isEmpty { lines.append(line) }
        return lines
    }
}

/// A one-pixel line in the theme's `line` colour.
struct MbHairline: View {
    var inset: CGFloat = 0
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Rectangle()
            .fill(theme.colors.line)
            .frame(height: Tokens.Size.hair)
            .padding(.leading, inset)
            .accessibilityHidden(true)
    }
}

/// The reading direction of a text's content: the first strong letter decides, else `fallback`
/// (Android `TextDirection.Content`). A notice or a message follows its own language, not the app's.
func mbContentDirection(of text: String, fallback: LayoutDirection) -> LayoutDirection {
    for scalar in text.unicodeScalars where scalar.properties.isAlphabetic {
        switch scalar.value {
        case 0x0590...0x08FF, 0xFB1D...0xFDFF, 0xFE70...0xFEFF: return .rightToLeft
        default: return .leftToRight
        }
    }
    return fallback
}

/// Wraps `value` in a left-to-right isolate, so an ID, phone number or email reads in order inside
/// Arabic text (contracts/ui-screens.md rule 4).
func mbLTRIsolate(_ value: String) -> String {
    "\u{2066}\(value)\u{2069}"
}

private struct MbSurfaceFillKey: EnvironmentKey {
    static let defaultValue: Color? = nil
}

private struct MbRowWrapsKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// A row whose second line is content, not a hint, shows all of it.
    var mbRowWraps: Bool {
        get { self[MbRowWrapsKey.self] }
        set { self[MbRowWrapsKey.self] = newValue }
    }

    /// The ground a row or header sits on when it is not the page's `bg` (a list card, a white top bar).
    var mbSurfaceFill: Color? {
        get { self[MbSurfaceFillKey.self] }
        set { self[MbSurfaceFillKey.self] = newValue }
    }
}

/// The white rounded card that holds a run of list rows (028 M01). The rows draw their own dividers.
struct MbListCard<Content: View>: View {
    @ViewBuilder var content: () -> Content
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.card)
        VStack(spacing: 0, content: content)
            .environment(\.mbSurfaceFill, theme.colors.raised)
            .background(theme.colors.raised)
            .clipShape(shape)
            .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
    }
}

/// The tinted square that leads a list row.
struct MbIconTile: View {
    let icon: String
    var danger = false
    @Environment(\.mbTheme) private var theme
    @ScaledMetric(relativeTo: .body) private var side: CGFloat = 42

    var body: some View {
        MbIconImage(name: icon, size: Tokens.Size.iconLg, color: danger ? theme.colors.absent : theme.colors.mainText)
            .frame(width: side, height: side)
            .background(danger ? theme.colors.absent.opacity(0.12) : theme.colors.mainTint, in: RoundedRectangle(cornerRadius: theme.radius.control))
            .accessibilityHidden(true)
    }
}

/// A chevron that points to the end of the line in either direction.
/// `chevron-right` is marked `language-direction: left-to-right` in Icons.xcassets, so SwiftUI
/// mirrors it in RTL; choosing `chevron-left` here as well flipped it twice (constitution, RTL).
struct MbChevron: View {
    @Environment(\.mbTheme) private var theme

    var body: some View {
        MbIconImage(name: "chevron-right", size: 18, color: theme.colors.fg2)
    }
}

// MARK: - 22 List row

/// A list row's own press feedback: `surface` while pressed.
private struct MbRowPressStyle: ButtonStyle {
    var pressedFill: Color
    var active: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed && active ? pressedFill : .clear)
            .contentShape(Rectangle())
    }
}

/// A named VoiceOver action on a row.
struct MbRowAction: Identifiable {
    let name: String
    let run: () -> Void
    var id: String { name }
}

/// #22 List row · سطر قائمة. 56 points for one line, 72 for two; a divider inset from the start. A row
/// with `onTap` is one target; a `trailingIsAction` trailing view (a switch, a quiet action) is a
/// separate target of its own.
struct MbListRow<Leading: View, Trailing: View>: View {
    let primary: String
    var secondary: String?
    var selected = false
    var enabled = true
    var showDivider = true
    var danger = false
    var trailingIsAction = false
    var onTap: (() -> Void)?
    /// 046 list row: 72 points or more, two lines at most for the name and for the text under it (009 FR-040).
    var dataRow = false
    var onLongPress: (() -> Void)?
    var actions: [MbRowAction] = []
    /// Third element under `secondary`, for what does not fit beside the text at large sizes.
    var below: AnyView?
    let leading: Leading
    let trailing: Trailing

    @Environment(\.mbTheme) private var theme
    @Environment(\.mbSurfaceFill) private var surfaceFill
    @Environment(\.mbRowWraps) private var wraps
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var oneLine: CGFloat = 56
    @ScaledMetric(relativeTo: .body) private var twoLines: CGFloat = 72

    init(
        primary: String, secondary: String? = nil, selected: Bool = false, enabled: Bool = true,
        showDivider: Bool = true, danger: Bool = false, trailingIsAction: Bool = false, onTap: (() -> Void)? = nil,
        dataRow: Bool = false, onLongPress: (() -> Void)? = nil, actions: [MbRowAction] = [], below: AnyView? = nil,
        @ViewBuilder leading: () -> Leading, @ViewBuilder trailing: () -> Trailing
    ) {
        self.dataRow = dataRow
        self.onLongPress = onLongPress
        self.actions = actions
        self.below = below
        self.primary = primary
        self.secondary = secondary
        self.selected = selected
        self.enabled = enabled
        self.showDivider = showDivider
        self.danger = danger
        self.trailingIsAction = trailingIsAction
        self.onTap = onTap
        self.leading = leading()
        self.trailing = trailing()
    }

    private var hasSecondary: Bool { !(secondary ?? "").isEmpty }
    private var colors: MbColors { theme.colors }

    var body: some View {
        VStack(spacing: 0) {
            row
                .background(selected ? colors.mainTint : surfaceFill ?? colors.bg)
            if showDivider { MbHairline(inset: Tokens.Space.s4) }
        }
    }

    @ViewBuilder private var row: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let onTap, trailingIsAction {
                HStack(spacing: Tokens.Space.s3) {
                    tappable(onTap) { content(includeTrailing: false) }
                    trailing.padding(.trailing, Tokens.Space.s4)
                }
            } else if let onTap {
                tappable(onTap) { content(includeTrailing: true) }
            } else {
                content(includeTrailing: true)
                    .accessibilityElement(children: .combine)
                    .accessibilityAddTraits(selected ? .isSelected : [])
            }
            if let below {
                below
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.bottom, dataRow ? Tokens.Space.s3 : Tokens.Space.s2)
            }
        }
    }

    @ViewBuilder private func tappable<Label: View>(
        _ action: @escaping () -> Void, @ViewBuilder label: () -> Label
    ) -> some View {
        if dataRow {
            // Press feedback without firing on long-press release.
            MbDataRowPressSurface(pressedFill: colors.surface, active: enabled, action: action, onLongPress: onLongPress, label: label())
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
                .accessibilityAction(.default, action)
                .accessibilityActions { ForEach(actions) { item in Button(item.name) { item.run() } } }
        } else {
            plainTappable(action, label: label)
        }
    }

    private func plainTappable<Label: View>(_ action: @escaping () -> Void, @ViewBuilder label: () -> Label) -> some View {
        Button(action: action) {
            label().accessibilityElement(children: .combine)
        }
        .buttonStyle(MbRowPressStyle(pressedFill: colors.surface, active: enabled))
        .disabled(!enabled)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private var title: some View {
        Text(verbatim: primary)
            .mbText(theme.type.bodyStrong)
            .foregroundStyle(!enabled ? colors.stone : danger ? colors.absent : colors.fg)
    }

    private func content(includeTrailing: Bool) -> some View {
        HStack(spacing: Tokens.Space.s3) {
            leading
            VStack(alignment: .leading, spacing: 2) {
                if dataRow { title.lineLimit(typeSize.isAccessibilitySize ? nil : 2) } else { title.mbLineLimit(2) }
                if let secondary, hasSecondary {
                    Text(verbatim: secondary)
                        .mbText(theme.type.small)
                        .foregroundStyle(enabled ? colors.fg2 : colors.stone)
                        .lineLimit(wraps || typeSize.isAccessibilitySize ? nil : 2)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
            if includeTrailing { trailing }
        }
        .padding(.leading, Tokens.Space.s4)
        .padding(.trailing, includeTrailing ? Tokens.Space.s4 : 0)
        .padding(.top, dataRow ? Tokens.Space.s2 : Tokens.Space.s3)
        .padding(.bottom, below != nil ? Tokens.Space.s2 : (dataRow ? Tokens.Space.s2 : Tokens.Space.s3))
        .frame(minHeight: below != nil ? 48 : (dataRow ? twoLines - (showDivider ? Tokens.Size.hair : 0) : (hasSecondary ? twoLines : oneLine)))
    }
}

/// Gives `dataRow` a subtle press highlight while separating tap from long-press.
private struct MbDataRowPressSurface<Label: View>: View {
    let pressedFill: Color
    let active: Bool
    let action: () -> Void
    let onLongPress: (() -> Void)?
    let label: Label
    @State private var pressing = false

    var body: some View {
        label
            .background(pressing && active ? pressedFill : .clear)
            .contentShape(Rectangle())
            .onTapGesture { if active { action() } }
            .onLongPressGesture(minimumDuration: 0.45, pressing: { pressing = $0 }) {
                if active { onLongPress?() }
            }
    }
}

extension MbListRow where Leading == EmptyView, Trailing == EmptyView {
    init(
        primary: String, secondary: String? = nil, selected: Bool = false, enabled: Bool = true,
        showDivider: Bool = true, onTap: (() -> Void)? = nil
    ) {
        self.init(
            primary: primary, secondary: secondary, selected: selected, enabled: enabled, showDivider: showDivider,
            onTap: onTap, leading: { EmptyView() }, trailing: { EmptyView() }
        )
    }
}

extension MbListRow where Leading == EmptyView {
    init(
        primary: String, secondary: String? = nil, selected: Bool = false, enabled: Bool = true,
        showDivider: Bool = true, trailingIsAction: Bool = false, onTap: (() -> Void)? = nil,
        @ViewBuilder trailing: () -> Trailing
    ) {
        self.init(
            primary: primary, secondary: secondary, selected: selected, enabled: enabled, showDivider: showDivider,
            trailingIsAction: trailingIsAction, onTap: onTap, leading: { EmptyView() }, trailing: trailing
        )
    }
}

extension MbListRow where Trailing == EmptyView {
    init(
        primary: String, secondary: String? = nil, selected: Bool = false, enabled: Bool = true,
        showDivider: Bool = true, onTap: (() -> Void)? = nil, @ViewBuilder leading: () -> Leading
    ) {
        self.init(
            primary: primary, secondary: secondary, selected: selected, enabled: enabled, showDivider: showDivider,
            onTap: onTap, leading: leading, trailing: { EmptyView() }
        )
    }
}

// MARK: - 23 Section header

/// #23 Section header · عنوان قسم. A caption with an optional count and a quiet action at the end.
struct MbSectionHeader: View {
    let text: String
    var count: String?
    var actionLabel: String?
    var onAction: (() -> Void)?

    @Environment(\.mbTheme) private var theme

    init(text: String, count: String? = nil, actionLabel: String? = nil, onAction: (() -> Void)? = nil) {
        self.text = text
        self.count = count
        self.actionLabel = actionLabel
        self.onAction = onAction
    }

    /// "الأفواج اليوم · 12".
    var title: String {
        (count ?? "").isEmpty ? text : "\(text) · \(count ?? "")"
    }

    var body: some View {
        HStack {
            Text(verbatim: title)
                .mbText(theme.type.heading)
                .foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: Tokens.Space.s2)
            if let actionLabel, !actionLabel.isEmpty, let onAction {
                MbButton(actionLabel, variant: .quiet, action: onAction)
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
    }
}

// MARK: - 24 Status chip

enum MbStatusKind: Sendable, CaseIterable {
    case present, absent, late, excused, unmarked, neutral

    /// The chip of an attendance mark; nil (not yet marked) is the unmarked chip.
    init(mark: MbAttendanceMark?) {
        switch mark {
        case .present: self = .present
        case .absent: self = .absent
        case .late: self = .late
        case .excused: self = .excused
        case nil: self = .unmarked
        }
    }

    /// The shape drawn beside the word, so colour is never the only signal (012 FR-031, FR-036).
    var iconName: String {
        switch self {
        case .present: "check"
        case .absent: "x"
        case .late: "clock"
        case .excused: "circle-minus"
        case .unmarked: "circle-dashed"
        case .neutral: "info"
        }
    }

    func color(in colors: MbColors) -> Color {
        switch self {
        case .present: colors.present
        case .absent: colors.absent
        case .late: colors.late
        case .excused: colors.excused
        case .unmarked: colors.unmarked
        case .neutral: colors.fg2
        }
    }

    /// Stone and the neutral grey are boundary colours, too light for text: the word uses `fg2`.
    func textColor(in colors: MbColors) -> Color {
        self == .unmarked || self == .neutral ? colors.fg2 : color(in: colors)
    }
}

/// #24 Status chip · وسم الحالة. A tinted pill with its shape and its word; VoiceOver reads the word.
struct MbStatusChip: View {
    let kind: MbStatusKind
    let label: String
    /// Off for a plain tag (a count, "now"), whose words alone carry the meaning.
    var showsIcon = true
    /// A mark of its own when `kind` only gives the colour (061 «عند المعلّم»).
    var icon: String?

    @Environment(\.mbTheme) private var theme

    /// Status tint strength behind a chip's icon and word.
    private static let tint = 0.12

    var body: some View {
        let colors = theme.colors
        let color = kind.color(in: colors)
        HStack(spacing: 5) {
            if showsIcon { MbIconImage(name: icon ?? kind.iconName, size: 15, color: color) }
            Text(verbatim: label)
                .mbText(theme.type.small).fontWeight(.semibold)
                .foregroundStyle(kind.textColor(in: colors))
                .mbLineLimit(1)
        }
        .padding(.leading, showsIcon ? 8 : 9)
        .padding(.trailing, 9)
        .padding(.vertical, 3)
        .frame(minHeight: 28)
        .background {
            ZStack {
                RoundedRectangle(cornerRadius: theme.radius.control).fill(colors.raised)
                RoundedRectangle(cornerRadius: theme.radius.control).fill(color.opacity(Self.tint))
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label)
    }
}

// MARK: - 25 Count badge

/// #25 Count badge · عدّاد. A `main` pill with "99+" above 99, or an 8-point `second_ui` dot without a
/// count. Announced with its parent ("الرسائل، 3 غير مقروءة"), so the dot says nothing by itself.
struct MbBadge: View {
    var count: Int?

    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits
    @Environment(\.l10n) private var l10n

    init(count: Int? = nil) {
        self.count = count
    }

    /// The text in the pill.
    static func text(count: Int) -> String {
        count > 99 ? "99+" : String(count)
    }

    var body: some View {
        if let count {
            Text(verbatim: digits.format(Self.text(count: count)))
                .mbText(theme.type.caption)
                .monospacedDigit()
                .foregroundStyle(theme.colors.onMain)
                .padding(.horizontal, 5)
                .padding(.vertical, 1)
                .frame(minWidth: 18, minHeight: 18)
                .background(theme.colors.main, in: Capsule())
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(l10n.t("android-unread-count", count))
        } else {
            Circle()
                .fill(theme.colors.secondUi)
                .frame(width: 8, height: 8)
                .accessibilityHidden(true)
        }
    }
}

// MARK: - 26 Person avatar

/// #26 Person avatar · صورة الشخص. The initial in `fg2` on `surface`; no photos in the pilot.
struct MbAvatar: View {
    let name: String
    var size: CGFloat = 40

    @Environment(\.mbTheme) private var theme

    init(name: String, size: CGFloat = 40) {
        self.name = name
        self.size = size
    }

    /// The first letter of the name, or "؟" without one.
    var initial: String {
        name.trimmingCharacters(in: .whitespacesAndNewlines).first.map(String.init) ?? "؟"
    }

    var body: some View {
        Text(verbatim: initial)
            .mbText(theme.type.bodyStrong)
            .foregroundStyle(theme.colors.fg2)
            .frame(width: size, height: size)
            .background(theme.colors.surface, in: Circle())
            .overlay(Circle().strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
            .accessibilityHidden(true)
    }
}

// MARK: - 30 Details list

struct MbDetailRow: Identifiable, Equatable, Sendable {
    var label: String
    var value: String
    /// An ID, phone or email: read left to right even inside Arabic text.
    var ltrValue = false
    var id: String { label }
}

/// #30 Details list · بيانات. Label above value, a hairline between rows.
struct MbDetails: View {
    let rows: [MbDetailRow]

    @Environment(\.mbTheme) private var theme

    init(rows: [MbDetailRow]) {
        self.rows = rows
    }

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: row.label)
                        .mbText(theme.type.small)
                        .foregroundStyle(theme.colors.fg2)
                    Text(verbatim: row.ltrValue ? mbLTRIsolate(row.value) : row.value)
                        .mbText(theme.type.body)
                        .monospacedDigit()
                        .foregroundStyle(theme.colors.fg)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.vertical, Tokens.Space.s2)
                .accessibilityElement(children: .combine)
                if index < rows.count - 1 { MbHairline() }
            }
        }
    }
}

// MARK: - 31 Data table

enum MbSortDirection: Sendable {
    case none, ascending, descending
}

struct MbTableColumn: Identifiable, Equatable, Sendable {
    var key: String
    var label: String
    var width: CGFloat = 140
    var numeric = false
    var sortable = false
    var id: String { key }
}

/// #31 Data table · جدول, read only: a header and 48-point rows that scroll sideways inside their
/// frame. On a phone use `MbDataTable`, which draws the same data as list rows (FR-028).
struct MbTable: View {
    let columns: [MbTableColumn]
    let rows: [[String]]
    var sortColumn: String?
    var sortDirection: MbSortDirection = .none
    var onSort: ((String) -> Void)?
    var loading = false
    let emptyText: String

    @Environment(\.mbTheme) private var theme

    init(
        columns: [MbTableColumn], rows: [[String]], emptyText: String, sortColumn: String? = nil,
        sortDirection: MbSortDirection = .none, onSort: ((String) -> Void)? = nil, loading: Bool = false
    ) {
        self.columns = columns
        self.rows = rows
        self.emptyText = emptyText
        self.sortColumn = sortColumn
        self.sortDirection = sortDirection
        self.onSort = onSort
        self.loading = loading
    }

    var body: some View {
        if loading {
            MbSkeleton(rows: 4)
        } else if rows.isEmpty {
            MbEmptyState(text: emptyText)
        } else {
            let shape = RoundedRectangle(cornerRadius: theme.radius.card)
            ScrollView(.horizontal, showsIndicators: false) {
                VStack(spacing: 0) {
                    header
                    ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                        MbHairline()
                        bodyRow(row)
                    }
                }
            }
            .background(theme.colors.raised, in: shape)
            .clipShape(shape)
            .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
        }
    }

    private func sortIcon(for column: MbTableColumn) -> String {
        guard sortColumn == column.key else { return "arrow-up-down" }
        switch sortDirection {
        case .none: return "arrow-up-down"
        case .ascending: return "arrow-up"
        case .descending: return "arrow-down"
        }
    }

    private var header: some View {
        HStack(spacing: 0) {
            ForEach(columns) { column in
                let sorted = sortColumn == column.key && sortDirection != .none
                let cell = HStack(spacing: 4) {
                    Text(verbatim: column.label)
                        .mbText(theme.type.caption)
                        .foregroundStyle(sorted ? theme.colors.fg : theme.colors.fg2)
                    if column.sortable {
                        MbIconImage(name: sortIcon(for: column), size: 14, color: sorted ? theme.colors.fg : theme.colors.stone)
                    }
                }
                .padding(.horizontal, Tokens.Space.s2)
                .padding(.vertical, Tokens.Space.s1)
                .frame(width: column.width, alignment: column.numeric ? .trailing : .leading)
                .frame(minHeight: 44)
                if column.sortable, let onSort {
                    Button { onSort(column.key) } label: { cell }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(sorted ? .isSelected : [])
                } else {
                    cell.accessibilityAddTraits(.isHeader)
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s3)
    }

    private func bodyRow(_ row: [String]) -> some View {
        HStack(spacing: 0) {
            ForEach(Array(columns.enumerated()), id: \.offset) { index, column in
                Text(verbatim: index < row.count ? row[index] : "")
                    .mbText(theme.type.body)
                    .monospacedDigit()
                    .foregroundStyle(theme.colors.fg)
                    .multilineTextAlignment(column.numeric ? .trailing : .leading)
                    .padding(.horizontal, Tokens.Space.s2)
                    .frame(width: column.width, alignment: column.numeric ? .trailing : .leading)
            }
        }
        .padding(.horizontal, Tokens.Space.s3)
        .padding(.vertical, Tokens.Space.s2)
        .frame(minHeight: 48)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(MbDataTable.summary(columns: columns, row: row, includeFirst: true))
    }
}

/// #31 on a phone: the same data as list rows. The first column is the row's title; the other
/// columns follow as "label: value" on the second line (at most two lines, as every list row).
struct MbDataTable: View {
    let columns: [MbTableColumn]
    let rows: [[String]]
    var loading = false
    let emptyText: String

    init(columns: [MbTableColumn], rows: [[String]], emptyText: String, loading: Bool = false) {
        self.columns = columns
        self.rows = rows
        self.emptyText = emptyText
        self.loading = loading
    }

    /// "label: value · label: value" for the columns after the first (all of them when
    /// `includeFirst`); blank cells are left out.
    static func summary(columns: [MbTableColumn], row: [String], includeFirst: Bool = false) -> String {
        columns.enumerated()
            .filter { includeFirst || $0.offset > 0 }
            .compactMap { index, column -> String? in
                let cell = index < row.count ? row[index] : ""
                return cell.isEmpty ? nil : "\(column.label): \(cell)"
            }
            .joined(separator: " · ")
    }

    var body: some View {
        if loading {
            MbSkeleton(rows: 4)
        } else if rows.isEmpty {
            MbEmptyState(text: emptyText)
        } else {
            VStack(spacing: 0) {
                ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                    let secondary = Self.summary(columns: columns, row: row)
                    MbListRow(primary: row.first ?? "", secondary: secondary.isEmpty ? nil : secondary)
                }
            }
        }
    }
}

/// An amber row: what is waiting, and the way to it (028 M02; Android `MbNotice`).
struct MbNoticeRow: View {
    let icon: String
    let title: String
    var detail: String?
    let action: String
    let onTap: () -> Void

    @Environment(\.mbTheme) private var theme

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        Button(action: onTap) {
            HStack(spacing: Tokens.Space.s3) {
                MbIconImage(name: icon, size: 22, color: theme.colors.late)
                VStack(alignment: .leading, spacing: 0) {
                    Text(verbatim: title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    if let detail { Text(verbatim: detail).mbText(theme.type.small).foregroundStyle(theme.colors.fg2) }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                Text(verbatim: action).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.late)
                MbChevron()
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, Tokens.Space.s3)
            .frame(maxWidth: .infinity, minHeight: 64)
            .background(theme.colors.late.opacity(0.12), in: shape)
            .background(theme.colors.raised, in: shape)
            .overlay(shape.stroke(theme.colors.late.opacity(0.3)))
            .contentShape(shape)
        }
        .buttonStyle(.plain)
    }
}
