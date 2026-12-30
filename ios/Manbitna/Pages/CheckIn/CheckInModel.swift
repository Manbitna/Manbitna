import Attendance004
import Foundation
import Observation

/// What a card scan answered (028 M05). Entrance and register scans share it; `target` and `choices` come
/// only with the entrance answers that carry them.
struct ScanOutcome: Equatable, Sendable {
    var outcome: String
    var studentName: String?
    var target: ScanTarget?
    var choices: [ScanChoice] = []
}

struct ScanTarget: Equatable, Sendable {
    var sessionId: String
    var group: String
    var room: String?
    var startsAt: String
    var endsAt: String
}

struct ScanChoice: Equatable, Sendable, Identifiable {
    var sessionId: String
    var group: String
    var teacher: String
    var room: String?
    var startsAt: String
    var endsAt: String

    var id: String { sessionId }
}

/// One accepted scan of the recent list: a name, a group and a time, never the card (M05).
struct RecentScan: Equatable, Sendable, Identifiable {
    var studentName: String
    var group: String
    var operatorName: String
    var at: String
    var sessionId: String?

    var id: String { "\(at)|\(studentName)|\(group)" }
}

struct RecentScans: Equatable, Sendable {
    var count: Int
    var items: [RecentScan]
}

struct ScanCapabilities: Equatable, Sendable {
    var entrance: Bool
    var sessionScope: Bool
    var scanEnabled: Bool
}

enum ScanMode: Equatable, Sendable {
    case entrance
    /// A register of this session (the anchor session in daily mode).
    case session(String)
}

protocol CheckInAPI: Sendable {
    func checkIn(scanId: String, sessionId: String, code: String) async throws(APIError) -> ScanOutcome
    func entrance(scanId: String, code: String, sessionId: String?) async throws(APIError) -> ScanOutcome
    func recent(_ mode: ScanMode) async throws(APIError) -> RecentScans
    /// nil when the school answers `404` (a family membership or an unavailable feature).
    func capabilities() async throws(APIError) -> ScanCapabilities?
}

struct LiveCheckInAPI: CheckInAPI {
    let api: API
    let membershipId: String

    func checkIn(scanId: String, sessionId: String, code: String) async throws(APIError) -> ScanOutcome {
        let (client, id) = (api.attendance, membershipId)
        return try await API.run {
            let body = try await client.checkIn(
                path: .init(membershipId: id), body: .json(.init(scanId: scanId, code: code, sessionId: sessionId))
            ).ok.body.json
            return ScanOutcome(outcome: body.outcome.rawValue, studentName: body.studentName)
        }
    }

    func entrance(scanId: String, code: String, sessionId: String?) async throws(APIError) -> ScanOutcome {
        let (client, id) = (api.attendance, membershipId)
        return try await API.run {
            let body = try await client.checkInEntrance(
                path: .init(membershipId: id), body: .json(.init(scanId: scanId, code: code, sessionId: sessionId))
            ).ok.body.json
            return ScanOutcome(
                outcome: body.outcome.rawValue, studentName: body.studentName,
                target: body.target.map {
                    ScanTarget(
                        sessionId: $0.sessionId, group: $0.group, room: $0.room,
                        startsAt: WireTime.string($0.startsAt), endsAt: WireTime.string($0.endsAt)
                    )
                },
                choices: (body.choices ?? []).map {
                    ScanChoice(
                        sessionId: $0.value1.sessionId, group: $0.value1.group, teacher: $0.value2.teacher, room: $0.value1.room,
                        startsAt: WireTime.string($0.value1.startsAt), endsAt: WireTime.string($0.value1.endsAt)
                    )
                }
            )
        }
    }

    func recent(_ mode: ScanMode) async throws(APIError) -> RecentScans {
        let (client, id) = (api.attendance, membershipId)
        let query: Operations.RecentCheckIns.Input.Query = switch mode {
        case .entrance: .init(scope: .entrance)
        case .session(let session): .init(scope: .register, sessionId: session)
        }
        return try await API.run {
            let body = try await client.recentCheckIns(path: .init(membershipId: id), query: query).ok.body.json
            return RecentScans(
                count: body.count,
                items: body.items.map {
                    RecentScan(
                        studentName: $0.studentName, group: $0.group, operatorName: $0._operator,
                        at: WireTime.string($0.at), sessionId: $0.sessionId
                    )
                }
            )
        }
    }

    func capabilities() async throws(APIError) -> ScanCapabilities? {
        let (client, id) = (api.attendance, membershipId)
        do {
            return try await API.run {
                let body = try await client.scanCapabilities(path: .init(membershipId: id)).ok.body.json
                return ScanCapabilities(entrance: body.entrance, sessionScope: body.sessionScope, scanEnabled: body.scanEnabled)
            }
        } catch {
            if case .problem(let problem) = error, problem.status == 404 { return nil }
            throw error
        }
    }
}

/// What the person may scan (`GET /me/scan-capabilities`), read once per sign-in and school. Nothing shows
/// until the school answered, so المسح never flashes for a role that cannot use it; the school checks again
/// on every scan.
@Observable @MainActor
final class ScanAccess {
    private(set) var capabilities: ScanCapabilities?

    func load(_ api: any CheckInAPI) async {
        do throws(APIError) {
            capabilities = try await api.capabilities()
        } catch {
            // A lost connection keeps what was known; a refusal removes the entry.
            if !error.isRetryable { capabilities = nil }
        }
    }

    var entrance: Bool { capabilities?.entrance == true }
    var sessionScope: Bool { capabilities?.sessionScope == true }
}

enum CameraProblem: Equatable, Sendable {
    case denied, missing, failed

    /// At the entrance there is no register to complete by hand.
    func key(entrance: Bool) -> String { entrance && self == .denied ? "scan-camera-denied-entrance" : key }

    private var key: String {
        switch self {
        case .denied: "scan-camera-denied"
        case .missing: "scan-camera-missing"
        case .failed: "scan-camera-failed"
        }
    }
}

/// A scan the school may or may not have recorded: sent again unchanged (same `scan_id`) until it answers.
struct PendingScan: Equatable, Sendable {
    var scanId: String
    var code: String
    var sessionId: String?
}

enum CheckInState: Equatable {
    /// Capture runs; the last answer (if any) stays on screen until the next card.
    case ready
    case sending
    case answered(ScanOutcome)
    /// Several registers fit (or the choice went stale): capture waits for one choice or a cancel.
    case choosing(ScanOutcome, stale: Bool)
    /// The result is unknown: only the same scan again, or leaving, moves on (M05).
    case uncertain(APIError)
    /// The school refused in a way the scanner cannot recover from (a lost grant, the switch off).
    case stopped(ScanOutcome)
    case failed(APIError)
    case camera(CameraProblem)
}

@Observable @MainActor
final class CheckInModel {
    private(set) var state: CheckInState = .ready
    private(set) var recent: RecentScans?
    let mode: ScanMode

    private let api: any CheckInAPI
    private var pending: PendingScan?
    private var lastCode: (text: String, at: Date)?
    /// The same card held in front of the lens is one scan, not many.
    static let repeatWindow: TimeInterval = 3

    init(api: any CheckInAPI, mode: ScanMode) {
        self.api = api
        self.mode = mode
    }

    /// Whether the camera should run: not while a choice, an unknown result or a refusal waits.
    var capturing: Bool {
        switch state {
        case .ready, .answered, .failed, .sending: true
        case .choosing, .uncertain, .stopped, .camera: false
        }
    }

    func cameraProblem(_ problem: CameraProblem) { state = .camera(problem) }

    /// Another try at a camera that did not start.
    func retryCamera() {
        guard case .camera = state else { return }
        state = .ready
    }

    /// One card read by the camera. Ignored while another scan waits for its answer or a decision.
    func scanned(_ text: String, now: Date = Date()) async {
        switch state {
        case .ready, .answered, .failed: break
        default: return
        }
        if let last = lastCode, last.text == text, now.timeIntervalSince(last.at) < Self.repeatWindow { return }
        lastCode = (text, now)
        await send(PendingScan(scanId: UUID().uuidString, code: text, sessionId: nil))
    }

    /// The register chosen from a `choose` or `stale_choice` answer: a new request with a new `scan_id`.
    func choose(_ choice: ScanChoice) async {
        guard case .choosing = state, let code = pending?.code else { return }
        await send(PendingScan(scanId: UUID().uuidString, code: code, sessionId: choice.sessionId))
    }

    /// Dismissing a choice writes nothing and forgets the card.
    func cancelChoice() {
        guard case .choosing = state else { return }
        pending = nil
        state = .ready
    }

    /// The same request again after an unknown result.
    func retry() async {
        guard case .uncertain = state, let pending else { return }
        await send(pending)
    }

    /// The app left the foreground, the sign-in changed or it came back: protected results go, the camera
    /// stops (the view's job), and the recent list is read again when capture resumes.
    func clearProtected() {
        switch state {
        case .answered, .choosing, .failed, .sending:
            state = .ready
            pending = nil
        default: break
        }
        recent = nil
        lastCode = nil
    }

    func loadRecent() async {
        // A refused or failed read just leaves the list out.
        recent = try? await api.recent(mode)
    }

    private func send(_ scan: PendingScan) async {
        pending = scan
        state = .sending
        do throws(APIError) {
            let outcome: ScanOutcome
            switch mode {
            case .entrance:
                outcome = try await api.entrance(scanId: scan.scanId, code: scan.code, sessionId: scan.sessionId)
            case .session(let session):
                outcome = try await api.checkIn(scanId: scan.scanId, sessionId: session, code: scan.code)
            }
            apply(outcome)
            if outcome.outcome == "accepted" { await loadRecent() }
        } catch {
            // A refusal is an answer; a lost connection or a failing school leaves the outcome unknown.
            if error.isRetryable {
                state = .uncertain(error)
            } else {
                pending = nil
                state = .failed(error)
            }
        }
    }

    private func apply(_ outcome: ScanOutcome) {
        switch outcome.outcome {
        case "choose" where !outcome.choices.isEmpty:
            state = .choosing(outcome, stale: false)
        case "stale_choice" where !outcome.choices.isEmpty:
            state = .choosing(outcome, stale: true)
        case "not_authorised", "disabled":
            pending = nil
            recent = nil
            state = .stopped(outcome)
        default:
            pending = nil
            state = .answered(outcome)
        }
    }

    // MARK: Words

    /// The sentence of an outcome. An unknown one is read as an invalid card, never shown raw.
    static func outcomeKey(_ outcome: String) -> String {
        switch outcome {
        case "accepted": "scan-result-accepted"
        case "already_recorded", "already_taken": "scan-result-recorded"
        case "not_on_roster": "scan-result-not-on-roster"
        case "no_session": "scan-result-no-session"
        case "closed": "scan-result-closed"
        case "disabled": "scan-result-disabled"
        case "not_authorised": "scan-result-not-authorised"
        case "choose": "scan-result-choose"
        case "stale_choice": "scan-result-stale"
        default: "scan-result-invalid"
        }
    }

    /// Whether the outcome marked or confirmed attendance (shown as success, not as a refusal).
    static func isSuccess(_ outcome: String) -> Bool { outcome == "accepted" || outcome == "already_recorded" }
}

/// 028 FR-027: how a scan after the class ended reads. The ordinary close is the alert deadline minus
/// 30 minutes; nothing is said about alerts until that deadline passed (a scan at exactly the deadline
/// still sends one).
enum ScanLate: Equatable {
    case none
    case afterClose
    case noArrivalAlert

    static func at(now: Date, alertUntil: Date?) -> ScanLate {
        guard let alertUntil, now > alertUntil.addingTimeInterval(-30 * 60) else { return .none }
        return now > alertUntil ? .noArrivalAlert : .afterClose
    }
}
