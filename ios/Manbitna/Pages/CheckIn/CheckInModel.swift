import Foundation
import Observation

enum CheckInState: Equatable {
    case ready
    case sending
    /// Stored on the phone, waiting for a connection.
    case queued
    case answered(CheckInResult)
    case failed(APIError)
    /// No camera, or the student refused it.
    case unavailable
}

@Observable @MainActor
final class CheckInModel {
    private(set) var state: CheckInState = .ready

    @ObservationIgnored private let api: any CheckInAPI
    @ObservationIgnored private let store: CheckInStore
    @ObservationIgnored private let membershipId: String
    @ObservationIgnored private let now: () -> Date
    @ObservationIgnored private let clockOffset: () -> TimeInterval

    init(
        api: any CheckInAPI, membershipId: String, store: CheckInStore = CheckInStore(),
        now: @escaping () -> Date = Date.init, clockOffset: @escaping () -> TimeInterval = { ServerClock.offset }
    ) {
        self.api = api
        self.store = store
        self.membershipId = membershipId
        self.now = now
        self.clockOffset = clockOffset
    }

    /// Sends what is still waiting, and says what became of an earlier scan.
    func open() async {
        if let outcome = store.answer(for: membershipId) {
            state = .answered(CheckInResult(outcome: outcome))
            store.saveAnswer(nil, for: membershipId)
        }
        for scan in store.pending() where scan.membershipId == membershipId { await send(scan) }
    }

    /// The camera read `code`: it is stamped now, on the school's clock, stored, then sent.
    func scanned(_ code: String) async {
        let scan = PendingScan(
            scanId: UUID().uuidString.lowercased(), membershipId: membershipId, code: String(code.prefix(256)),
            scannedAt: now().addingTimeInterval(clockOffset())
        )
        store.add(scan)
        await send(scan)
    }

    func unavailable() { state = .unavailable }

    private func send(_ scan: PendingScan) async {
        state = .sending
        switch await sendScan(scan, store: store, api: api) {
        case .answered(let result): state = .answered(result)
        case .kept: state = .queued
        case .refused(let error): state = .failed(error)
        }
    }

    static func outcomeKey(_ outcome: String) -> String {
        let known = ["accepted", "already_recorded", "already_taken", "not_on_roster", "expired", "not_in_charge", "closed", "disabled"]
        return "check-in-outcome-" + (known.contains(outcome) ? outcome.replacingOccurrences(of: "_", with: "-") : "invalid")
    }
}
