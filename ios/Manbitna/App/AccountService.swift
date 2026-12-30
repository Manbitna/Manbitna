import Foundation
import OpenAPIRuntime
import Workspace001

/// One membership of the account as the chooser and the context switcher list it (001
/// `MembershipSummary`). Offline, the list is rebuilt from the verified contexts on the phone, which
/// hold no person name, so `personName` is then empty.
struct MembershipItem: Equatable, Identifiable, Sendable {
    var id: String
    var schoolId: String
    var schoolName: String
    var role: String
    var personName: String
    var paletteId: String
    /// `f` or `m` (012 FR-019); nil until set, which reads as the masculine form.
    var formOfAddress: String?
}

/// The signed-in account (001 `Me`). `email` is nil when the profile is rebuilt offline: the phone
/// keeps no email address.
struct AccountProfile: Equatable, Sendable {
    var accountId: String
    var email: String?
    var preferredLanguage: AppLanguage?
    var appearance: MbAppearance
    var memberships: [MembershipItem]
}

/// What the school just confirmed about one membership (001 `Context`).
struct ContextSnapshot: Equatable, Sendable {
    var membershipId: String
    var schoolId: String
    var role: String
    var permissions: [String]
    var personName: String
    /// `f` or `m` (012 FR-019); nil until set, then masculine wording.
    var formOfAddress: String?
    var school: VerifiedSchool
    /// 053: set when an operator is behind the session.
    var support: SupportInfo?
    var officeWebUrl: String?
}

/// What the support bar says.
struct SupportInfo: Equatable, Sendable {
    var accessId: String
    /// `read` or `act`.
    var level: String
    /// On the school's own clock.
    var openedAt: String
}

/// The reply of a sign-in or an invitation acceptance (001 `SessionResponse`). The `Session`
/// has no account id yet: `/me` supplies it.
struct SignInResult: Equatable, Sendable {
    var session: Session
    var memberships: [MembershipItem]
    var invitedMembershipId: String?
}

/// How a `PATCH /me` changes the language: left alone, back to the school's default (an explicit
/// JSON `null`), or one of the shipped languages.
enum LanguageChange: Equatable, Sendable {
    case unchanged
    case schoolDefault
    case set(AppLanguage)
}

/// The 001 calls the app's account lifecycle needs, in plain types. `LiveAccountService` talks to the
/// school; tests use a stub, so the lifecycle rules run without a network.
protocol AccountService: Sendable {
    func requestCode(email: String) async throws(APIError) -> Int
    func verifyCode(email: String, code: String, deviceLabel: String) async throws(APIError) -> SignInResult
    func acceptInvitation(token: String, deviceLabel: String) async throws(APIError) -> SignInResult
    func me() async throws(APIError) -> AccountProfile
    func updatePreferences(language: LanguageChange, appearance: MbAppearance?) async throws(APIError) -> AccountProfile
    func context(membershipId: String) async throws(APIError) -> ContextSnapshot
    /// The JSON of the 001 `Home` response, kept as the home snapshot (data-model.md).
    func home(membershipId: String) async throws(APIError) -> Data
    func signOut(everywhere: Bool) async throws(APIError)
}

struct LiveAccountService: AccountService {
    let api: API

    func requestCode(email: String) async throws(APIError) -> Int {
        try await API.run {
            try await api.workspace.requestSignInCode(body: .json(.init(email: email))).accepted.body.json.resendAfterSeconds
        }
    }

    func verifyCode(email: String, code: String, deviceLabel: String) async throws(APIError) -> SignInResult {
        let reply = try await API.run {
            try await api.workspace.verifySignInCode(
                body: .json(.init(email: email, code: code, deviceLabel: deviceLabel, client: .ios))
            ).ok.body.json
        }
        return SignInResult(reply)
    }

    func acceptInvitation(token: String, deviceLabel: String) async throws(APIError) -> SignInResult {
        let reply = try await API.run {
            try await api.workspace.acceptInvitation(
                body: .json(.init(token: token, deviceLabel: deviceLabel, client: .ios))
            ).ok.body.json
        }
        return SignInResult(reply)
    }

    func me() async throws(APIError) -> AccountProfile {
        let me = try await API.run { try await api.workspace.getMe().ok.body.json }
        return AccountProfile(me)
    }

    func updatePreferences(language: LanguageChange, appearance: MbAppearance?) async throws(APIError) -> AccountProfile {
        let me = try await API.run {
            var body = Components.Schemas.PreferencesUpdate()
            switch language {
            case .unchanged: break
            case .schoolDefault: body.preferredLanguage = try OpenAPIValueContainer(unvalidatedValue: nil)
            case .set(let language): body.preferredLanguage = try OpenAPIValueContainer(unvalidatedValue: language.rawValue)
            }
            body.appearance = appearance.flatMap { Components.Schemas.Appearance(rawValue: $0.rawValue) }
            return try await api.workspace.updateMyPreferences(body: .json(body)).ok.body.json
        }
        return AccountProfile(me)
    }

    func context(membershipId: String) async throws(APIError) -> ContextSnapshot {
        let context = try await API.run {
            try await api.workspace.getContext(path: .init(membershipId: membershipId)).ok.body.json
        }
        return ContextSnapshot(context)
    }

    func home(membershipId: String) async throws(APIError) -> Data {
        try await API.run {
            let home = try await api.workspace.getHome(path: .init(membershipId: membershipId)).ok.body.json
            return try JSONEncoder().encode(home)
        }
    }

    func signOut(everywhere: Bool) async throws(APIError) {
        try await API.run {
            if everywhere {
                _ = try await api.workspace.signOutEverywhere().noContent
            } else {
                _ = try await api.workspace.signOut().noContent
            }
        }
    }
}

// MARK: - 001 types to the app's types

private extension MembershipItem {
    init(_ summary: Components.Schemas.MembershipSummary) {
        self.init(
            id: summary.membershipId, schoolId: summary.school.schoolId, schoolName: summary.school.nameAr,
            role: summary.role.rawValue, personName: summary.personName, paletteId: summary.school.palette.id,
            formOfAddress: summary.formOfAddress?.rawValue
        )
    }
}

private extension SignInResult {
    init(_ reply: Components.Schemas.SessionResponse) {
        self.init(
            session: Session(token: reply.token, expiresAt: reply.expiresAt, accountId: nil),
            memberships: reply.memberships.map(MembershipItem.init),
            invitedMembershipId: reply.invitedMembershipId
        )
    }
}

private extension AccountProfile {
    init(_ me: Components.Schemas.Me) {
        self.init(
            accountId: me.accountId, email: me.email,
            preferredLanguage: me.preferredLanguage.flatMap { AppLanguage(rawValue: $0.rawValue) },
            appearance: MbAppearance(api: me.appearance.rawValue),
            memberships: me.memberships.map(MembershipItem.init)
        )
    }
}

private extension ContextSnapshot {
    init(_ context: Components.Schemas.Context) {
        let school = context.school
        let settings = context.settings
        self.init(
            membershipId: context.membershipId, schoolId: school.schoolId, role: context.role.rawValue,
            permissions: context.permissions.map(\.rawValue), personName: context.personName,
            formOfAddress: context.person?.formOfAddress?.rawValue,
            school: VerifiedSchool(
                name: school.nameAr, nameLatin: school.nameLatin, logoReference: school.logoUrl,
                paletteId: school.palette.id, styleId: nil, typeface: school.typeface ?? "",
                digitSystem: settings.digitSystem.rawValue, monthNames: settings.monthNames.rawValue,
                calendarDisplay: settings.calendarDisplay.rawValue, timezone: settings.timezone,
                language: settings.language.rawValue,
                contactPhone: SchoolContact.cleaned(school.contactPhone),
                weekendDays: settings.weekendDays, currency: settings.currency
            ),
            support: context.support.map { SupportInfo(accessId: $0.accessId, level: $0.level.rawValue, openedAt: $0.openedAt) },
            officeWebUrl: context.officeWebUrl
        )
    }
}
