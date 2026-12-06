import Attendance004
import Foundation
import HTTPTypes
import Network
import OpenAPIRuntime
import OpenAPIURLSession
import os

// Offline-first register sync (feature 017 research R4, R6; 004 R3; 015 FR-024, FR-025, FR-031),
// ported from Android `attendance/sync/SyncEngine.kt`, `OfflineRegisters.kt` and `RegisterWorkers.kt`.

/// The school's last confirmation of the signed-in session (Android `SyncEnvironment` with the
/// parts of `VerifiedIdentity` sending needs): marks are sent only with this token, only for this
/// account, and only under memberships the school confirmed.
struct VerifiedSession: Sendable, Equatable {
    struct Membership: Sendable, Equatable {
        var membershipId: String
        var schoolId: String
        var role: String
        /// The school's timezone (prefetch dates are school-local).
        var timeZone: TimeZone
    }

    /// The current bearer token.
    var token: String
    /// `tokenFingerprint` of the token the school verified; must match `token`.
    var verifiedTokenFingerprint: String
    var accountKey: String
    var memberships: [Membership]

    var membershipIds: Set<String> { Set(memberships.map(\.membershipId)) }

    /// Verified for this very token (a new sign-in not checked yet is not).
    var isCurrent: Bool { !token.isEmpty && verifiedTokenFingerprint == tokenFingerprint(token) }

    /// Android `sendQueuedAsOwner`: the session the school verified, for the work's own account,
    /// still holding its membership.
    func owns(_ owner: OfflineScope) -> Bool {
        isCurrent && accountKey == owner.accountKey && membershipIds.contains(owner.membershipId)
    }
}

/// A failed register call: the `APIError`, plus the `roster_incomplete` details (004 `Problem.missing`,
/// `Problem.roster`) that `APIProblem` does not carry.
struct RegisterAPIFailure: Error, Sendable, Equatable {
    var error: APIError
    var missing: [String] = []
    var roster: [RosterPupil] = []
}

/// The three 004 calls the offline registers make, as one membership with an explicit token.
/// Tests use a stub; the app uses `LiveRegisterAPI`.
protocol RegisterSyncAPI: Sendable {
    /// `POST /m/{membershipId}/sessions/{sessionId}/register/sync`.
    func syncRegister(membershipId: String, sessionId: String, body: SyncBody, token: String) async throws(RegisterAPIFailure) -> SyncReceipt
    /// `GET /m/{membershipId}/sessions/{sessionId}/register`.
    func register(membershipId: String, sessionId: String, token: String) async throws(RegisterAPIFailure) -> RegisterSnapshot
    /// `GET /m/{membershipId}/registers/mine?from&to` (`to` exclusive).
    func myRegisters(membershipId: String, from: String, to: String, token: String) async throws(RegisterAPIFailure) -> [RegisterListing]
}

/// What a `sendPending()` did.
struct SendReport: Equatable, Sendable {
    /// Registers a send was attempted for.
    var attempted = 0
    /// Registers that still have work to retry later.
    var remaining = 0
    /// The session was refused (401): work waits for the same account to sign in again.
    var needsSignIn = false
}

/// Sends the 004 R3 batches of the verified account (one sender per register at a time) and
/// prefetches rosters (004 R4).
///
/// - A tap is stored at once (`RegisterStore.recordMark`). Each send first seals the open batch
///   into a draft batch (or, on submit, the submission), so drafts reach the school too. A sealed
///   batch never changes and is resent with the same `batch_id` until the school answers, across
///   restarts; batches of a register leave in the order they were sealed.
/// - The school's answer decides: acknowledged marks leave the phone; conflicts adopt the school's
///   mark; an incomplete submission puts its marks back and names the missing pupils; a register
///   submitted elsewhere turns them into proposed corrections; an expired sign-in keeps them for
///   the same account; a refusal keeps them until the owner confirms a discard. No answer, a
///   timeout or a server failure keeps the batch as is.
actor SyncEngine {
    /// Today and the next days: the next two teaching days over a two-day weekend (Android
    /// `PrefetchWorker.PREFETCH_DAYS`).
    static let prefetchDays = 4
    /// A roster fetched more recently than this is not fetched again.
    static let prefetchFresh: TimeInterval = 15 * 60
    /// At most this many rosters per prefetch (each is one request).
    static let prefetchLimit = 8
    /// Answers that mean "this register is no longer yours to send to".
    private static let accessEnded: Set<Int> = [403, 404, 410]

    let store: RegisterStore
    private let api: any RegisterSyncAPI
    private let session: @Sendable () async -> VerifiedSession?
    private let now: @Sendable () -> Date

    private var busy: Set<String> = []
    private var waiters: [String: [CheckedContinuation<Void, Never>]] = [:]
    private var monitor: NWPathMonitor?
    private var pathSatisfied: Bool?

    /// `session` returns the signed-in session as the school last verified it, nil when signed out.
    init(
        store: RegisterStore,
        api: any RegisterSyncAPI,
        session: @escaping @Sendable () async -> VerifiedSession?,
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.store = store
        self.api = api
        self.session = session
        self.now = now
    }

    // MARK: One register

    /// Sends the register's work as its owner (the register screen, after a tap or "send"). Sends
    /// nothing unless the verified session owns it; returns where its marks stand.
    @discardableResult
    func send(_ owner: OfflineScope, _ sessionId: String) async -> FlushOutcome {
        guard let env = await session(), env.owns(owner) else { return await store.outcome(owner, sessionId) }
        return await flush(owner, sessionId, token: env.token)
    }

    /// Seals the submission (with the open taps) and sends it at once.
    @discardableResult
    func submit(_ owner: OfflineScope, _ sessionId: String, rosterIds: [String], baseRevision: Int?,
                lateReason: String? = nil) async throws -> FlushOutcome {
        await lock(owner, sessionId)
        defer { unlock(owner, sessionId) }
        try await store.seal(owner, sessionId, submit: rosterIds, baseRevision: baseRevision, lateReason: lateReason)
        guard let env = await session(), env.owns(owner) else { return await store.outcome(owner, sessionId) }
        return await flushLocked(owner, sessionId, token: env.token)
    }

    /// Where the register's marks stand, read from the phone.
    func state(_ owner: OfflineScope, _ sessionId: String) async -> FlushOutcome {
        await store.outcome(owner, sessionId)
    }

    /// The school refused this register to its owner on a read (403/404/410: an ended cover or
    /// role). The roster leaves the phone; queued and open marks become blocked work: never sent
    /// again, never deleted until the owner confirms a discard.
    func refused(_ owner: OfflineScope, _ sessionId: String, code: String) async {
        await lock(owner, sessionId)
        defer { unlock(owner, sessionId) }
        _ = try? await store.seal(owner, sessionId)
        _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.blockRemaining(.blocked, code: code) }
        try? await store.forgetRoster(owner, sessionId)
    }

    /// After the owner confirmed it: deletes every unsent mark and batch of the register.
    func discardConfirmed(_ owner: OfflineScope, _ sessionId: String) async throws {
        await lock(owner, sessionId)
        defer { unlock(owner, sessionId) }
        try await store.discard(owner, sessionId)
    }

    // MARK: Everything pending

    /// Sends every register of the verified account's confirmed memberships that has work (004 R4):
    /// called when the app becomes active, when a usable network path appears and from the
    /// background refresh task.
    @discardableResult
    func sendPending() async -> SendReport {
        var report = SendReport()
        guard let env = await session(), env.isCurrent else { return report }
        for ref in await store.queued(env.accountKey, membershipIds: env.membershipIds) {
            if Task.isCancelled { break }
            guard env.owns(ref.owner) else { continue }
            report.attempted += 1
            let outcome = await flush(ref.owner, ref.sessionId, token: env.token)
            if outcome.indicator == .needsSignIn {
                report.needsSignIn = true
                break
            }
            if outcome.retryable { report.remaining += 1 }
        }
        return report
    }

    /// The school confirmed the signed-in session (sign-in, context refresh): drops what must not
    /// stay, releases work an expired sign-in held back for this same account, sends it, and
    /// returns the unsent work of memberships that ended (send-or-discard, 004 R4).
    @discardableResult
    func onVerified() async -> [UnsentWork] {
        guard let env = await session(), env.isCurrent else { return [] }
        let verified = await store.onVerified(env.accountKey, membershipIds: env.membershipIds)
        await sendPending()
        return verified.endedRoles
    }

    // MARK: Prefetch (004 R4)

    /// Lists the verified teacher's registers from today to the day after the next two teaching
    /// days and caches each open one's roster, so it can be opened later without a connection.
    func prefetch() async {
        guard let env = await session(), env.isCurrent else { return }
        for m in env.memberships where m.role == "teacher" {
            if Task.isCancelled { return }
            let owner = OfflineScope(accountKey: env.accountKey, schoolId: m.schoolId, membershipId: m.membershipId, role: m.role)
            let (from, to) = Self.prefetchRange(now: now(), timeZone: m.timeZone)
            let items: [RegisterListing]
            do throws(RegisterAPIFailure) {
                items = try await api.myRegisters(membershipId: m.membershipId, from: from, to: to, token: env.token)
            } catch {
                // No connection or no access now: the next run (or opening the app) tries again.
                continue
            }
            try? await store.cacheList(items, owner: owner)
            await prefetchRosters(owner, items, token: env.token)
        }
    }

    /// `[today, today + prefetchDays)` in the school's timezone, as `yyyy-MM-dd`.
    static func prefetchRange(now: Date, timeZone: TimeZone) -> (from: String, to: String) {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone
        let today = calendar.startOfDay(for: now)
        let end = calendar.date(byAdding: .day, value: prefetchDays, to: today) ?? today
        func day(_ d: Date) -> String {
            let c = calendar.dateComponents([.year, .month, .day], from: d)
            return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
        }
        return (day(today), day(end))
    }

    /// Caches the rosters of the open registers among `items` not fetched in the last minutes.
    /// Stops at the first failure to reach the school; a refused roster is forgotten.
    private func prefetchRosters(_ owner: OfflineScope, _ items: [RegisterListing], token: String) async {
        // A substitute's roster is never kept for offline use (cover can end at any time).
        let open = items.filter { $0.canWrite && !$0.cover && $0.status != "submitted" }.prefix(Self.prefetchLimit)
        for item in open {
            if Task.isCancelled { return }
            if let at = await store.cachedAt(owner, item.session.id), now().timeIntervalSince(at) < Self.prefetchFresh { continue }
            do throws(RegisterAPIFailure) {
                let view = try await api.register(membershipId: owner.membershipId, sessionId: item.session.id, token: token)
                try? await store.cacheView(view, owner: owner)
            } catch {
                if error.error.isRetryable || error.error == .unauthenticated { return }
                if case .problem(let p) = error.error, Self.accessEnded.contains(p.status) {
                    await refused(owner, item.session.id, code: p.code)
                }
            }
        }
    }

    // MARK: Send triggers (research R6)

    /// Sends pending work whenever a usable network path appears while the app runs.
    func startPathMonitoring() {
        guard monitor == nil else { return }
        let m = NWPathMonitor()
        m.pathUpdateHandler = { [weak self] path in
            guard let self else { return }
            let satisfied = path.status == .satisfied
            Task { await self.pathChanged(satisfied: satisfied) }
        }
        m.start(queue: DispatchQueue(label: "com.manbitna.app.registers.path"))
        monitor = m
    }

    func stopPathMonitoring() {
        monitor?.cancel()
        monitor = nil
        pathSatisfied = nil
    }

    /// A path update: sends once each time the path becomes usable. Returns whether it sent.
    @discardableResult
    func pathChanged(satisfied: Bool) async -> Bool {
        let was = pathSatisfied
        pathSatisfied = satisfied
        guard satisfied, was != true else { return false }
        await sendPending()
        return true
    }

    // MARK: The protocol

    private func key(_ owner: OfflineScope, _ sessionId: String) -> String { "\(owner.key)/\(sessionId)" }

    /// One sender per register in this process (screen, path trigger, background task).
    private func lock(_ owner: OfflineScope, _ sessionId: String) async {
        let k = key(owner, sessionId)
        if busy.contains(k) {
            await withCheckedContinuation { waiters[k, default: []].append($0) }
        } else {
            busy.insert(k)
        }
    }

    private func unlock(_ owner: OfflineScope, _ sessionId: String) {
        let k = key(owner, sessionId)
        if var queue = waiters[k], !queue.isEmpty {
            let next = queue.removeFirst()
            waiters[k] = queue.isEmpty ? nil : queue
            next.resume()
        } else {
            busy.remove(k)
        }
    }

    private func flush(_ owner: OfflineScope, _ sessionId: String, token: String) async -> FlushOutcome {
        await lock(owner, sessionId)
        defer { unlock(owner, sessionId) }
        return await flushLocked(owner, sessionId, token: token)
    }

    private struct Progress {
        var receivedAt: String?
        var schoolStatus: String?
        var conflicts: [SyncConflict] = []
        var missing: [String] = []
        var refusal: APIError?
    }

    /// Seals the open batch into a draft batch, sends the register's queued batches in order and
    /// returns where its marks stand. Marks an incomplete submission puts back are sent as a draft
    /// in the same call, so they reach the school before the teacher completes the register.
    private func flushLocked(_ owner: OfflineScope, _ sessionId: String, token: String) async -> FlushOutcome {
        var progress = Progress()
        for _ in 0..<2 {
            _ = try? await store.seal(owner, sessionId)
            if !(await sendQueued(owner, sessionId, token: token, progress: &progress)) { break }
        }
        var outcome = await store.outcome(owner, sessionId)
        outcome.receivedAt = progress.receivedAt ?? outcome.receivedAt
        outcome.conflicts = progress.conflicts
        outcome.missing = progress.missing
        outcome.lastProblem = progress.refusal
        outcome.schoolStatus = progress.schoolStatus ?? outcome.schoolStatus
        return outcome
    }

    /// Sends queued batches oldest first; true when an incomplete submission went back to the queue.
    private func sendQueued(_ owner: OfflineScope, _ sessionId: String, token: String, progress: inout Progress) async -> Bool {
        let batches = await store.register(owner, sessionId)?.sealedBatches ?? []
        for batch in batches {
            // An expired sign-in holds the queue: later batches wait so the order is kept.
            if batch.state == .needsSignIn { return false }
            guard batch.state == .queued else { continue }
            if Task.isCancelled { return false }
            await store.setSending(owner, sessionId, true)
            let answer: Result<SyncReceipt, RegisterAPIFailure>
            do throws(RegisterAPIFailure) {
                answer = .success(try await api.syncRegister(membershipId: owner.membershipId, sessionId: sessionId, body: batch.body, token: token))
            } catch {
                answer = .failure(error)
            }
            await store.setSending(owner, sessionId, false)
            let failure: RegisterAPIFailure
            switch answer {
            case .success(let receipt):
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in
                    var r = register ?? OfflineRegister(owner: owner, sessionId: sessionId)
                    r.acknowledge(batch.batchId, receipt: receipt)
                    register = r
                }
                progress.receivedAt = receipt.receivedAt
                progress.schoolStatus = receipt.register.status
                progress.conflicts += receipt.conflicts
                continue
            case .failure(let f):
                failure = f
            }
            // No answer, a timeout or a server failure: the school may have stored the batch, so
            // it is kept unchanged and sent again with the same id.
            if failure.error.isRetryable {
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.countAttempt(batch.batchId) }
                return false
            }
            progress.refusal = failure.error
            guard case .problem(let problem) = failure.error else {
                // 401: the session is gone; every queued batch of the account waits for the same
                // account to sign in again (research R4).
                await store.holdForSignIn(owner.accountKey)
                return false
            }
            switch problem.code {
            case _ where Self.accessEnded.contains(problem.status):
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.blockRemaining(.blocked, code: problem.code) }
                try? await store.forgetRoster(owner, sessionId)
                return false
            case "register_submitted":
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in
                    register?.blockRemaining(.superseded, code: problem.code)
                    register?.markSubmittedElsewhere()
                }
                return false
            case "session_cancelled":
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.blockRemaining(.blocked, code: problem.code) }
                return false
            case "roster_incomplete" where batch.isSubmit:
                // The school applied nothing (an incomplete submission is atomic).
                let roster = failure.roster
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.requeue(batch.batchId, schoolRoster: roster) }
                progress.missing = failure.missing
                return true
            default:
                // 423 correction_window_closed, 422 batch_id_reused, validation_failed…: kept, never
                // sent again, until the owner discards it.
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in
                    register?.setBatch(batch.batchId, state: .blocked, code: problem.code)
                }
            }
        }
        return false
    }
}

// MARK: - The live client

/// The 004 calls through the app's transport and `ManbitnaMiddleware` (bearer, `Accept-Language`,
/// problem details, `401` handling).
///
/// `syncRegister` and `register` send and read the JSON themselves: the generated `Attendance004`
/// types drop every `oneOf: [Mark, null]` property (`MarkOp.mark`, `RosterEntry.mark`,
/// `SyncResult.conflicts[].server_mark`), and a sync body without `mark` would clear every pupil
/// at the school. `myRegisters` has no such field and uses the generated client.
struct LiveRegisterAPI: RegisterSyncAPI {
    let baseURL: URL
    let credentials: any APICredentials
    let transport: any ClientTransport

    init(baseURL: URL = API.configuredBaseURL, credentials: any APICredentials, transport: (any ClientTransport)? = nil) {
        self.baseURL = baseURL
        self.credentials = credentials
        self.transport = transport ?? {
            let c = URLSessionConfiguration.ephemeral
            c.timeoutIntervalForRequest = 20
            c.timeoutIntervalForResource = 60
            c.waitsForConnectivity = false
            c.httpCookieStorage = nil
            c.urlCache = nil
            return URLSessionTransport(configuration: .init(session: URLSession(configuration: c)))
        }()
    }

    func syncRegister(membershipId: String, sessionId: String, body: SyncBody, token: String) async throws(RegisterAPIFailure) -> SyncReceipt {
        let data: Data
        do { data = try Self.wireBody(body) } catch { throw RegisterAPIFailure(error: .transport(.unrecognized)) }
        let path = "/m/\(Self.escape(membershipId))/sessions/\(Self.escape(sessionId))/register/sync"
        return try await call(.post, path, body: data, operationID: Attendance004.Operations.SyncRegister.id, token: token)
    }

    func register(membershipId: String, sessionId: String, token: String) async throws(RegisterAPIFailure) -> RegisterSnapshot {
        let path = "/m/\(Self.escape(membershipId))/sessions/\(Self.escape(sessionId))/register"
        return try await call(.get, path, body: nil, operationID: Attendance004.Operations.GetRegister.id, token: token)
    }

    func myRegisters(membershipId: String, from: String, to: String, token: String) async throws(RegisterAPIFailure) -> [RegisterListing] {
        let client = Attendance004.Client(
            serverURL: baseURL, configuration: Configuration(dateTranscoder: LenientISO8601()), transport: transport,
            middlewares: [ManbitnaMiddleware(credentials: PinnedCredentials(token: token, base: credentials))]
        )
        do {
            let output = try await client.listMyRegisters(path: .init(membershipId: membershipId), query: .init(from: from, to: to))
            guard case .ok(let ok) = output, case .json(let body) = ok.body else {
                throw RegisterAPIFailure(error: .transport(.unrecognized))
            }
            return body.items.map { item in
                RegisterListing(
                    session: RegisterSession(
                        id: item.session.id,
                        group: RegisterGroup(id: item.session.group.id, label: item.session.group.label),
                        sessionDate: item.session.sessionDate,
                        startTime: item.session.startTime,
                        endTime: item.session.endTime
                    ),
                    scope: item.scope.rawValue, status: item.status.rawValue, dueAt: WireTime.string(item.dueAt),
                    cover: item.cover, rosterSize: item.rosterSize, canWrite: item.canWrite
                )
            }
        } catch let failure as RegisterAPIFailure {
            throw failure
        } catch {
            throw RegisterAPIFailure(error: APIError.from(error))
        }
    }

    /// The sealed body as sent: keys sorted, so every retry sends the same bytes.
    static func wireBody(_ body: SyncBody) throws -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        return try encoder.encode(body)
    }

    private static func escape(_ id: String) -> String {
        id.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed.subtracting(CharacterSet(charactersIn: "/"))) ?? id
    }

    /// The body of an error answer, kept for the problem fields `APIProblem` does not decode.
    private final class ErrorBody: Sendable {
        let data = OSAllocatedUnfairLock<Data?>(initialState: nil)
    }

    private struct ProblemExtras: Decodable {
        var missing: [String]?
        var roster: [RosterPupil]?
    }

    private func call<T: Decodable>(_ method: HTTPRequest.Method, _ path: String, body: Data?, operationID: String,
                                    token: String) async throws(RegisterAPIFailure) -> T {
        var request = HTTPRequest(method: method, scheme: nil, authority: nil, path: path)
        if body != nil { request.headerFields[.contentType] = "application/json; charset=utf-8" }
        let middleware = ManbitnaMiddleware(credentials: PinnedCredentials(token: token, base: credentials))
        let errorBody = ErrorBody()
        let transport = transport
        do {
            let (response, responseBody) = try await middleware.intercept(
                request, body: body.map { HTTPBody($0) }, baseURL: baseURL, operationID: operationID
            ) { request, body, baseURL in
                let (response, responseBody) = try await transport.send(request, body: body, baseURL: baseURL, operationID: operationID)
                guard response.status.code >= 400 else { return (response, responseBody) }
                let data = if let responseBody { try await Data(collecting: responseBody, upTo: 64 * 1024) } else { Data() }
                errorBody.data.withLock { $0 = data }
                return (response, HTTPBody(data))
            }
            guard (200..<300).contains(response.status.code), let responseBody else {
                throw RegisterAPIFailure(error: .transport(.unrecognized))
            }
            let data = try await Data(collecting: responseBody, upTo: 1024 * 1024)
            // A cut or foreign body (a Wi-Fi sign-in page) is no answer: the batch is kept.
            guard let value = try? JSONDecoder().decode(T.self, from: data) else {
                throw RegisterAPIFailure(error: .transport(.unrecognized))
            }
            return value
        } catch let failure as RegisterAPIFailure {
            throw failure
        } catch {
            let apiError = APIError.from(error)
            var failure = RegisterAPIFailure(error: apiError)
            if case .problem = apiError, let data = errorBody.data.withLock({ $0 }),
               let extras = try? JSONDecoder().decode(ProblemExtras.self, from: data) {
                failure.missing = extras.missing ?? []
                failure.roster = extras.roster ?? []
            }
            throw failure
        }
    }
}

/// Sends exactly the token the school verified for the work's owner. A `401` ends the app's
/// session only while that is still the current token (a newer sign-in is left alone).
private struct PinnedCredentials: APICredentials {
    let token: String
    let base: any APICredentials

    func bearerToken() async -> String? { token }
    func language() async -> String? { await base.language() }
    func sessionRejected() async {
        if await base.bearerToken() == token { await base.sessionRejected() }
    }
}
