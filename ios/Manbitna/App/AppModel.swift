import Foundation
import Observation
import SwiftUI
import os

/// Why the school could not be reached (015 FR-030). Never a reason to ask for sign-in.
enum ConnectionIssue: Equatable, Sendable {
    /// No network, or the connection dropped.
    case offline
    /// The school did not answer in time.
    case timeout
    /// The school's service answered with a server failure (5xx), a rate limit or a timeout status.
    case server
    /// Something answered that is not the school's API (a Wi-Fi sign-in page, a cut-off body).
    case unrecognized
}

/// How a failed `/me` or context request reads for the account lifecycle (Android `RequestFailure`).
enum RequestFailure: Equatable, Sendable {
    /// `401`: the sign-in ended; ask the person to sign in again. Offline work waits (research R4).
    case signInExpired
    /// `403`: the role or school refused; another role may still work. Carries the school's own sentence.
    case refused(String?)
    /// The school could not be reached or answered with a temporary failure.
    case unreachable(ConnectionIssue)
    /// Any other answer from the school, with its localised title.
    case other(String?)

    init(_ error: APIError) {
        switch error {
        case .unauthenticated:
            self = .signInExpired
        case .transport(let failure):
            switch failure {
            case .offline: self = .unreachable(.offline)
            case .timeout: self = .unreachable(.timeout)
            case .unrecognized: self = .unreachable(.unrecognized)
            }
        case .problem(let problem):
            let title = problem.title.trimmingCharacters(in: .whitespacesAndNewlines)
            switch problem.status {
            case 401: self = .signInExpired
            case 403: self = .refused(title.isEmpty ? nil : title)
            case 408, 429, 500...: self = .unreachable(.server)
            default: self = .other(title.isEmpty ? nil : title)
            }
        }
    }
}

/// Bearer token and `Accept-Language` for every request, and where a `401` is reported. Written by
/// `AppModel` (main actor), read by the networking middleware (any thread).
final class SessionCredentials: APICredentials {
    private struct State {
        var token: String?
        var language: String?
        var onRejected: (@Sendable () async -> Void)?
    }

    private let state = OSAllocatedUnfairLock(initialState: State())

    func bearerToken() async -> String? { state.withLock { $0.token } }
    func language() async -> String? { state.withLock { $0.language } }

    func sessionRejected() async {
        let handler = state.withLock { $0.onRejected }
        await handler?()
    }

    func update(token: String?, language: String?) {
        state.withLock {
            $0.token = token
            $0.language = language
        }
    }

    func onRejected(_ handler: @escaping @Sendable () async -> Void) {
        state.withLock { $0.onRejected = handler }
    }
}

/// `Preferences` in `UserDefaults` (data-model.md): appearance, plus the account's language choice so
/// the right language shows before the school answers. No personal data.
struct AppPreferences: @unchecked Sendable {
    static let appearanceKey = "appearance"
    static let languageKey = "preferredLanguage"

    private let defaults: UserDefaults

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    var appearance: MbAppearance {
        get { MbAppearance(api: defaults.string(forKey: Self.appearanceKey)) }
        nonmutating set { defaults.set(newValue.rawValue, forKey: Self.appearanceKey) }
    }

    var preferredLanguage: AppLanguage? {
        get { defaults.string(forKey: Self.languageKey).flatMap(AppLanguage.init(rawValue:)) }
        nonmutating set {
            if let newValue { defaults.set(newValue.rawValue, forKey: Self.languageKey) } else {
                defaults.removeObject(forKey: Self.languageKey)
            }
        }
    }

    /// Explicit sign-out: the next person starts from the defaults.
    func clearAccountChoices() {
        defaults.removeObject(forKey: Self.appearanceKey)
        defaults.removeObject(forKey: Self.languageKey)
    }
}

/// The app's root flow (port of Android `MainActivity` + `ContextViewModel`, research R4, R5, R10):
/// the session, the account, the verified context of the active school and role, the effective
/// language, appearance and the explicit context switch. One account check at a time: a sign-in,
/// a retry and a switch never interleave.
///
/// Rules carried over from Android and 015:
/// - The school cannot be reached (FR-030): the last verified context of this session, no older than
///   72 hours, stays usable, flagged by `connectionIssue`; with nothing usable the person is asked to
///   retry, never to sign in. A network failure never signs anyone out.
/// - `401`: the token is removed and the person is asked to sign in; the verified context and offline
///   work stay on the phone for the same account (R4).
/// - `403` on a role: it is dropped (and its context deleted); a single remaining role opens, several
///   ask the person. The app never switches school or role on its own otherwise (FR-008).
@Observable @MainActor
final class AppModel {
    enum Phase: Equatable {
        /// Reading the session or the school's answer.
        case launching
        case signedOut
        /// Several roles and none chosen yet, or the chosen one was refused.
        case choosingContext
        case inSchool
        /// The school cannot be reached and nothing verified is saved: retry, never sign-in (FR-030).
        case unreachable(ConnectionIssue)
    }

    /// What the person should be told above or instead of the screen (015 FR-030).
    struct Denied: Equatable, Sendable {
        var title: String?
    }

    enum Banner: Equatable {
        /// The copy saved on this phone is shown because the school cannot be reached.
        case outage(ConnectionIssue)
        /// The sign-in ended (401).
        case expired
        /// A role was refused; carries the school's own sentence when it sent one.
        case denied(String?)
    }

    private(set) var phase: Phase = .launching
    private(set) var session: Session?
    /// 053: an operator is inside a school. The bound session lives in memory only, beside the operator's own.
    private(set) var inSupport = false
    private(set) var support: SupportInfo?
    @ObservationIgnored private var ownSession: Session?
    private(set) var account: AccountProfile?
    /// The active school and role: the school's last confirmation of this membership.
    private(set) var context: VerifiedContext?
    private(set) var personName: String?
    private(set) var formOfAddress: String?
    /// The school's rest days (ISO weekdays) as last confirmed; nil for a copy saved before they were kept.
    var weekendDays: [Int]? { context?.school.weekendDays }
    private(set) var connectionIssue: ConnectionIssue?
    private(set) var sessionExpired = false
    /// A role the school refused (403), shown in the chooser with the school's own sentence when it sent one.
    private(set) var denied: Denied?
    private(set) var signOutEverywhereUnconfirmed = false
    private(set) var preferencesFailure: APIError?
    private(set) var savingPreferences = false
    /// An invitation opened from a link, waiting for the sign-in screen (P02).
    var pendingInvitationToken: String?
    /// 059: a sheet scanned by the phone's camera, opened once a school is.
    var pendingSheet: String?
    /// The teacher is a verified cover coordinator (set by the cover desk once the school confirmed it).
    var verifiedCoverCoordinator = false
    /// A Spotlight row of another role, waiting for the switch to it (044 FR-023).
    var spotlightHandoff: SpotlightHandoff?
    /// Set once the school says the suggestion box exists for this person (030 FR-001).
    var suggestionBox = false

    /// Called by sign-out before anything is removed. Returns whether to go on: US1's offline work
    /// sets it to offer sending or discarding unsent marks (004 R4); false cancels the sign-out.
    var beforeSignOut: (() async -> Bool)?
    /// Called each time the school confirmed who is signed in: the account's owner key and the
    /// memberships it still holds (Android `OfflineWork.onVerified`), so offline work can drop ended roles.
    var afterVerified: ((_ accountKey: String, _ membershipIds: Set<String>) async -> Void)?

    let api: API
    let credentials = SessionCredentials()
    // 017 US1: the offline registers (store, sync engine, sign-out question); created on first use.
    @ObservationIgnored lazy var offline = OfflineWork(app: self)
    // 017 US2: notifications, links and alert registrations; set by `ManbitnaApp`.
    @ObservationIgnored weak var inbox: InboxCoordinator?

    let service: any AccountService
    private let sessions: any SessionStoring
    private let contexts: VerifiedContextStore
    private let preferences: AppPreferences
    private let lastContext: LastContextPreference
    private let now: @Sendable () -> Date
    private let reinstallWipe: @Sendable () throws -> Bool
    private let languageOverride: AppLanguage?
    @ObservationIgnored private var refused = Set<String>()
    @ObservationIgnored private var preferredMembershipId: String?
    @ObservationIgnored private var signingOut = false
    @ObservationIgnored private var launched = false
    @ObservationIgnored private var tail: Task<Void, Never>?

    /// `service` and `api` default to the live school; tests pass a stub service.
    init(
        sessions: any SessionStoring = KeychainSessionStore(),
        contexts: VerifiedContextStore = VerifiedContextStore(),
        preferences: AppPreferences = AppPreferences(),
        lastContext: LastContextPreference = LastContextPreference(),
        service: (any AccountService)? = nil,
        api: API? = nil,
        languageOverride: AppLanguage? = AppModel.launchLanguageOverride,
        reinstallWipe: @escaping @Sendable () throws -> Bool = { try ReinstallWipe.runIfNeeded() },
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.sessions = sessions
        self.contexts = contexts
        self.preferences = preferences
        self.lastContext = lastContext
        self.languageOverride = languageOverride
        self.reinstallWipe = reinstallWipe
        self.now = now
        let api = api ?? API(credentials: credentials)
        self.api = api
        self.service = service ?? LiveAccountService(api: api)
        credentials.onRejected { [weak self] in await self?.sessionRejected() }
    }

    /// UI tests start the app in a language (`MANBITNA_UI_LANGUAGE`: ar, fr or en) that applies until a
    /// person or a school has a preference. Read in debug and demo builds only.
    nonisolated static var launchLanguageOverride: AppLanguage? {
        #if DEBUG
        ProcessInfo.processInfo.environment["MANBITNA_UI_LANGUAGE"].flatMap(AppLanguage.init(rawValue:))
        #else
        nil
        #endif
    }

    /// UI tests start the app in `light` or `dark` (`MANBITNA_UI_APPEARANCE`). Read in debug and demo builds only.
    nonisolated static var launchAppearanceOverride: MbAppearance? {
        #if DEBUG
        ProcessInfo.processInfo.environment["MANBITNA_UI_APPEARANCE"].flatMap { value in
            [MbAppearance.light, .dark].first { $0.rawValue == value }
        }
        #else
        nil
        #endif
    }

    // MARK: - What the screens read

    var memberships: [MembershipItem] { account?.memberships ?? [] }

    /// Their preferred language, else the school's, else Arabic (015 FR-037); never the phone's.
    var effectiveLanguage: AppLanguage {
        let preferred = account != nil ? account?.preferredLanguage : preferences.preferredLanguage
        return AppLanguage(preferred: preferred?.rawValue, school: context?.school.language ?? languageOverride?.rawValue)
    }

    /// The launch hook (debug and demo builds) wins over the person's preference: a headless simulator ignores
    /// the system appearance, so UI tests choose light or dark through `MANBITNA_UI_APPEARANCE`.
    var appearance: MbAppearance { Self.launchAppearanceOverride ?? account?.appearance ?? preferences.appearance }

    /// The school's palette in a school, nil (ink) outside one.
    var themePaletteId: String? { phase == .inSchool ? context?.school.paletteId : nil }
    var themeStyleId: String? { phase == .inSchool ? context?.school.styleId : nil }

    var isOffline: Bool { connectionIssue != nil }

    /// Nothing verified is saved and the school cannot be reached.
    var isUnreachable: Bool {
        if case .unreachable = phase { true } else { false }
    }

    var banner: Banner? {
        if let connectionIssue, phase == .inSchool || phase == .choosingContext { return .outage(connectionIssue) }
        if sessionExpired, phase == .signedOut { return .expired }
        if phase == .choosingContext, let denied { return .denied(denied.title) }
        return nil
    }

    /// Owner key of this account's offline work (`offlineAccountKey`): the account, never the email.
    var accountKey: String? {
        session.map { offlineAccountKey(accountId: $0.accountId, sessionFingerprint: $0.fingerprint) }
    }

    /// The scope of the navigation stack and form drafts: this exact sign-in, school, membership and role.
    var navigationScopeID: String? {
        guard phase == .inSchool, let session, let context else { return nil }
        return navigationScope(
            session: session.token, schoolId: context.schoolId, membershipId: context.membershipId, role: context.role
        )
    }

    var access: SchoolAccess? {
        context.map {
            SchoolAccess(role: $0.role, permissions: Set($0.permissions), verifiedCoverCoordinator: verifiedCoverCoordinator && !isOffline,
                // Kept offline: hiding the page would drop an unsent suggestion (030 FR-003).
                suggestionBox: suggestionBox)
        }
    }

    /// What the school lists as this sign-in's device (015 FR-016): the device name, or, because iOS gives
    /// apps only the generic name, the model identifier beside it so two phones can be told apart.
    static var deviceLabel: String {
        let device = UIDevice.current
        var model = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] ?? ""
        if model.isEmpty {
            var info = utsname()
            uname(&info)
            model = withUnsafeBytes(of: &info.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        }
        let name = device.name.trimmingCharacters(in: .whitespacesAndNewlines)
        let label = name.isEmpty || name == device.model ? "\(device.model) (\(model))" : name
        return String(label.prefix(80))
    }

    // MARK: - Public lifecycle

    /// Wipes leftovers of a previous install, reads the session and asks the school who it is.
    func launch() async {
        guard !launched else { return }
        launched = true
        await serial {
            do {
                if try self.reinstallWipe() { try? await self.contexts.removeAll() }
            } catch {
                self.phase = .signedOut
                return
            }
            let stored = try? self.sessions.load()
            guard let stored else {
                self.phase = .signedOut
                return
            }
            if stored.isExpired(at: self.now()) {
                try? self.sessions.clear()
                self.sessionExpired = true
                self.phase = .signedOut
                return
            }
            #if DEBUG
            if UITestHooks.revokesSessionAtLaunch { await UITestHooks.revokeSession(token: stored.token) }
            #endif
            self.session = stored
            self.commit()
            await self.verify(showLoading: false)
        }
    }

    /// Starts using a session the school just issued: email sign-in, an invitation, the demo entrance.
    /// `membershipId` opens that role when the account holds it; without it a single role opens and
    /// several ask the person (Android `SignInViewModel`).
    func signIn(session newSession: Session, membershipId: String? = nil) async {
        await serial {
            do { try self.sessions.save(newSession) } catch {}
            self.session = newSession
            self.account = nil
            self.context = nil
            self.personName = nil
            self.formOfAddress = nil
            self.connectionIssue = nil
            self.sessionExpired = false
            self.denied = nil
            self.verifiedCoverCoordinator = false
            self.suggestionBox = false
            self.refused.removeAll()
            self.preferredMembershipId = membershipId
            self.lastContext.value = nil
            self.phase = .launching
            self.commit()
            await self.verify(showLoading: true)
        }
    }

    // MARK: - Operator access (053 T030)

    /// Takes on a session bound to one membership. Nothing of it is saved: closing the app drops it.
    func enterSupport(token: String, membershipId: String) async {
        await serial {
            guard let own = self.session, !self.inSupport else { return }
            self.ownSession = own
            self.inSupport = true
            self.offline.supportChanged(true)
            self.forgetSchool()
            self.session = Session(token: token, expiresAt: .distantFuture, accountId: nil)
            self.preferredMembershipId = membershipId
            self.phase = .launching
            self.commit()
            await self.verify(showLoading: true)
        }
    }

    /// "Switch person" (`ending` nil: the bound session is revoked) or "End access" (`ending` is the
    /// call that ends it, made with the operator's own session).
    func leaveSupport(ending: (@MainActor () async -> Void)? = nil) async {
        await serial {
            guard self.inSupport else { return }
            if ending == nil { try? await self.service.signOut(everywhere: false) }
            self.dropSupport()
            await ending?()
            await self.verify(showLoading: true)
        }
    }

    private func dropSupport() {
        forgetSchool()
        session = ownSession
        ownSession = nil
        inSupport = false
        offline.supportChanged(false)
        phase = .launching
        commit()
    }

    private func forgetSchool() {
        account = nil
        context = nil
        support = nil
        personName = nil
        formOfAddress = nil
        connectionIssue = nil
        denied = nil
        verifiedCoverCoordinator = false
        suggestionBox = false
        refused.removeAll()
    }

    /// Asks the school again: the retry screen, the offline banner, a return to the foreground.
    func refresh() async {
        await serial {
            guard self.session != nil else { return }
            await self.verify(showLoading: self.isUnreachable || self.phase == .launching)
        }
    }

    /// The app came to the foreground: look again only when the school was out of reach.
    func appBecameActive() async {
        if isOffline || isUnreachable { await refresh() }
    }

    /// Opens another school or role. Always the person's own choice (FR-008): nothing else calls it.
    func switchContext(to membershipId: String) async {
        await serial {
            guard let account = self.account, account.memberships.contains(where: { $0.id == membershipId }),
                  self.phase == .inSchool || self.phase == .choosingContext else { return }
            if self.phase == .inSchool, self.context?.membershipId == membershipId { return }
            self.refused.remove(membershipId)
            self.denied = nil
            self.context = nil
            self.personName = nil
            self.formOfAddress = nil
            self.verifiedCoverCoordinator = false
            self.suggestionBox = false
            self.phase = .launching
            self.commit()
            await self.loadContext(membershipId)
        }
    }

    /// Returns to the chooser without leaving the account (the person asked to change role).
    func openChooser() async {
        await serial {
            guard self.account != nil, self.phase == .inSchool else { return }
            self.context = nil
            self.personName = nil
            self.formOfAddress = nil
            self.phase = .choosingContext
            self.commit()
        }
    }

    /// Signs out of this phone, or of every device. `beforeSignOut` runs first and may cancel. A
    /// sign-out of every device the school cannot confirm leaves the person signed in and says so.
    func signOut(everywhere: Bool = false) async {
        // Under support, signing out leaves the school, not the phone's account.
        if inSupport { return await leaveSupport() }
        await serial {
            self.signOutEverywhereUnconfirmed = false
            if let hook = self.beforeSignOut, await hook() == false { return }
            self.signingOut = true
            defer { self.signingOut = false }
            do throws(APIError) {
                try await self.service.signOut(everywhere: everywhere)
            } catch {
                if everywhere, error != .unauthenticated {
                    self.signOutEverywhereUnconfirmed = true
                    return
                }
                // This phone can still forget its own credentials without a connection.
            }
            await self.finishSignOut()
        }
    }

    /// Saves the person's language and/or appearance (`PATCH /me`). Returns whether the school kept them.
    @discardableResult
    /// A language chosen before anyone is signed in (the demo entrance): kept on the phone and sent
    /// as `Accept-Language`, so the school's own words follow it.
    func chooseSignedOutLanguage(_ language: AppLanguage) {
        guard session == nil else { return }
        preferences.preferredLanguage = language
        commit()
    }

    func updatePreferences(language: LanguageChange = .unchanged, appearance newAppearance: MbAppearance? = nil) async -> Bool {
        var saved = false
        await serial {
            guard self.session != nil else { return }
            self.preferencesFailure = nil
            self.savingPreferences = true
            defer { self.savingPreferences = false }
            do throws(APIError) {
                let profile = try await self.service.updatePreferences(language: language, appearance: newAppearance)
                self.apply(profile)
                saved = true
            } catch {
                self.preferencesFailure = error
                self.noteFailure(error)
            }
        }
        return saved
    }

    func clearPreferencesFailure() {
        preferencesFailure = nil
    }

    /// The home as the school last confirmed it on this phone, to draw before the network answers.
    var cachedHome: HomeContent? {
        context?.homeSnapshot.flatMap { HomeContent(json: $0) }
    }

    /// Loads the role home and keeps it as the snapshot for the next start (data-model.md).
    func fetchHome() async throws(APIError) -> HomeContent {
        guard let context, let session else { throw .unauthenticated }
        let data: Data
        do throws(APIError) {
            data = try await service.home(membershipId: context.membershipId)
        } catch {
            noteFailure(error)
            throw error
        }
        guard let content = HomeContent(json: data) else { throw .transport(.unrecognized) }
        let stored = try? await contexts.updateHomeSnapshot(data, for: context.owner, sessionFingerprint: session.fingerprint)
        if stored == true, self.context?.membershipId == context.membershipId { self.context?.homeSnapshot = data }
        return content
    }

    /// Any screen's failed request: a `401` ends the session, whatever screen saw it, and a `403` means the
    /// role may have ended, so the school is asked who this is again (the chooser follows if it did).
    func noteFailure(_ error: APIError) {
        switch error {
        case .unauthenticated: expire()
        case .problem(let problem) where problem.status == 403: Task { await refresh() }
        default: break
        }
    }

    // MARK: - 401

    /// The middleware saw a `401`: the session is no longer valid.
    func sessionRejected() async {
        guard session != nil, !signingOut else { return }
        expire()
    }

    /// The token is removed; the verified context and offline work stay for the same account (R4).
    private func expire() {
        guard session != nil else { return }
        // The school ended the access, or the bound session ran out: back to the operator's own.
        if inSupport {
            dropSupport()
            Task { await self.refresh() }
            return
        }
        try? sessions.clear()
        session = nil
        account = nil
        context = nil
        personName = nil
        formOfAddress = nil
        connectionIssue = nil
        denied = nil
        verifiedCoverCoordinator = false
        suggestionBox = false
        refused.removeAll()
        sessionExpired = true
        phase = .signedOut
        commit()
    }

    private func finishSignOut() async {
        let key = accountKey
        try? sessions.clear()
        if let key { try? await contexts.removeAll(accountId: key) }
        lastContext.value = nil
        preferences.clearAccountChoices()
        session = nil
        account = nil
        context = nil
        personName = nil
        formOfAddress = nil
        connectionIssue = nil
        sessionExpired = false
        denied = nil
        verifiedCoverCoordinator = false
        suggestionBox = false
        refused.removeAll()
        preferredMembershipId = nil
        phase = .signedOut
        commit()
    }

    // MARK: - Verifying with the school

    private func verify(showLoading: Bool) async {
        guard let session else {
            phase = .signedOut
            return
        }
        if showLoading { phase = .launching }
        let token = session.token
        do throws(APIError) {
            let profile = try await service.me()
            guard self.session?.token == token else { return }
            await accept(profile)
        } catch {
            guard self.session?.token == token else { return }
            switch RequestFailure(error) {
            case .signInExpired:
                expire()
            case .refused(let title):
                if !inSupport, let key = accountKey { try? await contexts.removeAll(accountId: key) }
                account = nil
                context = nil
                denied = Denied(title: title)
                phase = .choosingContext
                commit()
            case .unreachable(let issue):
                await goOffline(issue, preferred: nil)
            case .other:
                await goOffline(.server, preferred: nil)
            }
        }
    }

    private func accept(_ profile: AccountProfile) async {
        guard var current = session else { return }
        if current.accountId != profile.accountId {
            current = Session(token: current.token, expiresAt: current.expiresAt, accountId: profile.accountId)
            if !inSupport { do { try sessions.save(current) } catch {} }
            session = current
        }
        apply(profile)
        connectionIssue = nil
        sessionExpired = false
        let held = Set(profile.memberships.map(\.id))
        if !inSupport, let key = accountKey {
            _ = try? await contexts.removeEnded(accountId: key, held: held)
            await afterVerified?(key, held)
        }
        let candidates = profile.memberships.filter { !refused.contains($0.id) }
        let wanted = preferredMembershipId ?? lastContext.value?.membershipId
        let chosen = wanted.flatMap { id in candidates.first { $0.id == id }?.id } ?? (candidates.count == 1 ? candidates[0].id : nil)
        if let chosen {
            await loadContext(chosen)
        } else {
            lastContext.value = nil
            context = nil
            personName = nil
            formOfAddress = nil
            phase = .choosingContext
            commit()
        }
    }

    private func loadContext(_ membershipId: String) async {
        guard let session else { return }
        let token = session.token
        do throws(APIError) {
            let snapshot = try await service.context(membershipId: membershipId)
            guard self.session?.token == token else { return }
            await accept(snapshot)
        } catch {
            guard self.session?.token == token else { return }
            switch RequestFailure(error) {
            case .signInExpired:
                expire()
            case .refused(let title):
                // Role ended or suspended: drop it and land on a remaining role, or on the chooser with
                // the school's reason. A refusal is never a reason to retry the network.
                refused.insert(membershipId)
                if let owner = ownerOf(membershipId) { try? await contexts.remove(owner) }
                lastContext.value = nil
                preferredMembershipId = nil
                context = nil
                personName = nil
                formOfAddress = nil
                await verify(showLoading: false)
                if self.session != nil, phase == .choosingContext { denied = Denied(title: title) }
                commit()
            case .unreachable(let issue):
                await goOffline(issue, preferred: membershipId)
            case .other:
                await goOffline(.server, preferred: membershipId)
            }
        }
    }

    private func accept(_ snapshot: ContextSnapshot) async {
        guard let session, let key = accountKey else { return }
        let fresh = VerifiedContext(
            accountId: key, schoolId: snapshot.schoolId, membershipId: snapshot.membershipId, role: snapshot.role,
            permissions: snapshot.permissions, school: snapshot.school, verifiedAt: now(), homeSnapshot: nil,
            sessionFingerprint: session.fingerprint, personName: snapshot.personName, formOfAddress: snapshot.formOfAddress,
            officeWebUrl: snapshot.officeWebUrl
        )
        if inSupport {
            context = fresh
        } else {
            try? await contexts.save(fresh)
            // The store keeps the earlier home snapshot of the same role, so read it back.
            let stored = await contexts.usableContext(for: fresh.owner, sessionFingerprint: session.fingerprint)
            context = stored ?? fresh
            lastContext.value = LastContext(schoolId: snapshot.schoolId, membershipId: snapshot.membershipId)
        }
        support = snapshot.support
        personName = snapshot.personName
        formOfAddress = snapshot.formOfAddress
        preferredMembershipId = nil
        connectionIssue = nil
        denied = nil
        phase = .inSchool
        commit()
    }

    /// The school is unreachable. Keeps the verified state this launch already has, or restores the last
    /// verified copy of this session (72 hours, R5); with neither, asks for a retry (never for sign-in).
    private func goOffline(_ issue: ConnectionIssue, preferred: String?) async {
        guard let session, let key = accountKey else { return }
        // Nothing of a support session is saved, so there is no copy to fall back on.
        if inSupport {
            connectionIssue = issue
            phase = context == nil ? .unreachable(issue) : .inSchool
            commit()
            return
        }
        let usable = await contexts.usableContexts(accountId: key, sessionFingerprint: session.fingerprint)
        if account == nil {
            guard !usable.isEmpty else {
                phase = .unreachable(issue)
                commit()
                return
            }
            account = AccountProfile(
                accountId: session.accountId ?? session.fingerprint, email: nil,
                preferredLanguage: preferences.preferredLanguage, appearance: preferences.appearance,
                memberships: usable.map {
                    MembershipItem(
                        id: $0.membershipId, schoolId: $0.schoolId, schoolName: $0.school.name, role: $0.role,
                        personName: $0.personName ?? "", paletteId: $0.school.paletteId
                    )
                }
            )
        }
        connectionIssue = issue
        let wanted = preferred ?? preferredMembershipId ?? lastContext.value?.membershipId
        if let cached = usable.first(where: { $0.membershipId == wanted }) {
            useOffline(cached)
        } else if preferred == nil, context != nil, usable.contains(where: { $0.membershipId == context?.membershipId }) {
            phase = .inSchool
        } else if preferred == nil, memberships.count == 1, let only = usable.first {
            useOffline(only)
        } else {
            context = nil
            personName = nil
            formOfAddress = nil
            phase = .choosingContext
        }
        commit()
    }

    private func useOffline(_ cached: VerifiedContext) {
        // The saved context names the person, so the header and greeting still do while offline.
        let same = context?.membershipId == cached.membershipId
        personName = cached.personName ?? (same ? personName : nil)
        formOfAddress = cached.formOfAddress ?? (same ? formOfAddress : nil)
        context = cached
        phase = .inSchool
    }

    private func ownerOf(_ membershipId: String) -> ContextOwner? {
        guard let key = accountKey, let item = account?.memberships.first(where: { $0.id == membershipId }) else { return nil }
        return ContextOwner(accountId: key, schoolId: item.schoolId, membershipId: membershipId)
    }

    private func apply(_ profile: AccountProfile) {
        account = profile
        if !inSupport {
            preferences.appearance = profile.appearance
            preferences.preferredLanguage = profile.preferredLanguage
        }
        commit()
    }

    /// Publishes the token and language the networking layer sends.
    private func commit() {
        credentials.update(token: session?.token, language: effectiveLanguage.rawValue)
        // 032 FR-012: tags follow the open school and role; every sign-out, expiry and switch passes here with no context.
        TelemetryHub.current.setScope(
            school: context?.schoolId, role: context?.role, membership: context?.membershipId,
            account: inSupport ? nil : account?.accountId, email: inSupport ? nil : account?.email)
    }

    /// One account check at a time. The work is not cancelled with its caller: half a sign-in is worse
    /// than a finished one.
    private func serial(_ work: @escaping @MainActor () async -> Void) async {
        let previous = tail
        let task = Task { @MainActor in
            await previous?.value
            await work()
        }
        tail = task
        await task.value
    }
}
