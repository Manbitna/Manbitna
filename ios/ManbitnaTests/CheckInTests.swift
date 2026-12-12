import Testing
@testable import Manbitna

@MainActor
struct CheckInTests {
    private actor FakeAPI: CheckInAPI {
        let failure: APIError?
        var sent: [String] = []

        init(failure: APIError? = nil) { self.failure = failure }

        func checkIn(scanId: String, membershipId: String, sessionId: String, code: String) async throws(APIError) -> CheckInResult {
            if let failure { throw failure }
            sent = [membershipId, sessionId, code]
            return CheckInResult(outcome: "accepted", studentName: "عمر")
        }
    }

    @Test func sendsTheCardForTheSelectedRegister() async {
        let api = FakeAPI()
        let model = CheckInModel(api: api, membershipId: "operator", sessionId: "register-session")
        await model.scanned("mbc1:fictional")
        #expect(model.state == .answered(CheckInResult(outcome: "accepted", studentName: "عمر")))
        #expect(await api.sent == ["operator", "register-session", "mbc1:fictional"])
    }

    @Test func offlineScanShowsFailure() async {
        let api = FakeAPI(failure: .transport(.offline))
        let model = CheckInModel(api: api, membershipId: "operator", sessionId: "register-session")
        await model.scanned("mbc1:fictional")
        #expect(model.state == .failed(.transport(.offline)))
        #expect(await api.sent.isEmpty)
    }
}
