import Observation
import SwiftUI

/// The offline register machinery of the signed-in app (feature 017 US1; Android `OfflineRegisters` and
/// `OfflineWork`): one `RegisterStore` and one `SyncEngine` for the process, wired to the account
/// lifecycle. `AppModel` owns it (`AppModel.offline`); `ManbitnaApp` installs it once at launch.
///
/// - Sending: `sendPending()` when the app becomes active, when a usable network path appears and from
///   the background refresh task (research R6); the engine sends only as the owner the school verified.
/// - Verification: `AppModel.afterVerified` runs `SyncEngine.onVerified` (drops what must not stay,
///   releases work an expired sign-in held back for this same account, sends it).
/// - Sign-out: `AppModel.beforeSignOut` names the unsent registers and offers to send them first or
///   delete them; an explicit sign-out then wipes the account's offline data (research R4).
@Observable @MainActor
final class OfflineWork {
    /// The unsent-registers question shown over the app while a sign-out waits for the person.
    struct SignOutPrompt: Equatable {
        var work: [UnsentWork]
        /// A send is running.
        var sending = false
        /// A send was tried and some marks still did not reach the school.
        var stillUnsent = false
    }

    /// 053: a support session gets its own, in memory, so nothing of the school stays on the phone.
    var store: RegisterStore { support?.store ?? device.store }
    var engine: SyncEngine { support?.engine ?? device.engine }
    private let device: (store: RegisterStore, engine: SyncEngine)
    @ObservationIgnored private var support: (store: RegisterStore, engine: SyncEngine)?

    /// Bumped when marks left this phone or came back from the school: open register screens read their state again.
    private(set) var stateRevision = 0
    /// Bumped when the school answered for marks of this phone, whatever sent them: Home and the list read again.
    private(set) var deliveredRevision = 0
    /// Bumped when the school's register changed under an open screen (a correction): they load it again.
    private(set) var contentRevision = 0
    private(set) var signOutPrompt: SignOutPrompt?

    @ObservationIgnored private weak var app: AppModel?
    @ObservationIgnored private var decision: CheckedContinuation<Bool, Never>?
    @ObservationIgnored private var verifiedFingerprint: String?
    @ObservationIgnored private var zones: [String: TimeZone] = [:]
    @ObservationIgnored private var installed = false

    init(app: AppModel, store: RegisterStore = RegisterStore(), engine: SyncEngine? = nil) {
        self.app = app
        device = (store, engine ?? Self.engine(for: store, app: app))
    }

    private static func engine(for store: RegisterStore, app: AppModel) -> SyncEngine {
        SyncEngine(
            store: store, api: LiveRegisterAPI(credentials: app.credentials),
            session: { [weak app] in await OfflineWork.verifiedSession(of: app) }
        )
    }

    /// Entering a support session starts an empty memory store; leaving it drops it.
    func supportChanged(_ active: Bool) {
        support = nil
        guard active, let app else { return }
        let store = RegisterStore(io: .memory())
        support = (store, Self.engine(for: store, app: app))
    }

    /// Registers the background task, starts path monitoring and connects the account lifecycle hooks.
    /// Call once, while the app launches.
    func install() {
        guard !installed, let app else { return }
        installed = true
        BackgroundRefresh.register { [weak self] in await self?.engineForBackground() }
        BackgroundRefresh.schedule()
        app.beforeSignOut = { [weak self] in await self?.confirmSignOut() ?? true }
        app.afterVerified = { [weak self] accountKey, membershipIds in
            self?.verified(accountKey: accountKey, membershipIds: membershipIds)
        }
        Task { [engine] in
            await engine.whenAnswered { [weak self] in Task { @MainActor in self?.delivered() } }
            await engine.startPathMonitoring()
        }
    }

    // MARK: Triggers

    /// The app is in the foreground again, or went to the background.
    func scenePhaseChanged(_ phase: ScenePhase) {
        switch phase {
        case .active:
            Task {
                await engine.sendPending()
                stateRevision += 1
                await scheduleRefresh()
            }
        case .background:
            Task { await scheduleRefresh() }
        default:
            break
        }
    }

    /// A school and role are open: cache the coming registers for offline use (004 R4).
    func contextOpened() async {
        await engine.prefetch()
    }

    /// Asks the system for the next background run, sooner while marks wait to be sent.
    func scheduleRefresh() async {
        guard let key = app?.accountKey else { return }
        BackgroundRefresh.schedule(pendingWork: await store.unsentMarks(key) > 0)
    }

    private func engineForBackground() async -> SyncEngine? {
        // A background launch has not started the app model: read the session and ask the school first.
        await app?.launch()
        return app?.session == nil ? nil : engine
    }

    // MARK: The school confirmed who is signed in

    private func verified(accountKey: String, membershipIds: Set<String>) {
        verifiedFingerprint = app?.session?.fingerprint
        // Housekeeping and the send must not hold the sign-in back (a send waits up to its timeout).
        Task {
            await engine.onVerified()
            stateRevision += 1
            await scheduleRefresh()
        }
    }

    /// The session as the school last confirmed it: the sign-in verified in this run, else the context the
    /// school confirmed for this very session in the last 72 hours (offline start). Nil when signed out.
    private static func verifiedSession(of app: AppModel?) -> VerifiedSession? {
        app?.offline.verifiedSession()
    }

    func verifiedSession() -> VerifiedSession? {
        guard let app, let session = app.session, let key = app.accountKey else { return nil }
        let fingerprint = session.fingerprint
        let context = app.context
        if let context, context.sessionFingerprint == fingerprint, context.accountId == key {
            zones[context.membershipId] = TimeZone(identifier: context.school.timezone) ?? zones[context.membershipId]
        }
        guard verifiedFingerprint == fingerprint || context.map({ $0.sessionFingerprint == fingerprint && $0.accountId == key }) == true
        else { return nil }
        let memberships = app.memberships.map {
            VerifiedSession.Membership(
                membershipId: $0.id, schoolId: $0.schoolId, role: $0.role, timeZone: zones[$0.id] ?? .current
            )
        }
        return VerifiedSession(token: session.token, verifiedTokenFingerprint: fingerprint, accountKey: key, memberships: memberships)
    }

    // MARK: Sign-out (research R4, FR-007)

    /// `AppModel.beforeSignOut`: with unsent marks the person chooses between sending them first and
    /// deleting them; false cancels the sign-out. When it goes on, the account's offline data is wiped.
    func confirmSignOut() async -> Bool {
        guard let key = app?.accountKey else { return true }
        let work = await store.unsentRegisters(key)
        if work.isEmpty {
            await store.signOut(key)
            return true
        }
        signOutPrompt = SignOutPrompt(work: work)
        return await withCheckedContinuation { decision = $0 }
    }

    /// "Send": tries to deliver every unsent register; the sign-out goes on only when nothing is left.
    func sendBeforeSignOut() async {
        guard let key = app?.accountKey, signOutPrompt != nil else { return }
        signOutPrompt?.sending = true
        await engine.sendPending()
        let left = await store.unsentRegisters(key)
        if left.isEmpty {
            await finishSignOut(proceed: true, key: key)
        } else {
            signOutPrompt = SignOutPrompt(work: left, sending: false, stillUnsent: true)
        }
    }

    /// "Delete them and sign out".
    func discardAndSignOut() async {
        guard let key = app?.accountKey, signOutPrompt != nil else { return }
        await finishSignOut(proceed: true, key: key)
    }

    func cancelSignOut() {
        decision?.resume(returning: false)
        decision = nil
        signOutPrompt = nil
    }

    private func finishSignOut(proceed: Bool, key: String) async {
        if proceed { await store.signOut(key) }
        signOutPrompt = nil
        decision?.resume(returning: proceed)
        decision = nil
    }

    // MARK: What screens ask

    /// The scope of the signed-in school and role; nil outside a school or without a verified account.
    var scope: OfflineScope? { app?.context?.scope }

    /// Unsent marks under memberships this account no longer holds (ended role or cover): only which
    /// register they belong to, never names (004 R4).
    func endedRoleWork() async -> [UnsentWork] {
        guard let app, let key = app.accountKey else { return [] }
        return await store.endedRoles(key, membershipIds: Set(app.memberships.map(\.id)))
    }

    func discardEndedRole(_ membershipId: String) async {
        guard let key = app?.accountKey else { return }
        await store.deleteMembership(key, membershipId: membershipId)
        stateRevision += 1
    }

    private func delivered() {
        deliveredRevision += 1
        stateRevision += 1
    }

    func registersChanged() {
        contentRevision += 1
        stateRevision += 1
    }

    /// Marks are waiting on this phone: send them soon, in the background too.
    func marksWaiting() {
        BackgroundRefresh.schedule(pendingWork: true)
    }
}
