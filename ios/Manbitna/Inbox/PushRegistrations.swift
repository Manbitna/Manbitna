import CryptoKit
import Foundation
import Inbox005
import Observation
import OpenAPIRuntime
import UIKit
import UserNotifications

/// What the phone tells this app about notifications, as the inbox settings screen needs it (FR-019).
enum PushPermissionState: Equatable, Sendable {
    /// The system has not asked yet; asking is allowed.
    case notDetermined
    /// Refused, or turned off in the phone's settings: the system will not ask again.
    case denied
    /// Alerts may be shown (authorized, provisional or ephemeral).
    case allowed
}

/// The target material of one registration (005 `Device`). The demo build has no APNs variant at all
/// (FR-030): it can only register the fake `demo` kind, which stores the alert in the demo mailbox.
enum PushDevice: Equatable, Sendable {
    #if !DEMO
    /// `token` is the APNs device token as lowercase hex (`^[0-9a-f]{64,200}$`).
    case apns(token: String)
    #endif
    case demo

    /// SHA-256 of the token, hex: the only trace of it kept on the phone (data-model.md `tokenHash`).
    var tokenHash: String {
        #if DEMO
        Self.sha256Hex("")
        #else
        switch self {
        case .apns(let token): Self.sha256Hex(token)
        case .demo: Self.sha256Hex("")
        }
        #endif
    }

    private static func sha256Hex(_ value: String) -> String {
        SHA256.hash(data: Data(value.utf8)).map { String(format: "%02x", $0) }.joined()
    }
}

/// The two 005 calls registration needs, in plain types. `LivePushRegistrationAPI` talks to the
/// school; tests use a stub.
protocol PushRegistrationAPI: Sendable {
    /// `POST /m/{membershipId}/inbox/devices`; returns the `registrationId`.
    func register(membershipId: String, device: PushDevice, idempotencyKey: String) async throws(APIError) -> String
    /// `DELETE /m/{membershipId}/inbox/devices/{registrationId}`.
    func revoke(membershipId: String, registrationId: String, idempotencyKey: String) async throws(APIError)
}

struct LivePushRegistrationAPI: PushRegistrationAPI {
    let api: API

    func register(membershipId: String, device: PushDevice, idempotencyKey: String) async throws(APIError) -> String {
        let body: Inbox005.Components.Schemas.Device
        #if DEMO
        body = .case4(.init(kind: "demo"))
        #else
        switch device {
        case .apns(let token): body = .case3(.init(kind: "apns", token: token))
        case .demo: body = .case4(.init(kind: "demo"))
        }
        #endif
        return try await API.run {
            try await api.inbox.registerInboxDevice(
                path: .init(membershipId: membershipId),
                headers: .init(idempotencyKey: idempotencyKey),
                body: .json(body)
            ).created.body.json.registrationId
        }
    }

    func revoke(membershipId: String, registrationId: String, idempotencyKey: String) async throws(APIError) {
        _ = try await API.run {
            try await api.inbox.revokeInboxDevice(
                path: .init(membershipId: membershipId, registrationId: registrationId),
                headers: .init(idempotencyKey: idempotencyKey)
            ).noContent
        }
    }
}

/// The phone's side of notifications, behind a protocol so tests need neither the system prompt nor
/// a real APNs round trip.
@MainActor
protocol PushSystem {
    func authorizationState() async -> PushPermissionState
    /// Shows the system prompt (once only; later calls return the earlier answer).
    func requestAuthorization() async -> Bool
    /// Asks iOS for a device token; the answer arrives at `PushRegistrations.didReceiveDeviceToken`.
    func registerForRemoteNotifications()
    func openSystemSettings()
}

@MainActor
struct LivePushSystem: PushSystem {
    func authorizationState() async -> PushPermissionState {
        switch await UNUserNotificationCenter.current().notificationSettings().authorizationStatus {
        case .authorized, .provisional, .ephemeral: .allowed
        case .denied: .denied
        case .notDetermined: .notDetermined
        @unknown default: .denied
        }
    }

    func requestAuthorization() async -> Bool {
        (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])) ?? false
    }

    func registerForRemoteNotifications() {
        #if !DEMO
        UIApplication.shared.registerForRemoteNotifications()
        #endif
    }

    /// This app's page in the Settings app, where notifications can be turned back on (FR-019).
    func openSystemSettings() {
        guard let url = URL(string: UIApplication.openNotificationSettingsURLString) else { return }
        UIApplication.shared.open(url)
    }
}

/// What one `enable` came to.
enum PushEnableResult: Equatable, Sendable {
    case enabled
    /// The person refused, or alerts are off in the phone's settings (FR-019): the inbox still works.
    case permissionDenied
    /// No device token came in time (no network to Apple, or a simulator without push).
    case unavailable
}

/// Device registration for school alerts (005, 017 research R7, FR-016, FR-019). One instance per
/// signed-in session: `scope` is the session fingerprint, so a second account on the phone has its
/// own registrations and a sign-out removes exactly these.
///
/// What it keeps in `UserDefaults` per membership is `data-model.md` `PushRegistration`: the
/// `registrationId`, the SHA-256 of the token and `registeredAt`. The token itself is never stored.
/// Alerts are opt-in per membership and the permission prompt only ever appears from `enable` or the
/// first `inboxOpened`, never at launch.
@Observable @MainActor
final class PushRegistrations {
    /// What is stored for one membership (data-model.md `PushRegistration`).
    struct Record: Codable, Equatable, Sendable {
        var registrationId: String
        var tokenHash: String
        var registeredAt: Date
    }

    /// The server keeps a registration 30 days; the app renews it when older than a day (R7).
    static let renewalInterval: TimeInterval = 24 * 3600
    static let defaultTokenTimeout: Duration = .seconds(12)

    /// For the inbox settings screen. Always `allowed` in the demo build, which never asks.
    private(set) var permissionState: PushPermissionState
    /// Memberships of this session with a stored registration; changes with `enable` and `disable`.
    private(set) var enrolledMembershipIds: Set<String> = []

    @ObservationIgnored private let api: any PushRegistrationAPI
    @ObservationIgnored private let system: any PushSystem
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let storageKey: String
    @ObservationIgnored private let now: () -> Date
    @ObservationIgnored private let makeKey: () -> String
    @ObservationIgnored private let tokenTimeout: Duration
    @ObservationIgnored private var deviceToken: String?
    @ObservationIgnored private var tokenWaiters: [UUID: CheckedContinuation<String?, Never>] = [:]
    @ObservationIgnored private var tail: Task<Void, Never>?

    init(
        scope: String,
        api: any PushRegistrationAPI,
        system: any PushSystem = LivePushSystem(),
        defaults: UserDefaults = .standard,
        now: @escaping () -> Date = Date.init,
        makeKey: @escaping () -> String = { UUID().uuidString.lowercased() },
        tokenTimeout: Duration = PushRegistrations.defaultTokenTimeout
    ) {
        self.api = api
        self.system = system
        self.defaults = defaults
        self.storageKey = "com.manbitna.push.\(scope)"
        self.now = now
        self.makeKey = makeKey
        self.tokenTimeout = tokenTimeout
        #if DEMO
        permissionState = .allowed
        #else
        permissionState = .notDetermined
        #endif
        enrolledMembershipIds = Set(records().keys)
    }

    // MARK: Permission

    /// Reads the phone's current answer; call when the settings screen appears and when the app
    /// becomes active, since the person may have changed it in the Settings app.
    func refreshPermissionState() async {
        #if !DEMO
        permissionState = await system.authorizationState()
        #endif
    }

    /// The way to the system notification settings, offered after a refusal (FR-019).
    func openSystemSettings() {
        system.openSystemSettings()
    }

    func isEnrolled(_ membershipId: String) -> Bool {
        enrolledMembershipIds.contains(membershipId)
    }

    // MARK: Turning alerts on and off

    /// Turning notifications on for one membership: asks the system if it has not asked yet, gets the
    /// device token and registers it (kind `apns`, `demo` in the demo build).
    @discardableResult
    func enable(membershipId: String) async throws(APIError) -> PushEnableResult {
        try await serialized { await self.enableNow(membershipId) }.get()
    }

    /// The inbox was opened. The first time, while the system has never asked, this is the moment to
    /// ask (FR-016) and, if the person agrees, register. Afterwards it does nothing: a person who
    /// turned alerts off or refused is not asked again. Failures are left to the settings screen.
    func inboxOpened(membershipId: String) async {
        #if !DEMO
        await refreshPermissionState()
        guard permissionState == .notDetermined else { return }
        _ = try? await enable(membershipId: membershipId)
        #endif
    }

    /// Turning notifications off for one membership: revokes the registration, then forgets it.
    /// A registration the school no longer knows (`404`) counts as removed.
    func disable(membershipId: String) async throws(APIError) {
        try await serialized { await self.disableNow(membershipId) }.get()
    }

    // MARK: Renewal

    /// Call on each authenticated launch and when the app becomes active. Registers again when the
    /// token changed, the registration is older than a day, or the last attempt failed; revokes the
    /// registrations when alerts were turned off in the phone's settings. Best effort: failures are
    /// kept for the next call and never shown.
    func renewEnrolled() async {
        #if !DEMO
        _ = await serialized { await self.renewNow() }
        #endif
    }

    // MARK: Sign-out

    /// Sign-out: revokes every registration of this session at the school (call before the session
    /// is cleared, the calls need it), then forgets them. A revocation that fails is not retried:
    /// the school revokes a session's registrations when the session ends.
    func unregisterAll() async {
        _ = await serialized {
            for (membershipId, record) in self.records() {
                _ = try? await self.api.revoke(
                    membershipId: membershipId, registrationId: record.registrationId, idempotencyKey: self.makeKey()
                )
            }
            self.save([:])
            return Result<Void, APIError>.success(())
        }
    }

    // MARK: System callbacks

    /// `application(_:didRegisterForRemoteNotificationsWithDeviceToken:)`.
    func didReceiveDeviceToken(_ token: Data) {
        #if !DEMO
        let hex = token.map { String(format: "%02x", $0) }.joined()
        guard Self.isValidToken(hex) else { return finishWaiting(with: nil) }
        deviceToken = hex
        finishWaiting(with: hex)
        #endif
    }

    /// `application(_:didFailToRegisterForRemoteNotificationsWithError:)`.
    func didFailToRegister(_ error: any Error) {
        finishWaiting(with: nil)
    }

    nonisolated static func isValidToken(_ hex: String) -> Bool {
        (64...200).contains(hex.utf8.count) && hex.utf8.allSatisfy { ($0 >= 0x30 && $0 <= 0x39) || ($0 >= 0x61 && $0 <= 0x66) }
    }

    // MARK: Work (always inside `serialized`)

    private func enableNow(_ membershipId: String) async -> Result<PushEnableResult, APIError> {
        #if !DEMO
        await refreshPermissionState()
        if permissionState == .notDetermined {
            _ = await system.requestAuthorization()
            await refreshPermissionState()
        }
        guard permissionState == .allowed else { return .success(.permissionDenied) }
        #endif
        guard let device = await currentDevice() else { return .success(.unavailable) }
        do {
            try await register(membershipId, device)
            return .success(.enabled)
        } catch {
            return .failure(error)
        }
    }

    private func disableNow(_ membershipId: String) async -> Result<Void, APIError> {
        var all = records()
        var registrationId = all[membershipId]?.registrationId
        #if DEMO
        // The demo school keeps its own flag: with no record here, register to learn the id, then revoke.
        if registrationId == nil {
            do {
                registrationId = try await api.register(membershipId: membershipId, device: .demo, idempotencyKey: makeKey())
            } catch {
                return .failure(error)
            }
        }
        #endif
        guard let registrationId else { return .success(()) }
        do {
            try await api.revoke(membershipId: membershipId, registrationId: registrationId, idempotencyKey: makeKey())
        } catch {
            guard case .problem(let problem) = error, problem.status == 404 else { return .failure(error) }
        }
        all[membershipId] = nil
        save(all)
        return .success(())
    }

    private func renewNow() async -> Result<Void, APIError> {
        #if !DEMO
        guard !records().isEmpty else { return .success(()) }
        await refreshPermissionState()
        if permissionState == .denied {
            for membershipId in records().keys { _ = await disableNow(membershipId) }
            return .success(())
        }
        guard permissionState == .allowed, let token = await awaitToken() else { return .success(()) }
        let device = PushDevice.apns(token: token)
        for (membershipId, record) in records() {
            let due = record.tokenHash != device.tokenHash || now().timeIntervalSince(record.registeredAt) > Self.renewalInterval
            guard due else { continue }
            do {
                try await register(membershipId, device)
            } catch {
                markFailed(membershipId, error)
            }
        }
        #endif
        return .success(())
    }

    private func currentDevice() async -> PushDevice? {
        #if DEMO
        return .demo
        #else
        guard let token = await awaitToken() else { return nil }
        return .apns(token: token)
        #endif
    }

    private func register(_ membershipId: String, _ device: PushDevice) async throws(APIError) {
        let id = try await api.register(membershipId: membershipId, device: device, idempotencyKey: makeKey())
        var all = records()
        all[membershipId] = Record(registrationId: id, tokenHash: device.tokenHash, registeredAt: now())
        save(all)
    }

    /// A failed renewal is tried again at the next call: the record keeps its id but looks old.
    /// A membership the school refuses (`403`, `404`) no longer has alerts to renew.
    private func markFailed(_ membershipId: String, _ error: APIError) {
        var all = records()
        if case .problem(let problem) = error, problem.status == 403 || problem.status == 404 {
            all[membershipId] = nil
        } else {
            all[membershipId]?.registeredAt = .distantPast
        }
        save(all)
    }

    // MARK: Device token

    #if !DEMO
    private func awaitToken() async -> String? {
        if let deviceToken { return deviceToken }
        system.registerForRemoteNotifications()
        let id = UUID()
        let timeout = tokenTimeout
        return await withCheckedContinuation { continuation in
            tokenWaiters[id] = continuation
            Task {
                try? await Task.sleep(for: timeout)
                tokenWaiters.removeValue(forKey: id)?.resume(returning: nil)
            }
        }
    }
    #endif

    private func finishWaiting(with token: String?) {
        let waiting = tokenWaiters
        tokenWaiters = [:]
        for continuation in waiting.values { continuation.resume(returning: token) }
    }

    // MARK: Storage

    private func records() -> [String: Record] {
        guard let data = defaults.data(forKey: storageKey) else { return [:] }
        return (try? JSONDecoder().decode([String: Record].self, from: data)) ?? [:]
    }

    private func save(_ all: [String: Record]) {
        if all.isEmpty {
            defaults.removeObject(forKey: storageKey)
        } else if let data = try? JSONEncoder().encode(all) {
            defaults.set(data, forKey: storageKey)
        }
        enrolledMembershipIds = Set(all.keys)
    }

    /// One registration job at a time (Android takes a mutex): a renewal never races a toggle.
    private func serialized<T: Sendable>(_ work: @escaping @MainActor () async -> Result<T, APIError>) async -> Result<T, APIError> {
        let previous = tail
        let job = Task { @MainActor in
            await previous?.value
            return await work()
        }
        tail = Task { _ = await job.value }
        return await job.value
    }
}
