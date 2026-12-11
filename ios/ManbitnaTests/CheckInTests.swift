import Foundation
import Testing
@testable import Manbitna

@MainActor
struct CheckInTests {
    private final class FakeAPI: CheckInAPI, @unchecked Sendable {
        var failure: APIError?
        var sent: [PendingScan] = []

        func checkIn(_ scan: PendingScan) async throws(APIError) -> CheckInResult {
            if let failure { throw failure }
            sent.append(scan)
            return CheckInResult(outcome: "accepted", groupLabel: "الأولى أ")
        }
    }

    private let now = Date(timeIntervalSince1970: 1_796_889_600)

    private func store() -> CheckInStore {
        let suite = "check-in-tests-\(UUID().uuidString)"
        return CheckInStore(defaults: UserDefaults(suiteName: suite)!)
    }

    @Test func anOfflineScanKeepsItsTimeAndIsSentLater() async {
        let api = FakeAPI()
        let store = store()
        let model = CheckInModel(api: api, membershipId: "m-1", store: store, now: { now }, clockOffset: { 90 })
        api.failure = .transport(.offline)
        await model.scanned("MB1.P.x.y")
        #expect(model.state == .queued)
        #expect(store.pending().first?.scannedAt == now.addingTimeInterval(90))

        api.failure = nil
        await model.open()
        #expect(model.state == .answered(CheckInResult(outcome: "accepted", groupLabel: "الأولى أ")))
        #expect(api.sent.first?.scannedAt == now.addingTimeInterval(90))
        #expect(store.pending().isEmpty)
    }

    @Test func aRefusedRequestIsNotSentAgain() async {
        let api = FakeAPI()
        let store = store()
        api.failure = .problem(APIProblem(status: 422, code: "scan_id_reused", title: "", errors: nil))
        let model = CheckInModel(api: api, membershipId: "m-1", store: store)
        await model.scanned("MB1.P.x.y")
        #expect(model.state == .failed(api.failure!))
        #expect(store.pending().isEmpty)
    }

    @Test func theServerClockIsReadFromTheDateHeader() {
        ServerClock.observe("Thu, 10 Dec 2026 08:01:00 GMT", now: Date(timeIntervalSince1970: 1_796_889_600))
        #expect(abs(ServerClock.offset - 60.5) < 0.01)
        ServerClock.observe("Thu, 10 Dec 2026 08:00:00 GMT", now: Date(timeIntervalSince1970: 1_796_889_600))
    }
}
