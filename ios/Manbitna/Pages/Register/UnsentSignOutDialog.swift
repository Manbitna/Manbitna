import SwiftUI

/// Over the whole app while a sign-out waits for the person to decide about unsent registers
/// (004 R4, feature 017 research R4): names each register, offers to send them first or delete them.
struct UnsentSignOutOverlay: View {
    let offline: OfflineWork

    var body: some View {
        if let prompt = offline.signOutPrompt {
            UnsentSignOutDialog(
                prompt: prompt,
                onSend: { Task { await offline.sendBeforeSignOut() } },
                onDiscard: { Task { await offline.discardAndSignOut() } },
                onCancel: { offline.cancelSignOut() }
            )
            .transition(.opacity)
        }
    }
}

struct UnsentSignOutDialog: View {
    let prompt: OfflineWork.SignOutPrompt
    let onSend: () -> Void
    let onDiscard: () -> Void
    let onCancel: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        let marks = prompt.work.reduce(0) { $0 + $1.marks }
        ZStack {
            colors.scrim.ignoresSafeArea().onTapGesture(perform: onCancel).accessibilityHidden(true)
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    Text(verbatim: l10n.t("offline-signout-title"))
                        .mbText(theme.type.title).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    Text(verbatim: l10n.t("offline-signout-body", marks, isolate(digits.format(marks))))
                        .mbText(theme.type.body).foregroundStyle(colors.fg)
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        ForEach(Array(prompt.work.enumerated()), id: \.offset) { _, item in
                            Text(verbatim: "• \(label(of: item))")
                                .mbText(theme.type.small).foregroundStyle(colors.fg)
                        }
                    }
                    .accessibilityElement(children: .combine)
                    if prompt.stillUnsent {
                        MbBanner(kind: .warning, text: l10n.t("sync-failed"))
                    }
                    VStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("action-send"), icon: "send", size: .wide, loading: prompt.sending, action: onSend)
                        MbButton(l10n.t("offline-signout-confirm"), variant: .dangerFill, size: .wide, enabled: !prompt.sending, action: onDiscard)
                        MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide, enabled: !prompt.sending, action: onCancel)
                    }
                }
                .padding(Tokens.Space.s5)
                .frame(maxWidth: 440)
                .background(colors.raised, in: shape)
                .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                .padding(Tokens.Space.s4)
                .frame(maxWidth: .infinity)
            }
            .scrollBounceBehavior(.basedOnSize)
            .accessibilityAddTraits(.isModal)
            .accessibilityAction(.escape, onCancel)
        }
    }

    /// "الصف 3 أ · الخميس 3 ديسمبر": the register by its group and day; no pupil is named.
    private func label(of item: UnsentWork) -> String {
        let language = l10n.language.rawValue
        let day = LocalDate(iso: item.sessionDate).map { formatDayDate($0, language: language, monthNames: nil, digits: digits) }
        let name = item.groupLabel.isEmpty ? l10n.t("register-scope-session") : item.groupLabel
        return day.map { "\(name) · \($0)" } ?? name
    }
}
