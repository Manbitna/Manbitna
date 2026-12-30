import SwiftUI

// Port of Android `ui/components/Family.kt` (012 FR-017, FR-023, US3): the guardian's child switcher
// and the week strip on the family home.

/// A child in the guardian's switcher.
struct MbChild: Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var detail: String?
}

/// Child switcher · اختيار الابن (012 FR-017, US3): the guardian's children in the header band, one tap
/// to switch; children are never navigation entries. With more than two children, or at large text,
/// they stack one under another so every name stays readable and tappable (015 FR-035).
struct MbChildSwitcher: View {
    let children: [MbChild]
    let selectedId: String?
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    init(children: [MbChild], selectedId: String?, onSelect: @escaping (String) -> Void) {
        self.children = children
        self.selectedId = selectedId
        self.onSelect = onSelect
    }

    /// Whether the chips stack: more than two children, or text at 130% or more.
    static func stacks(childCount: Int, typeSize: DynamicTypeSize) -> Bool {
        childCount > 2 || typeSize >= .xxLarge
    }

    var body: some View {
        let track = RoundedRectangle(cornerRadius: 17)
        Group {
            if Self.stacks(childCount: children.count, typeSize: typeSize) {
                VStack(spacing: 4) { chips }
            } else {
                HStack(spacing: 4) { chips }
            }
        }
        .padding(4)
        .frame(maxWidth: .infinity)
        .background(Color.black.opacity(0.28), in: track)
        .accessibilityElement(children: .contain)
    }

    @ViewBuilder private var chips: some View {
        ForEach(children) { child in
            chip(child, on: child.id == selectedId)
        }
    }

    private func chip(_ child: MbChild, on: Bool) -> some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: 13)
        return Button { onSelect(child.id) } label: {
            HStack(spacing: 10) {
                Text(verbatim: String(child.name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(1)))
                    .mbText(theme.type.bodyStrong)
                    .foregroundStyle(on ? colors.mainText : colors.onMain)
                    .frame(width: 36, height: 36)
                    .background(on ? colors.mainTint : colors.onMain.opacity(0.16), in: Circle())
                VStack(alignment: .leading, spacing: 0) {
                    Text(verbatim: child.name)
                        .mbText(theme.type.bodyStrong)
                        .foregroundStyle(on ? colors.fg : colors.onMain)
                        .mbLineLimit(3)
                    if let detail = child.detail {
                        Text(verbatim: detail)
                            .mbText(theme.type.caption)
                            .foregroundStyle(on ? colors.fg2 : colors.onMain.opacity(0.82))
                            .mbLineLimit(1)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .frame(maxWidth: .infinity, minHeight: 54)
            .background {
                // The shadow is the chip's own, not the text's (a shadow on the whole chip dims its text).
                shape.fill(on ? colors.raised : Color.clear)
                    .shadow(color: on ? .black.opacity(0.12) : .clear, radius: 2, y: 1)
            }
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(child.name)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
}

/// One school day in the week strip; `mark` nil with `word` set means "not published".
struct MbWeekDay: Identifiable, Equatable, Sendable {
    var label: String
    var mark: MbAttendanceMark?
    var word: String
    var isToday = false
    var id: String { label }
}

/// Week strip · الأسبوع (012 FR-023, US3 scenario 3): one cell per school day with the day's mark as
/// colour, shape and word.
struct MbWeekStrip: View {
    let days: [MbWeekDay]

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.dynamicTypeSize) private var typeSize

    init(days: [MbWeekDay]) {
        self.days = days
    }

    var body: some View {
        // The largest text needs more than a fifth of the width for a whole day name (009 FR-031).
        if typeSize.isAccessibilitySize {
            ScrollViewReader { proxy in
                ScrollView(.horizontal, showsIndicators: false) { cells }
                    .onAppear { proxy.scrollTo(days.first(where: \.isToday)?.id, anchor: .center) }
            }
        } else {
            cells
        }
    }

    private var cells: some View {
        HStack(spacing: 6) {
            ForEach(days) { day in
                cell(day)
            }
        }
    }

    private func cell(_ day: MbWeekDay) -> some View {
        let colors = theme.colors
        let tint = colors.markColor(day.mark)
        let shape = RoundedRectangle(cornerRadius: 12)
        let separator = l10n.language == .ar ? "، " : ", "
        return VStack(spacing: 4) {
            Text(verbatim: day.label)
                .mbText(theme.type.caption)
                .fontWeight(day.isToday ? .semibold : .medium)
                .foregroundStyle(day.isToday ? colors.mainText : colors.fg2)
                .mbLineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
            ZStack {
                Circle().fill(colors.raised)
                Circle().fill(tint.opacity(0.14))
                MbIconImage(name: MbAttendanceMark.icon(for: day.mark), size: 16, color: tint)
            }
            .frame(width: 30, height: 30)
            Text(verbatim: day.word)
                .mbText(theme.type.small).fontWeight(.semibold)
                .foregroundStyle(day.mark == nil ? colors.fg2 : tint)
                .mbLineLimit(1)
                .minimumScaleFactor(0.7)
                .padding(.horizontal, Tokens.Space.s1)
        }
        .padding(.vertical, 7)
        .frame(maxWidth: .infinity)
        .background(day.isToday ? colors.raised : colors.neutrals.sunken, in: shape)
        .overlay {
            if day.isToday { shape.strokeBorder(colors.main, lineWidth: 1.5) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(day.label)\(separator)\(day.word)")
    }
}
