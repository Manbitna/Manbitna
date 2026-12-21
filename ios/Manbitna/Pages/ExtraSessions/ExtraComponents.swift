import SwiftUI

/// A chip that can be chosen: the school tint when selected, never ink (039 web-routes "Founder UI rules").
struct ExtraChoiceChip: View {
    let label: String
    let selected: Bool
    var detail: String?
    let action: () -> Void

    @Environment(\.mbTheme) private var theme

    var body: some View {
        let colors = theme.colors
        Button(action: action) {
            VStack(alignment: .leading, spacing: 0) {
                Text(verbatim: label).mbText(theme.type.bodyStrong).foregroundStyle(selected ? colors.mainText : colors.fg)
                if let detail {
                    Text(verbatim: detail).mbText(theme.type.caption).foregroundStyle(colors.fg2)
                }
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, 6)
            .frame(minHeight: Tokens.Size.touchTarget)
            .background(selected ? colors.mainTint : colors.raised, in: Capsule())
            .overlay(Capsule().strokeBorder(selected ? colors.main : colors.line, lineWidth: selected ? 1.5 : Tokens.Size.hair))
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}

/// The availability check inside the form, under the room (FR-011 to FR-013): each finding as the school wrote
/// it (already redacted for a teacher), a block first, then warnings and notes; "no conflict" when there is none.
struct ExtraCheckBlock: View {
    let check: Extra.Check?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: l10n.t("extra-check-title")).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                .accessibilityAddTraits(.isHeader)
            if let check {
                if check.blocked {
                    Text(verbatim: l10n.t("extra-check-blocked")).mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(colors.absent)
                }
                let ordered = check.findings.sorted { Self.rank($0) < Self.rank($1) }
                if ordered.isEmpty {
                    line(icon: "circle-check", color: colors.present, text: l10n.t("extra-check-ok"))
                }
                ForEach(Array(ordered.enumerated()), id: \.offset) { _, finding in
                    line(
                        icon: finding.blocks ? "circle-x" : finding.severity == "warn" ? "triangle-alert" : "info",
                        color: finding.blocks ? colors.absent : finding.severity == "warn" ? colors.late : colors.fg2,
                        text: finding.text
                    )
                }
            }
        }
        .padding(Tokens.Space.s3)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(colors.surface, in: RoundedRectangle(cornerRadius: theme.radius.control))
        .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(check?.blocked == true ? colors.absent : colors.line, lineWidth: Tokens.Size.hair))
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("extra.check")
    }

    private static func rank(_ finding: Extra.Finding) -> Int {
        finding.blocks ? 0 : finding.severity == "warn" ? 1 : 2
    }

    private func line(icon: String, color: Color, text: String) -> some View {
        HStack(alignment: .top, spacing: Tokens.Space.s2) {
            MbIconImage(name: icon, size: 16, color: color).accessibilityHidden(true)
            Text(verbatim: text).mbText(theme.type.small).foregroundStyle(theme.colors.fg)
                .fixedSize(horizontal: false, vertical: true)
        }
        .accessibilityElement(children: .combine)
    }
}

/// The state word of a session in the direction's list (FR-019, FR-024).
enum ExtraState {
    static func key(_ session: Extra.Session) -> String {
        if session.cancelled { return "extra-state-cancelled" }
        if session.needsDecision == true { return "extra-state-needs-decision" }
        if session.status == "taught" { return "extra-state-taught" }
        if session.seen == false { return "extra-state-new" }
        if session.addedByRole == "office" { return "extra-state-office" }
        return "extra-state-scheduled"
    }

    static func kind(_ session: Extra.Session) -> MbStatusKind {
        if session.needsDecision == true { return .late }
        if session.cancelled { return .neutral }
        return session.seen == false ? .present : .neutral
    }
}

/// The Fluent id of a history event and of a channel: `notice_sent` reads `extra-event-notice-sent`.
enum ExtraHistoryWords {
    static func event(_ kind: String) -> String { "extra-event-" + kind.replacingOccurrences(of: "_", with: "-") }
    static func channel(_ channel: String) -> String { "extra-channel-" + channel.replacingOccurrences(of: "_", with: "-") }
    /// The words of a key; nil for a code the app has no words for, so a raw id never shows.
    static func text(_ key: String, _ l10n: L10n) -> String? {
        let text = l10n.t(key)
        return text == key ? nil : text
    }
}
