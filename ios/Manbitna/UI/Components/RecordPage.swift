import SwiftUI

// Port of Android `ui/components/RecordPage.kt` (048 FR-001–FR-003).

private struct RecordBandTop: PreferenceKey {
    static let defaultValue = CGFloat.infinity
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = min(value, nextValue()) }
}

private struct RecordTabsTop: PreferenceKey {
    static let defaultValue = CGFloat.infinity
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = min(value, nextValue()) }
}

/// A person's record: the green header band with the portrait between back and the record's actions, then the
/// tabs and the content, all one scroll. Once the band has gone, a green bar with the name, back and the same
/// actions (and the tabs) takes its place. It hides the navigation bar and draws its own back.
struct MbRecordPage<Actions: View, Portrait: View, Header: View, Tabs: View, Content: View>: View {
    let title: String
    var onBack: (() -> Void)?
    @ViewBuilder var actions: () -> Actions
    @ViewBuilder var portrait: () -> Portrait
    /// Under the portrait row: name, status, facts and the main actions.
    @ViewBuilder var header: () -> Header
    @ViewBuilder var tabs: () -> Tabs
    @ViewBuilder var content: () -> Content

    @State private var collapsed = false
    /// The name in the page has slid under the bar, so the bar says it.
    @State private var named = false
    /// The tabs in the page have reached the bar, so the bar carries them: never both at once.
    @State private var tabsPinned = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    private static var space: String { "record" }
    /// The bar, with back, takes over as soon as back starts to leave: a short page cannot scroll much further.
    /// Its title waits until the name in the page has slid under it.
    private static var takeover: CGFloat { 24 }
    private static var nameGone: CGFloat { 64 }
    private static var barHeight: CGFloat { Tokens.Size.touchTarget + Tokens.Space.s2 * 2 }
    /// Back on one side and two actions at most on the other, so the portrait stays in the middle.
    private var side: CGFloat { Tokens.Size.touchTarget * 2 + Tokens.Space.s2 }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                MbHeaderBand(bottomPadding: Tokens.Space.s4, stretches: true) {
                    HStack(alignment: .top, spacing: 0) {
                        HStack(spacing: 0) { back }.frame(width: side, alignment: .leading)
                        portrait().frame(maxWidth: .infinity).padding(.top, Tokens.Space.s3)
                        HStack(spacing: Tokens.Space.s2) { actions() }.frame(width: side, alignment: .trailing)
                    }
                    header()
                }
                .background {
                    // How far the band has scrolled.
                    GeometryReader { proxy in
                        Color.clear.preference(key: RecordBandTop.self, value: proxy.frame(in: .named(Self.space)).minY)
                    }
                }
                tabs()
                    .background {
                        GeometryReader { proxy in
                            Color.clear.preference(key: RecordTabsTop.self, value: proxy.frame(in: .named(Self.space)).minY)
                        }
                    }
                content()
            }
        }
        .coordinateSpace(name: Self.space)
        .onPreferenceChange(RecordBandTop.self) { top in
            let gone = top < -Self.takeover
            if gone != collapsed { collapsed = gone }
            let unnamed = top < -Self.nameGone
            if unnamed != named { named = unnamed }
        }
        .onPreferenceChange(RecordTabsTop.self) { top in
            let reached = top <= Self.barHeight
            if reached != tabsPinned { tabsPinned = reached }
        }
        .background(theme.colors.bg)
        .overlay(alignment: .top) {
            if collapsed {
                VStack(spacing: 0) {
                    MbHeaderBand(bottomPadding: Tokens.Space.s2) {
                        HStack(spacing: Tokens.Space.s2) {
                            back
                            Text(verbatim: title).mbText(theme.type.heading).foregroundStyle(theme.colors.onMain)
                                .lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                                .opacity(named ? 1 : 0).accessibilityHidden(!named)
                            actions()
                        }
                    }
                    if tabsPinned { tabs().background(theme.colors.bg) }
                }
            } else {
                MbStatusBarBand()
            }
        }
        .toolbar(.hidden, for: .navigationBar)
    }

    @ViewBuilder private var back: some View {
        if let onBack { MbBandButton(icon: "arrow-left", label: l10n.t("action-back"), action: onBack) }
    }
}

/// The record's name, centred under the portrait.
struct MbRecordName: View {
    let name: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: name).mbText(theme.type.title).foregroundStyle(theme.colors.onMain)
            .multilineTextAlignment(.center).frame(maxWidth: .infinity)
            .accessibilityAddTraits(.isHeader)
    }
}

/// A word on the band: a pupil's status, a teacher's type.
struct MbRecordPill: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text).mbText(theme.type.small).foregroundStyle(theme.colors.onMain)
            .padding(.horizontal, 12).padding(.vertical, 3)
            .background(theme.colors.onMain.opacity(0.16), in: Capsule())
    }
}

/// One of the record's main actions: a square on the band with its word under the icon.
struct MbRecordAction: View {
    let icon: String
    let label: String
    let action: () -> Void
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Button(action: action) {
            VStack(spacing: Tokens.Space.s1) {
                MbIconImage(name: icon, size: 22, color: theme.colors.onMain)
                Text(verbatim: label).mbText(theme.type.caption).multilineTextAlignment(.center).lineLimit(2)
            }
            .foregroundStyle(theme.colors.onMain)
            .padding(.horizontal, Tokens.Space.s1).padding(.vertical, Tokens.Space.s2)
            .frame(maxWidth: .infinity, minHeight: 72, maxHeight: .infinity)
            .background(theme.colors.onMain.opacity(0.12), in: RoundedRectangle(cornerRadius: theme.radius.control))
            .contentShape(RoundedRectangle(cornerRadius: theme.radius.control))
        }
        .buttonStyle(.plain)
    }
}

/// The facts of a record in one card: the short ones two by two, a long one on its own line (DESIGN.md "Phone screens").
struct MbFacts: View {
    let facts: [(String, String)]
    var long: [(String, String)] = []

    @Environment(\.mbTheme) private var theme

    var body: some View {
        if !facts.isEmpty || !long.isEmpty {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Grid(alignment: .topLeading, horizontalSpacing: Tokens.Space.s3, verticalSpacing: Tokens.Space.s3) {
                    ForEach(Array(stride(from: 0, to: facts.count, by: 2)), id: \.self) { i in
                        GridRow {
                            fact(facts[i])
                            if i + 1 < facts.count { fact(facts[i + 1]) }
                        }
                    }
                }
                ForEach(Array(long.enumerated()), id: \.offset) { fact($1) }
            }
            .padding(Tokens.Space.s4)
            .mbCard()
        }
    }

    private func fact(_ fact: (String, String)) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: fact.0).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Text(verbatim: fact.1).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
