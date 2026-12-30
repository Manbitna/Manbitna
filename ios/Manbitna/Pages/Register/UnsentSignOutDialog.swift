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
    @WrittenDates private var dates

    var body: some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        let differing = prompt.work.reduce(0) { $0 + $1.differing }
        // What can still be sent; a mark that differs from a register already sent cannot (004 FR-030).
        let marks = prompt.work.reduce(0) { $0 + $1.marks } - differing
        ZStack {
            colors.scrim.ignoresSafeArea().onTapGesture(perform: onCancel).accessibilityHidden(true)
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    Text(verbatim: l10n.t("offline-signout-title"))
                        .mbText(theme.type.title).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    if marks > 0 {
                        Text(verbatim: l10n.t("offline-signout-body", marks, isolate(digits.format(marks))))
                            .mbText(theme.type.body).foregroundStyle(colors.fg)
                    }
                    if differing > 0 {
                        Text(verbatim: l10n.t("offline-signout-differ")).mbText(theme.type.body).foregroundStyle(colors.fg)
                    }
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        ForEach(Array(prompt.work.enumerated()), id: \.offset) { _, item in
                            Text(verbatim: "• \(label(of: item))")
                                .mbText(theme.type.small).foregroundStyle(colors.fg)
                        }
                    }
                    .accessibilityElement(children: .combine)
                    if prompt.stillUnsent && marks > 0 {
                        MbBanner(kind: .warning, text: l10n.t("sync-failed"))
                    }
                    VStack(spacing: Tokens.Space.s2) {
                        if marks > 0 {
                            MbButtonRow {
                                MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide, enabled: !prompt.sending, action: onCancel)
                                MbButton(l10n.t("action-send"), icon: "send", size: .wide, loading: prompt.sending, action: onSend)
                            }
                            MbButton(l10n.t("offline-signout-confirm"), variant: .dangerFill, size: .wide, enabled: !prompt.sending, action: onDiscard)
                        } else {
                            MbButtonRow {
                                MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide, enabled: !prompt.sending, action: onCancel)
                                MbButton(l10n.t("offline-signout-confirm"), variant: .dangerFill, size: .wide, enabled: !prompt.sending, action: onDiscard)
                            }
                        }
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
            .accessibilityAction(.escape, onCancel)
        }
        .accessibilityAddTraits(.isModal)
    }

    /// "الصف 3 أ · الخميس 3 ديسمبر": the register by its group and day; no pupil is named.
    private func label(of item: UnsentWork) -> String {
        let name = item.groupLabel.isEmpty ? l10n.t("register-scope-session") : item.groupLabel
        return "\(name) · \(dates.day(item.sessionDate))"
    }
}
