#if DEMO
import Demo010
import Foundation
import Observation
import Security
import os

// Port of Android `demo/DemoViewModel.kt` for the entrance and role picker (feature 017 T027, parity P06;
// 010 US1, FR-004, FR-005). The demo bar, mailbox and start over (T073) add their calls to `DemoService`
// and their state here; the visit token already lives in `DemoVisitStoring`.
// Everything here compiles only in the `Demo` configuration (FR-030).

/// What `POST /demo/enter` gave: the person is signed in to a persona of the visitor's copy. The app root
/// stores the session like any other sign-in; the visit token and persona are kept here, in `DemoVisitStoring`.
struct DemoEntry: Sendable, Equatable {
    let sessionToken: String
    let visitToken: String
    let membershipId: String
    let persona: String
}

/// A role a visitor can enter as (`GET /demo/personas`), already worded in the request language.
struct DemoPersona: Sendable, Equatable, Identifiable {
    let key: String
    let name: String
    let role: String
    let summary: String

    var id: String { key }
}

/// The calls the entrance needs. `APIDemoService` is the real one; tests pass a stub.
protocol DemoService: Sendable {
    func personas() async throws(APIError) -> [DemoPersona]
    /// `visitToken` is sent as `X-Demo-Visit` so the visitor returns to their own copy.
    func enter(persona: String, visitToken: String?) async throws(APIError) -> DemoEntry
}

struct APIDemoService: DemoService {
    let api: API

    func personas() async throws(APIError) -> [DemoPersona] {
        let answer = try await API.run { try await api.demo.listDemoPersonas().ok.body.json }
        return answer.personas.map {
            DemoPersona(key: $0.key.rawValue, name: $0.name, role: $0.role, summary: $0.description)
        }
    }

    func enter(persona: String, visitToken: String?) async throws(APIError) -> DemoEntry {
        guard let key = Components.Schemas.PersonaKey(rawValue: persona) else {
            throw .problem(APIProblem(status: 422, code: "demo_unknown_persona", title: "", errors: nil))
        }
        let session = try await API.run {
            try await api.demo.enterDemo(
                headers: .init(xDemoVisit: visitToken),
                body: .json(.init(persona: key, client: .ios))
            ).ok.body.json
        }
        return DemoEntry(
            sessionToken: session.sessionToken,
            visitToken: session.visitToken,
            membershipId: session.membershipId,
            persona: session.persona.rawValue
        )
    }
}

// MARK: - Visit token

/// The visitor's copy of the demo school, as the phone remembers it (`X-Demo-Visit`).
struct DemoVisit: Codable, Equatable, Sendable {
    let token: String
    let persona: String
}

protocol DemoVisitStoring: Sendable {
    func load() throws -> DemoVisit?
    func save(_ visit: DemoVisit) throws
    func clear() throws
}

/// The visit token is the key to the visitor's copy, so it is kept like the session: one Keychain item,
/// readable after the first unlock, never in backups. `ReinstallWipe.appServices` must list `defaultService`.
struct KeychainDemoVisitStore: DemoVisitStoring {
    static let defaultService = "com.manbitna.app.demo-visit"
    private static let account = "visit"

    let service: String

    init(service: String = KeychainDemoVisitStore.defaultService) {
        self.service = service
    }

    private var identity: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: Self.account,
        ]
    }

    func load() throws -> DemoVisit? {
        var query = identity
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess else { throw SessionStoreError.keychain(status) }
        guard let data = result as? Data, let visit = try? JSONDecoder().decode(DemoVisit.self, from: data) else {
            try clear()
            return nil
        }
        return visit
    }

    func save(_ visit: DemoVisit) throws {
        let data = try JSONEncoder().encode(visit)
        let updated = SecItemUpdate(
            identity as CFDictionary,
            [
                kSecValueData as String: data,
                kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
            ] as CFDictionary
        )
        if updated == errSecSuccess { return }
        guard updated == errSecItemNotFound else { throw SessionStoreError.keychain(updated) }

        var item = identity
        item[kSecValueData as String] = data
        item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let added = SecItemAdd(item as CFDictionary, nil)
        guard added == errSecSuccess else { throw SessionStoreError.keychain(added) }
    }

    func clear() throws {
        let status = SecItemDelete(identity as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw SessionStoreError.keychain(status)
        }
    }
}

/// For tests and previews: nothing touches the Keychain.
final class InMemoryDemoVisitStore: DemoVisitStoring {
    private let storage: OSAllocatedUnfairLock<DemoVisit?>

    init(_ visit: DemoVisit? = nil) {
        storage = OSAllocatedUnfairLock(initialState: visit)
    }

    func load() throws -> DemoVisit? { storage.withLock { $0 } }
    func save(_ visit: DemoVisit) throws { storage.withLock { $0 = visit } }
    func clear() throws { storage.withLock { $0 = nil } }
}

// MARK: - What the screen says

/// The words of a banner: a Fluent id the screen words in the app's language, or the demo school's own
/// localised sentence. Never exception text, which can carry a network address (015 FR-039).
enum DemoMessage: Equatable, Sendable {
    case fluent(String)
    case sentence(String)
}

struct DemoNotice: Equatable, Sendable {
    let message: DemoMessage
    /// An error is announced at once; a hint (the copy ended, a copy to continue) is not an error.
    let isError: Bool
}

// MARK: - Model

@MainActor
@Observable
final class DemoModel {
    enum Phase: Equatable {
        case loading
        case ready
        /// The persona list could not be read; the notice says why and the screen offers a retry.
        case failed
    }

    private(set) var phase: Phase = .loading
    private(set) var personas: [DemoPersona] = []
    private(set) var notice: DemoNotice?
    /// The persona being entered, while the request runs.
    private(set) var entering: String?
    /// The phone holds a visit token: entering returns to that copy (US1).
    private(set) var hasCopy = false
    /// The persona the person last entered as; the later role picker marks it.
    private(set) var activePersona: String?

    var isBusy: Bool { entering != nil }

    private let service: any DemoService
    private let visits: any DemoVisitStoring
    private let onEntered: @MainActor (DemoEntry) -> Void

    init(
        service: any DemoService,
        visits: any DemoVisitStoring = KeychainDemoVisitStore(),
        onEntered: @escaping @MainActor (DemoEntry) -> Void
    ) {
        self.service = service
        self.visits = visits
        self.onEntered = onEntered
        refreshVisit()
    }

    /// Reads the roles. With `showProgress` false (a language change) the list stays while it is re-read.
    func load(showProgress: Bool = true) async {
        refreshVisit()
        if phase == .failed { notice = nil }
        if showProgress || phase != .ready { phase = .loading }
        do {
            let list = try await service.personas()
            guard !Task.isCancelled else { return }
            personas = list
            phase = .ready
        } catch {
            guard !Task.isCancelled else { return }
            if personas.isEmpty { phase = .failed } else { phase = .ready }
            notice = Self.describe(error)
        }
    }

    /// Enters the demo school as `key`. On success the visit is remembered and `onEntered` runs; a refusal
    /// leaves the picker as it was, with a sentence.
    func enter(_ key: String) async {
        guard !isBusy else { return }
        entering = key
        notice = nil
        defer { entering = nil }
        do {
            let entry = try await service.enter(persona: key, visitToken: (try? visits.load())?.token)
            // The copy is still reachable without a stored token (it only expires), so a failed write is not fatal.
            try? visits.save(DemoVisit(token: entry.visitToken, persona: entry.persona))
            hasCopy = true
            activePersona = entry.persona
            onEntered(entry)
        } catch {
            if case .problem(let problem) = error, problem.code == "demo_copy_ended" {
                try? visits.clear()
                hasCopy = false
                activePersona = nil
            }
            notice = Self.describe(error)
        }
    }

    func dismissNotice() {
        notice = nil
    }

    private func refreshVisit() {
        let visit = try? visits.load()
        hasCopy = visit != nil
        activePersona = visit?.persona
    }

    /// What the screen may say about a failed request (015 FR-039): the demo codes in the app's language, the
    /// school's own sentence for a request it refused for a reason the person can fix, else only the kind of
    /// failure. An answer that is not a problem document (a Wi-Fi sign-in page) has the `http_` code and is
    /// not the school's sentence.
    nonisolated static func describe(_ error: APIError) -> DemoNotice {
        switch error {
        case .transport(.offline): return failure("offline-issue-offline")
        case .transport(.timeout): return failure("offline-issue-timeout")
        case .transport(.unrecognized): return failure("offline-issue-unrecognized")
        case .unauthenticated: return failure("android-failure-session")
        case .problem(let problem):
            switch problem.code {
            case "demo_busy": return failure("demo-entrance-busy")
            case "demo_rate_limited": return failure("demo-entrance-limited")
            case "demo_unknown_persona": return failure("demo-entrance-unknown")
            case "demo_copy_ended": return DemoNotice(message: .fluent("demo-entrance-ended"), isError: false)
            default: break
            }
            if problem.code.hasPrefix("http_") { return failure("offline-issue-unrecognized") }
            let title = problem.title.trimmingCharacters(in: .whitespacesAndNewlines)
            if (400..<500).contains(problem.status), problem.status != 401, problem.status != 403, !title.isEmpty {
                return DemoNotice(message: .sentence(title), isError: true)
            }
            switch problem.status {
            case 401: return failure("android-failure-session")
            case 403: return failure("android-failure-denied")
            case 500...: return failure("offline-issue-server")
            default: return failure("android-failure-other")
            }
        }
    }

    private nonisolated static func failure(_ id: String) -> DemoNotice {
        DemoNotice(message: .fluent(id), isError: true)
    }
}
#endif
