import Foundation
import Network
import os

/// The school's clock minus this phone's, from the last answer's `Date` header (020 research R7).
enum ServerClock {
    private static let key = "check-in.clock-offset"
    private static let latest = OSAllocatedUnfairLock<TimeInterval?>(initialState: nil)

    static func observe(_ header: String?, now: Date = Date()) {
        guard let header, let server = parser.date(from: header) else { return }
        // The header has whole seconds, cut off: the middle of the second is the best guess.
        let offset = server.addingTimeInterval(0.5).timeIntervalSince(now)
        latest.withLock { $0 = offset }
        // Kept for a scan made offline after a restart.
        UserDefaults.standard.set(offset, forKey: key)
    }

    static var offset: TimeInterval { latest.withLock { $0 } ?? UserDefaults.standard.double(forKey: key) }

    private static let parser: DateFormatter = {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "EEE, dd MMM yyyy HH:mm:ss zzz"
        return f
    }()
}

/// One scan waiting to reach the school. `scanId` makes a resend answer the same.
struct PendingScan: Codable, Equatable, Sendable {
    var scanId: String
    var membershipId: String
    var code: String
    var scannedAt: Date
}

struct CheckInResult: Equatable, Sendable {
    var outcome: String
    var groupLabel: String?
}

protocol CheckInAPI: Sendable {
    func checkIn(_ scan: PendingScan) async throws(APIError) -> CheckInResult
}

struct LiveCheckInAPI: CheckInAPI {
    let api: API

    func checkIn(_ scan: PendingScan) async throws(APIError) -> CheckInResult {
        try await API.run {
            let body = try await api.attendance.checkIn(
                path: .init(membershipId: scan.membershipId),
                body: .json(.init(scanId: scan.scanId, code: scan.code, scannedAt: scan.scannedAt))
            ).ok.body.json
            return CheckInResult(outcome: body.outcome.rawValue, groupLabel: body.session?.groupLabel)
        }
    }
}

/// The scans stored on this phone, and what the last one sent in the background did.
@MainActor
struct CheckInStore {
    var defaults: UserDefaults = .standard

    func pending() -> [PendingScan] {
        defaults.data(forKey: "check-in.pending").flatMap { try? JSONDecoder().decode([PendingScan].self, from: $0) } ?? []
    }

    func add(_ scan: PendingScan) { write(pending() + [scan]) }
    func remove(_ scanId: String) { write(pending().filter { $0.scanId != scanId }) }

    private func write(_ scans: [PendingScan]) {
        defaults.set(try? JSONEncoder().encode(scans), forKey: "check-in.pending")
    }

    func saveAnswer(_ outcome: String?, for membershipId: String) {
        defaults.set(outcome, forKey: "check-in.answer.\(membershipId)")
    }

    func answer(for membershipId: String) -> String? { defaults.string(forKey: "check-in.answer.\(membershipId)") }
}

enum SentScan: Equatable {
    case answered(CheckInResult)
    case kept
    case refused(APIError)
}

/// Sends one stored scan. It stays stored only when the school could not be reached, or the sign-in
/// expired: it is then sent after signing in again.
@MainActor
func sendScan(_ scan: PendingScan, store: CheckInStore, api: any CheckInAPI) async -> SentScan {
    do {
        let result = try await api.checkIn(scan)
        store.remove(scan.scanId)
        return .answered(result)
    } catch {
        if error.isRetryable || error == .unauthenticated { return .kept }
        store.remove(scan.scanId)
        return .refused(error)
    }
}

/// Sends the queued scans of the signed-in account: when the app becomes active, when the school has
/// confirmed who is signed in, and when a network path appears.
@MainActor
final class CheckInSender {
    private let store = CheckInStore()
    private weak var app: AppModel?
    private let monitor = NWPathMonitor()
    private var sending = false

    init(app: AppModel) { self.app = app }

    func startPathMonitoring() {
        monitor.pathUpdateHandler = { [weak self] path in
            guard path.status == .satisfied else { return }
            Task { @MainActor in await self?.send() }
        }
        monitor.start(queue: DispatchQueue(label: "check-in.path"))
    }

    func send() async {
        guard !sending, let app, app.session != nil else { return }
        sending = true
        defer { sending = false }
        let mine = Set(app.memberships.map(\.id))
        for scan in store.pending() where mine.contains(scan.membershipId) {
            if case .answered(let result) = await sendScan(scan, store: store, api: LiveCheckInAPI(api: app.api)) {
                store.saveAnswer(result.outcome, for: scan.membershipId)
            }
        }
    }
}
