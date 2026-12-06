import Foundation
import OpenAPIRuntime
import Testing
import Demo010
import Workspace001
@testable import Manbitna

/// Contract tests call a running devserver (research R16). Without `MANBITNA_TEST_API_URL` the suites
/// below are skipped through `.enabled(if:)`, so a plain `xcodebuild test` still passes.
///
/// ```sh
/// url=$(ios/scripts/devserver.sh demo 8797)            # or: fixtures 8798
/// MANBITNA_TEST_API_URL=$url ios/scripts/xcb.sh test -only-testing:ManbitnaTests/ContractTests
/// MANBITNA_TEST_API_URL=$url MANBITNA_TEST_MODE=fixtures ios/scripts/xcb.sh test -only-testing:ManbitnaTests/ContractFixturesTests
/// ```
enum ContractServer {
    enum Mode: String, Sendable {
        /// Demo school (010): signs in through `/demo/enter`.
        case demo
        /// The two fixture schools, Sidr and Nour: signs in by one-time email code, read from `/dev/outbox`.
        case fixtures
    }

    /// The API base (`…/api/v1`). `MANBITNA_TEST_API_URL` may name the server with or without that path.
    static let baseURL: URL? = {
        guard var raw = ProcessInfo.processInfo.environment["MANBITNA_TEST_API_URL"]?
            .trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else { return nil }
        while raw.hasSuffix("/") { raw.removeLast() }
        if !raw.hasSuffix("/api/v1") { raw += "/api/v1" }
        return URL(string: raw)
    }()

    /// `MANBITNA_TEST_MODE` (`demo`, the default, or `fixtures`) says which devserver the URL points at.
    static let mode: Mode = ProcessInfo.processInfo.environment["MANBITNA_TEST_MODE"]
        .flatMap { Mode(rawValue: $0.lowercased()) } ?? .demo

    static var isConfigured: Bool { baseURL != nil }
    static var isDemo: Bool { isConfigured && mode == .demo }
    static var isFixtures: Bool { isConfigured && mode == .fixtures }

    /// The server root (`http://localhost:8797`), where `/dev/outbox` lives.
    static var origin: URL {
        baseURL!.deletingLastPathComponent().deletingLastPathComponent()
    }
}

/// A bearer token as the app holds it after sign-in.
struct StaticCredentials: APICredentials {
    var token: String?
    var languageCode: String? = "en"

    func bearerToken() async -> String? { token }
    func language() async -> String? { languageCode }
    func sessionRejected() async {}
}

/// A signed-in person: the client to call with, and the membership to use for `/m/{membershipId}/…`.
struct ContractSession: Sendable {
    let api: API
    let token: String
    let membershipId: String
}

/// The fixture people of `tools/seed` (`seed fixtures --with-attendance`), by school.
enum FixturePerson: String, CaseIterable, Sendable {
    case sidrDirector = "director@sidr.example.test"
    /// Teacher in Sidr (and guardian there, with a second membership).
    case amina = "amina@example.test"
    case nourDirector = "director@nour.example.test"
    /// Teacher in Nour and member of Sidr: one account in both schools.
    case yusuf = "yusuf@example.test"

    var email: String { rawValue }

    /// `tools/seed` `ids::MEMBERSHIP_*`.
    var membershipId: String {
        switch self {
        case .sidrDirector: "01930000-0000-7000-8000-000000003001"
        case .amina: "01930000-0000-7000-8000-000000003002"
        case .nourDirector: "01930000-0000-7000-8000-000000003011"
        case .yusuf: "01930000-0000-7000-8000-000000003012"
        }
    }
}

struct ContractError: Error, CustomStringConvertible {
    let description: String
}

/// Names what the server sent that the contract does not allow: for a decoding failure, the field.
func describeFailure(_ error: any Error) -> String {
    if let e = error as? ClientError {
        return "\(describeFailure(e.underlyingError)) [\(e.operationID), \(e.causeDescription)]"
    }
    if let e = error as? DecodingError {
        func path(_ c: DecodingError.Context) -> String {
            c.codingPath.map(\.stringValue).joined(separator: ".")
        }
        switch e {
        case .keyNotFound(let key, let c): return "missing field '\(key.stringValue)' at '\(path(c))'"
        case .typeMismatch(let type, let c): return "field '\(path(c))' is not a \(type): \(c.debugDescription)"
        case .valueNotFound(let type, let c): return "field '\(path(c))' is null, expected \(type)"
        case .dataCorrupted(let c): return "field '\(path(c))' is invalid: \(c.debugDescription)"
        @unknown default: return "\(e)"
        }
    }
    if let e = error as? APIProblem { return "HTTP \(e.status) \(e.code) \(e.title)" }
    return "\(error)"
}

/// Runs one read; a failure (a decoding mismatch, an undocumented status) is recorded against
/// `operation` and rethrown, never swallowed.
@discardableResult
func read<T: Sendable>(
    _ operation: String, sourceLocation: SourceLocation = #_sourceLocation,
    _ call: () async throws -> T
) async throws -> T {
    do { return try await call() } catch {
        Issue.record("\(operation): \(describeFailure(error))", sourceLocation: sourceLocation)
        throw error
    }
}

/// Signing in against the devserver. Sessions are kept for the run: a fixture person asks for a
/// sign-in code once.
actor ContractHarness {
    static let shared = ContractHarness()

    private var fixtureSessions: [String: Task<ContractSession, any Error>] = [:]

    private func client(token: String?) -> API {
        API(baseURL: ContractServer.baseURL!, credentials: StaticCredentials(token: token), session: Self.session)
    }

    /// The app's 20 s request limit suits a phone, not a 3-core CI runner building a demo copy (often
    /// more than 20 s there): the tests wait up to two minutes for one answer.
    private static let session: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.timeoutIntervalForRequest = 120
        c.timeoutIntervalForResource = 180
        c.httpCookieStorage = nil
        c.urlCache = nil
        return URLSession(configuration: c)
    }()

    /// Entering the demo makes a visitor copy of the school (seconds on a laptop), and a persona change
    /// inside a copy revokes the previous session. So each persona enters a copy of its own, one after
    /// the other: concurrent tests would otherwise make several at once and time out.
    private var demoSessions: [String: Task<ContractSession, any Error>] = [:]
    private var lastDemoEntry: Task<Void, Never>?

    /// A demo persona (`/demo/enter`, 010), signed in to a visitor copy of its own.
    func demo(_ persona: Demo010.Components.Schemas.PersonaKey) async throws -> ContractSession {
        if let existing = demoSessions[persona.rawValue] { return try await existing.value }
        let previous = lastDemoEntry
        let task = Task {
            await previous?.value
            return try await self.enterDemo(persona)
        }
        demoSessions[persona.rawValue] = task
        lastDemoEntry = Task { _ = try? await task.value }
        return try await task.value
    }

    /// A visitor copy no other test shares, for a write that can happen only once in a copy (the school
    /// seeds one family question, one open import): entered in turn like the cached ones.
    func freshDemo(_ persona: Demo010.Components.Schemas.PersonaKey) async throws -> ContractSession {
        let previous = lastDemoEntry
        let task = Task {
            await previous?.value
            return try await self.enterDemo(persona)
        }
        lastDemoEntry = Task { _ = try? await task.value }
        return try await task.value
    }

    private func enterDemo(_ persona: Demo010.Components.Schemas.PersonaKey) async throws -> ContractSession {
        let anonymous = client(token: nil)
        let entered = try await read("enterDemo(\(persona.rawValue))") {
            try await anonymous.demo.enterDemo(body: .json(.init(persona: persona))).ok.body.json
        }
        return ContractSession(
            api: client(token: entered.sessionToken), token: entered.sessionToken, membershipId: entered.membershipId
        )
    }

    /// A fixture person, signing in by email code (`requestSignInCode`, `/dev/outbox`, `verifySignInCode`).
    func fixture(_ person: FixturePerson) async throws -> ContractSession {
        if let existing = fixtureSessions[person.email] { return try await existing.value }
        let task = Task { try await self.signIn(person) }
        fixtureSessions[person.email] = task
        return try await task.value
    }

    private func signIn(_ person: FixturePerson) async throws -> ContractSession {
        let anonymous = client(token: nil)
        let before = try await DevOutbox.codes(to: person.email).count
        try await read("requestSignInCode(\(person.email))") {
            _ = try await anonymous.workspace.requestSignInCode(body: .json(.init(email: person.email))).accepted
        }
        let code = try await DevOutbox.code(to: person.email, after: before)
        let verified = try await read("verifySignInCode(\(person.email))") {
            try await anonymous.workspace.verifySignInCode(
                body: .json(.init(email: person.email, code: code, deviceLabel: "contract-tests"))
            ).ok.body.json
        }
        return ContractSession(
            api: client(token: verified.token), token: verified.token, membershipId: person.membershipId
        )
    }
}

/// The devserver's dev mailer, as `tests/e2e/auth/support.ts` `mailTo` reads it.
enum DevOutbox {
    private struct Mail: Decodable { let to: String; let text: String }

    /// Every six-digit code mailed to `email`, oldest first.
    static func codes(to email: String) async throws -> [String] {
        let url = ContractServer.origin.appendingPathComponent("dev/outbox")
        let (data, response) = try await URLSession.shared.data(from: url)
        guard (response as? HTTPURLResponse)?.statusCode == 200 else {
            throw ContractError(description: "GET /dev/outbox did not answer 200: this is not a non-demo devserver")
        }
        let regex = try Regex(#"\b(\d{6})\b"#)
        return try JSONDecoder().decode([Mail].self, from: data).compactMap { mail in
            guard mail.to == email, let hit = mail.text.firstMatch(of: regex) else { return nil }
            return hit.output[1].substring.map(String.init)
        }
    }

    /// The newest code once more than `count` have been mailed to `email`.
    static func code(to email: String, after count: Int) async throws -> String {
        for _ in 0..<50 {
            let all = try await codes(to: email)
            if all.count > count, let last = all.last { return last }
            try await Task.sleep(for: .milliseconds(100))
        }
        throw ContractError(description: "no sign-in code mailed to \(email) within 5 s")
    }
}
