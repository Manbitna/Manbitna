import SwiftUI

/// The signed-in person's account (P11; port of Android `AccountScreen`, 015 FR-016, FR-017): the email,
/// language and appearance, this device's session, sign out, and sign out of every device behind a
/// confirmation that is part of the app (no native dialog needed).
///
/// The school lists no other sessions to the apps, so the list holds the one this phone knows, marked as
/// this device; the others are on the account page of the web app.
struct AccountView: View {
    let model: AppModel

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @State private var confirmingSignOutAll = false
    @State private var saved = false
    @State private var signingOut = false

    var body: some View {
        let colors = theme.colors
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    Text(verbatim: l10n.t("account-title"))
                        .mbText(theme.type.display).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    if let email = model.account?.email {
                        Text(verbatim: email)
                            .mbText(theme.type.body).foregroundStyle(colors.fg2)
                            .environment(\.layoutDirection, .leftToRight)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                preferences
                sessions
                signOutSection
            }
            .padding(Tokens.Space.s4)
        }
        .background(colors.bg)
        .mbDialog(
            isPresented: $confirmingSignOutAll, title: l10n.t("action-sign-out-all"),
            message: l10n.t("account-sign-out-all-confirm"), confirmLabel: l10n.t("action-confirm"),
            destructive: true
        ) { run { await model.signOut(everywhere: true) } }
    }

    // MARK: - Preferences

    private var preferences: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: l10n.t("account-preferences-title"))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            MbRadioGroup(
                legend: l10n.t("account-language"),
                options: [
                    MbOption(id: "", label: l10n.t("language-default")),
                    MbOption(id: "ar", label: l10n.t("language-ar")),
                    MbOption(id: "fr", label: l10n.t("language-fr")),
                    MbOption(id: "en", label: l10n.t("language-en")),
                ],
                selectedId: model.account?.preferredLanguage?.rawValue ?? "",
                enabled: !model.savingPreferences, onSelect: { id in
                    let change: LanguageChange = AppLanguage(rawValue: id).map { .set($0) } ?? .schoolDefault
                    save(language: change)
                }
            )
            AppearanceView(current: model.appearance, enabled: !model.savingPreferences) { save(appearance: $0) }
            if let failure = model.preferencesFailure {
                MbBanner(kind: .error, text: failure.userMessage(l10n))
            } else if saved {
                MbBanner(kind: .success, text: l10n.t("account-preferences-saved"))
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
    }

    private func save(language: LanguageChange = .unchanged, appearance: MbAppearance? = nil) {
        saved = false
        Task {
            saved = await model.updatePreferences(language: language, appearance: appearance)
        }
    }

    // MARK: - Sessions

    private var sessions: some View {
        let colors = theme.colors
        return VStack(alignment: .leading, spacing: 0) {
            Text(verbatim: l10n.t("account-sessions-title"))
                .mbText(theme.type.heading).foregroundStyle(colors.fg)
                .accessibilityAddTraits(.isHeader)
                .padding(.horizontal, Tokens.Space.s4).padding(.top, Tokens.Space.s4)
            Text(verbatim: l10n.t("account-sessions-count", 1))
                .mbText(theme.type.small).foregroundStyle(colors.fg2)
                .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s2)
            MbListRow(
                primary: AppModel.deviceLabel, secondary: l10n.t("account-session-client-ios"), showDivider: false,
                leading: { MbIconImage(name: "phone", color: colors.fg2) },
                trailing: { MbStatusChip(kind: .present, label: l10n.t("account-session-current")) }
            )
            .accessibilityElement(children: .combine)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
    }

    // MARK: - Sign out

    private var signOutSection: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if model.signOutEverywhereUnconfirmed {
                MbBanner(kind: .error, text: l10n.t("offline-signout-all-unconfirmed"))
            }
            MbButton(l10n.t("action-sign-out"), variant: .secondary, size: .wide, loading: signingOut) {
                run { await model.signOut(everywhere: false) }
            }
            MbButton(l10n.t("action-sign-out-all"), variant: .dangerFill, size: .wide, enabled: !signingOut) {
                confirmingSignOutAll = true
            }
        }
    }

    private func run(_ work: @escaping @MainActor () async -> Void) {
        signingOut = true
        Task {
            await work()
            signingOut = false
        }
    }
}
