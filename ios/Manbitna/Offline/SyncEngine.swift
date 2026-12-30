import Attendance004
import Foundation
import Network
import OpenAPIRuntime
import OpenAPIURLSession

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

/// The three 004 calls the offline registers make, as one membership with an explicit token.
/// Tests use a stub; the app uses `LiveRegisterAPI`.
protocol RegisterSyncAPI: Sendable {
    /// `POST /m/{membershipId}/sessions/{sessionId}/register/sync`.
    func syncRegister(membershipId: String, sessionId: String, body: SyncBody, token: String) async throws(APIError) -> SyncReceipt
    /// `GET /m/{membershipId}/sessions/{sessionId}/register`.
    func register(membershipId: String, sessionId: String, token: String) async throws(APIError) -> RegisterSnapshot
    /// `GET /m/{membershipId}/registers/mine?from&to` (`to` exclusive).
    func myRegisters(membershipId: String, from: String, to: String, token: String) async throws(APIError) -> [RegisterListing]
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
///   mark and hold any submission behind them until the person has seen them (FR-026); an incomplete
///   submission puts its marks back and names the missing pupils; a register submitted elsewhere is
///   read again, marks equal to the school's leave the phone and the others become proposed
///   corrections (FR-030); an expired sign-in keeps them for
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

    /// 040 behaviour notes: the sync API's note call, when it has one.
    var noteAPI: (any BehaviourNoteSyncAPI)? { api as? any BehaviourNoteSyncAPI }

    private var busy: Set<String> = []
    private var waiters: [String: [CheckedContinuation<Void, Never>]] = [:]
    private var monitor: NWPathMonitor?
    private var pathSatisfied: Bool?
    /// Called each time the school answered for a register's marks, whatever sent them: open screens read again.
    private var onAnswered: (@Sendable () -> Void)?

    func whenAnswered(_ action: @escaping @Sendable () -> Void) { onAnswered = action }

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

    /// Seals the submission (with the open taps) and sends it at once; not when the school refused a change
    /// the person has not been shown (`seen`), which the outcome then names (FR-026).
    @discardableResult
    func submit(_ owner: OfflineScope, _ sessionId: String, rosterIds: [String], baseRevision: Int?,
                lateReason: String? = nil, seen: [SyncConflict] = []) async throws -> FlushOutcome {
        await lock(owner, sessionId)
        defer { unlock(owner, sessionId) }
        guard try await store.sealSubmission(owner, sessionId, rosterIds: rosterIds, baseRevision: baseRevision, lateReason: lateReason, seen: seen)
        else { return await store.outcome(owner, sessionId) }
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
            do throws(APIError) {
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
            do throws(APIError) {
                let view = try await api.register(membershipId: owner.membershipId, sessionId: item.session.id, token: token)
                try? await store.cacheView(view, owner: owner)
            } catch {
                if error.isRetryable || error == .unauthenticated { return }
                if case .problem(let p) = error, Self.accessEnded.contains(p.status) {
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
        await sendNotes(owner, sessionId, token: token) // 040 behaviour notes: after the marks (FR-003)
        var outcome = await store.outcome(owner, sessionId)
        outcome.receivedAt = progress.receivedAt ?? outcome.receivedAt
        outcome.missing = progress.missing
        outcome.lastProblem = progress.refusal
        outcome.schoolStatus = progress.schoolStatus ?? outcome.schoolStatus
        if progress.receivedAt != nil || progress.refusal != nil { onAnswered?() }
        return outcome
    }

    /// Sends queued batches oldest first; true when a submission went back to the queue as a draft.
    private func sendQueued(_ owner: OfflineScope, _ sessionId: String, token: String, progress: inout Progress) async -> Bool {
        let batches = await store.register(owner, sessionId)?.sealedBatches ?? []
        for batch in batches {
            // An expired sign-in holds the queue: later batches wait so the order is kept.
            if batch.state == .needsSignIn { return false }
            guard batch.state == .queued else { continue }
            if Task.isCancelled { return false }
            // A batch before this submission was refused a change: the person has not seen it, so the
            // register is not submitted. This batch never left the phone; its marks go as a draft.
            if batch.isSubmit, let refused = await store.register(owner, sessionId)?.conflicts, !refused.isEmpty {
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.requeue(batch.batchId, schoolRoster: []) }
                return true
            }
            await store.setSending(owner, sessionId, true)
            let answer: Result<SyncReceipt, APIError>
            do throws(APIError) {
                answer = .success(try await api.syncRegister(membershipId: owner.membershipId, sessionId: sessionId, body: batch.body, token: token))
            } catch {
                answer = .failure(error)
            }
            await store.setSending(owner, sessionId, false)
            let failure: APIError
            switch answer {
            case .success(let receipt):
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in
                    var r = register ?? OfflineRegister(owner: owner, sessionId: sessionId)
                    r.acknowledge(batch.batchId, receipt: receipt)
                    register = r
                }
                progress.receivedAt = receipt.receivedAt
                progress.schoolStatus = receipt.register.status
                continue
            case .failure(let f):
                failure = f
            }
            // No answer, a timeout or a server failure: the school may have stored the batch, so
            // it is kept unchanged and sent again with the same id.
            if failure.isRetryable {
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.countAttempt(batch.batchId) }
                return false
            }
            progress.refusal = failure
            guard case .problem(let problem) = failure else {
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
                var school: RegisterSnapshot?
                do throws(APIError) {
                    school = try await api.register(membershipId: owner.membershipId, sessionId: sessionId, token: token)
                } catch {
                    if error == .unauthenticated {
                        progress.refusal = error
                        await store.holdForSignIn(owner.accountKey)
                        return false
                    }
                    // Not compared yet: the batch stays queued and is asked about again (FR-030).
                    if error.isRetryable {
                        progress.refusal = nil
                        _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.countAttempt(batch.batchId) }
                        return false
                    }
                }
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in
                    register?.blockRemaining(.superseded, code: problem.code)
                    register?.markSubmittedElsewhere()
                }
                if let school { try? await store.cacheView(school, owner: owner) }
                return false
            case "session_cancelled":
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.blockRemaining(.blocked, code: problem.code) }
                return false
            case "roster_incomplete" where batch.isSubmit:
                // The school applied nothing (an incomplete submission is atomic).
                let roster = problem.roster ?? []
                _ = try? await store.mutate(owner, sessionId) { register, _, _ in register?.requeue(batch.batchId, schoolRoster: roster) }
                progress.missing = problem.missing ?? []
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

/// The 004 calls through the generated `Attendance004` client, with the app's middleware (bearer,
/// `Accept-Language`, problem details, `401` handling) and exactly the token the school verified.
///
/// Replays: the server recognises a retry by a hash of the parsed request (op ids sorted, instants
/// to the millisecond, `base_revision` left out; `canonical_sync_bytes`), not of the raw bytes.
/// The sealed `SyncBody` stored on the phone is converted to the generated `SyncRequest` and
/// encoded on every attempt; instants keep their milliseconds (`RegisterDates`), so every retry
/// of a sealed batch carries the same instants and is answered as a replay.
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

    private func client(_ token: String) -> Attendance004.Client {
        Attendance004.Client(
            serverURL: baseURL, configuration: Configuration(dateTranscoder: RegisterDates()), transport: transport,
            middlewares: [ManbitnaMiddleware(credentials: PinnedCredentials(token: token, base: credentials))]
        )
    }

    /// Runs one call; every failure becomes an `APIError` (problems carry their 004 extras).
    private func run<T: Sendable>(_ call: () async throws -> T) async throws(APIError) -> T {
        do { return try await call() } catch { throw APIError.from(error) }
    }

    func syncRegister(membershipId: String, sessionId: String, body: SyncBody, token: String) async throws(APIError) -> SyncReceipt {
        let request = try Self.request(body)
        let output = try await run {
            try await client(token).syncRegister(path: .init(membershipId: membershipId, sessionId: sessionId), body: .json(request))
        }
        guard case .ok(let ok) = output, case .json(let result) = ok.body else { throw APIError.transport(.unrecognized) }
        return SyncReceipt(
            register: Self.summary(result.register),
            applied: result.applied,
            conflicts: result.conflicts.map {
                SyncConflict(studentId: $0.studentId, serverMark: Self.mark($0.serverMark), setByName: $0.setByName, setAt: WireTime.string($0.setAt))
            },
            roster: result.roster?.map(Self.pupil),
            receivedAt: WireTime.string(result.receivedAt),
            replayed: result.replayed
        )
    }

    func register(membershipId: String, sessionId: String, token: String) async throws(APIError) -> RegisterSnapshot {
        let output = try await run {
            try await client(token).getRegister(path: .init(membershipId: membershipId, sessionId: sessionId))
        }
        guard case .ok(let ok) = output, case .json(let v) = ok.body else { throw APIError.transport(.unrecognized) }
        return RegisterSnapshot(
            session: Self.session(v.session),
            scope: v.scope.rawValue,
            status: v.status.rawValue,
            revision: v.revision,
            teacherOfRecord: TeacherOfRecord(staffId: v.teacherOfRecord.staffId, name: v.teacherOfRecord.name, source: v.teacherOfRecord.source.rawValue),
            labels: RegisterLabels(present: v.labels.present, absent: v.labels.absent, late: v.labels.late, excused: v.labels.excused),
            roster: v.roster.map(Self.pupil),
            submittedAt: v.submittedAt.map(WireTime.string),
            correctionWindowEndsAt: WireTime.string(v.correctionWindowEndsAt),
            can: RegisterCan(write: v.can.write, submit: v.can.submit, correct: v.can.correct, release: v.can.release, submitLate: v.can.submitLate, excuse: v.can.excuse),
            dueAt: WireTime.string(v.dueAt),
            serverTime: WireTime.string(v.serverTime),
            canScanCards: v.canScanCards,
            arrivalAlertUntil: v.arrivalAlertUntil.map(WireTime.string)
        )
    }

    func myRegisters(membershipId: String, from: String, to: String, token: String) async throws(APIError) -> [RegisterListing] {
        let output = try await run {
            try await client(token).listMyRegisters(path: .init(membershipId: membershipId), query: .init(from: from, to: to))
        }
        guard case .ok(let ok) = output, case .json(let body) = ok.body else { throw APIError.transport(.unrecognized) }
        return body.items.map {
            RegisterListing(
                session: Self.session($0.session), scope: $0.scope.rawValue, status: $0.status.rawValue,
                dueAt: WireTime.string($0.dueAt), cover: $0.cover, rosterSize: $0.rosterSize, canWrite: $0.canWrite, view: $0.view?.rawValue
            )
        }
    }

    // MARK: Mapping

    /// The generated request for a sealed body. A stored instant that cannot be read is refused
    /// here (never sent changed); it cannot happen for bodies this app sealed.
    static func request(_ body: SyncBody) throws(APIError) -> Components.Schemas.SyncRequest {
        func instant(_ value: String) throws(APIError) -> Date {
            guard let date = WireTime.date(value) else { throw APIError.transport(.unrecognized) }
            return date
        }
        var ops: [Components.Schemas.MarkOp] = []
        for op in body.ops {
            ops.append(.init(opId: op.opId, studentId: op.studentId, mark: op.mark.flatMap { .init(rawValue: $0.rawValue) },
                             fromMark: op.fromMark.flatMap { .init(rawValue: $0.rawValue) }, markedAt: try instant(op.markedAt)))
        }
        var submit: Components.Schemas.SubmitIntent?
        if let s = body.submit {
            submit = .init(submittedAt: try instant(s.submittedAt), studentIds: s.studentIds, lateReason: s.lateReason)
        }
        return .init(batchId: body.batchId, baseRevision: body.baseRevision, ops: ops, submit: submit)
    }

    private static func mark(_ mark: Components.Schemas.Mark?) -> RegisterMark? {
        mark.flatMap { RegisterMark(rawValue: $0.rawValue) }
    }

    private static func pupil(_ entry: Components.Schemas.RosterEntry) -> RosterPupil {
        RosterPupil(studentId: entry.studentId, name: entry.name, mark: mark(entry.mark), activity: entry.activity, announced: entry.announced)
    }

    private static func summary(_ s: Components.Schemas.RegisterSummary) -> RegisterSummary {
        RegisterSummary(sessionId: s.sessionId, status: s.status.rawValue, revision: s.revision, submittedAt: s.submittedAt.map(WireTime.string))
    }

    private static func session(_ s: Components.Schemas.SessionRef) -> RegisterSession {
        RegisterSession(id: s.id, group: RegisterGroup(id: s.group.id, label: s.group.label), sessionDate: s.sessionDate,
                        startTime: s.startTime, endTime: s.endTime)
    }
}

/// Register instants on the wire: written with milliseconds (the precision the server's replay
/// hash and last-write rule use), read like every other answer (`LenientISO8601`).
struct RegisterDates: DateTranscoder {
    func encode(_ date: Date) throws -> String { WireTime.string(date) }
    func decode(_ string: String) throws -> Date { try LenientISO8601().decode(string) }
}

/// Sends exactly the token the school verified for the work's owner. A `401` ends the app's
/// session only while that is still the current token (a newer sign-in is left alone).
struct PinnedCredentials: APICredentials { // 040 behaviour notes: also used by the note sender
    let token: String
    let base: any APICredentials

    func bearerToken() async -> String? { token }
    func language() async -> String? { await base.language() }
    func sessionRejected() async {
        if await base.bearerToken() == token { await base.sessionRejected() }
    }
}
