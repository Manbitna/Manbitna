import SwiftUI

/// Sub-pages of حسابي (028 FR-032, M12), carried as the route's `relatedId` on `.Account`; same ids as Android.
enum AccountPage: String, CaseIterable {
    case details, language, appearance, notifications, devices

    /// Top-bar title; the menu itself is حسابي.
    var titleKey: String {
        switch self {
        case .details: "account-details"
        case .language: "account-language"
        case .appearance: "account-appearance"
        case .notifications: "inbox-alert-preferences"
        case .devices: "account-devices"
        }
    }
}

/// حسابي as a menu (028 FR-032, M12; port of Android `AccountScreen`): one card of rows, each opening its own
/// page, then sign out. The bar names the page, so there is no second heading and no form here.
struct AccountView: View {
    let model: AppModel
    let open: (AccountPage) -> Void
    /// 051 FR-006: a teacher's own record «بياناتي», under the person.
    var onOwnRecord: (() -> Void)?
    @State private var sessionsModel: AccountSessionsModel

    init(model: AppModel, onOwnRecord: (() -> Void)? = nil, open: @escaping (AccountPage) -> Void) {
        self.model = model
        self.open = open
        self.onOwnRecord = onOwnRecord
        _sessionsModel = State(
            initialValue: AccountSessionsModel(loader: LiveAccountSessions(api: model.api), thisDevice: AppModel.deviceLabel))
    }

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @State private var signingOut = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                VStack(spacing: 0) {
                    if let onOwnRecord {
                        MbListRow(
                            primary: l10n.t("android-own-staff-record"), onTap: onOwnRecord,
                            leading: { MbIconTile(icon: "user") }, trailing: { MbChevron() }
                        )
                    }
                    row(.details, icon: "user", secondary: model.account?.email)
                    row(.language, icon: "globe", secondary: languageName(model.account?.preferredLanguage))
                    row(.appearance, icon: "moon", secondary: appearanceName(model.appearance))
                    row(.notifications, icon: "bell", secondary: nil)
                    row(.devices, icon: "phone", secondary: sessionsModel.loaded
                        ? l10n.t("account-sessions-count", sessionsModel.sessions.count) : nil, last: true)
                }
                .mbCard()
                MbButton(l10n.t("action-sign-out"), variant: .secondary, size: .wide, loading: signingOut) {
                    signingOut = true
                    Task {
                        await model.signOut(everywhere: false)
                        signingOut = false
                    }
                }
                #if DEBUG && !DEMO
                TelemetryDebugRow()
                #endif
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .mbLoad(owner: sessionsModel) { await sessionsModel.load() }
    }

    private func row(_ page: AccountPage, icon: String, secondary: String?, last: Bool = false) -> some View {
        MbListRow(
            primary: l10n.t(page.titleKey), secondary: secondary, showDivider: !last,
            onTap: { open(page) },
            leading: { MbIconTile(icon: icon) }, trailing: { MbChevron() }
        )
        .accessibilityIdentifier("account.row.\(page.rawValue)")
    }

    private func languageName(_ language: AppLanguage?) -> String {
        language.map { l10n.t("language-\($0.rawValue)") } ?? l10n.t("language-default")
    }

    private func appearanceName(_ appearance: MbAppearance) -> String {
        l10n.t("appearance-\(appearance.rawValue)")
    }
}

/// بياناتي: the sign-in email, then the person's name and role in each school, read only (FR-032).
struct AccountDetailsView: View {
    let model: AppModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        let memberships = model.memberships
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let email = model.account?.email {
                    MbListRow(primary: l10n.t("account-email"), secondary: email, showDivider: false).mbCard()
                }
                if !memberships.isEmpty {
                    Text(verbatim: l10n.t("account-details-schools"))
                        .mbText(theme.type.heading).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    VStack(spacing: 0) {
                        ForEach(Array(memberships.enumerated()), id: \.element.id) { index, m in
                            MbListRow(
                                primary: m.personName,
                                secondary: "\(roleTitle(m.role, formOfAddress: m.formOfAddress, l10n)) · \(m.schoolName)",
                                showDivider: index < memberships.count - 1
                            )
                        }
                    }
                    .mbCard()
                }
                Text(verbatim: l10n.t("account-details-note"))
                    .mbText(theme.type.small).foregroundStyle(colors.fg2)
            }
            .padding(Tokens.Space.s4)
        }
        .background(colors.bg)
    }
}

/// اللغة or المظهر as one choice list that saves on tap (FR-032). The selection is what the account holds, so a
/// refused save keeps the previous choice; the outcome shows on this page.
struct AccountPreferenceView: View {
    let model: AppModel
    let page: AccountPage
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @State private var saved = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Group {
                    if page == .language {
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
                                save(language: AppLanguage(rawValue: id).map { .set($0) } ?? .schoolDefault)
                            }
                        )
                    } else {
                        AppearanceView(current: model.appearance, enabled: !model.savingPreferences) { save(appearance: $0) }
                    }
                }
                .padding(Tokens.Space.s4)
                .frame(maxWidth: .infinity, alignment: .leading)
                .mbCard()
                if let failure = model.preferencesFailure {
                    MbBanner(kind: .error, text: failure.userMessage(l10n))
                } else if saved {
                    MbBanner(kind: .success, text: l10n.t("account-preferences-saved"))
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
    }

    private func save(language: LanguageChange = .unchanged, appearance: MbAppearance? = nil) {
        saved = false
        Task { saved = await model.updatePreferences(language: language, appearance: appearance) }
    }
}

/// الأجهزة المتصلة: the account's live sessions (001 `GET /auth/sessions`, 015 FR-016), this device first, then
/// sign out of every device behind a confirmation that is part of the app (015 FR-017). When the school cannot
/// be reached the list holds the one session this phone knows, marked as this device.
struct AccountDevicesView: View {
    let model: AppModel
    @State private var sessionsModel: AccountSessionsModel

    init(model: AppModel) {
        self.model = model
        _sessionsModel = State(
            initialValue: AccountSessionsModel(loader: LiveAccountSessions(api: model.api), thisDevice: AppModel.deviceLabel))
    }

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @State private var confirmingSignOutAll = false
    @State private var signingOut = false

    var body: some View {
        let colors = theme.colors
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: l10n.t("account-sessions-count", sessionsModel.sessions.count))
                    .mbText(theme.type.small).foregroundStyle(colors.fg2)
                VStack(spacing: 0) {
                    ForEach(Array(sessionsModel.sessions.enumerated()), id: \.element.id) { index, session in
                        MbListRow(
                            primary: sessionLabel(session), secondary: detail(session),
                            showDivider: index < sessionsModel.sessions.count - 1,
                            leading: { MbIconTile(icon: "phone") },
                            trailing: {
                                if session.isCurrent {
                                    MbStatusChip(kind: .present, label: l10n.t("account-session-current"))
                                }
                            }
                        )
                        .accessibilityElement(children: .combine)
                    }
                }
                .mbCard()
                if model.signOutEverywhereUnconfirmed {
                    MbBanner(kind: .error, text: l10n.t("offline-signout-all-unconfirmed"))
                }
                MbButton(l10n.t("action-sign-out-all"), variant: .dangerFill, size: .wide, enabled: !signingOut) {
                    confirmingSignOutAll = true
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(colors.bg)
        .mbLoad(owner: sessionsModel) { await sessionsModel.load(); return sessionsModel.loaded }
        .mbDialog(
            isPresented: $confirmingSignOutAll, title: l10n.t("action-sign-out-all"),
            message: l10n.t("account-sign-out-all-confirm"), confirmLabel: l10n.t("action-confirm"),
            destructive: true
        ) {
            signingOut = true
            Task {
                await model.signOut(everywhere: true)
                signingOut = false
            }
        }
    }

    private func clientName(_ client: String) -> String {
        switch client {
        case "android": l10n.t("account-session-client-android")
        case "ios": l10n.t("account-session-client-ios")
        default: l10n.t("account-session-client-web")
        }
    }

    /// As the school's own account page (`web/account.rs` `session_view`): an app session is named by its app,
    /// whatever device label the school stored; a browser keeps its label unless it is the school's bare "web".
    private func sessionLabel(_ session: AccountSessionItem) -> String {
        guard session.client != "android", session.client != "ios",
              let label = session.deviceLabel?.trimmingCharacters(in: .whitespacesAndNewlines),
              !label.isEmpty, label != "web"
        else { return clientName(session.client) }
        return label
    }

    /// When it was last used (a date and time in the person's own time zone).
    private func detail(_ session: AccountSessionItem) -> String? {
        guard !session.lastSeenAt.isEmpty else { return nil }
        let moment = formatMoment(
            session.lastSeenAt, zone: TimeZone.current.identifier, language: l10n.language.rawValue, monthNames: nil)
        return "\(l10n.t("account-session-last-seen")): \(moment)"
    }
}
