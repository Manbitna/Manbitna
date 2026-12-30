import Foundation
import Testing
@testable import Manbitna

/// The M05 rows of the card scanner (028 T029): one match, several, a refusal, a scoped scan, a duplicate,
/// an uncertain result and the background.
@MainActor
struct CheckInTests {
    private struct Sent: Equatable {
        var scanId: String
        var code: String
        var sessionId: String?
        var scoped: Bool
    }

    private actor FakeAPI: CheckInAPI {
        var answers: [Result<ScanOutcome, APIError>]
        private(set) var sent: [Sent] = []
        private(set) var recentReads = 0

        init(_ answers: [Result<ScanOutcome, APIError>]) { self.answers = answers }

        private func next() throws(APIError) -> ScanOutcome {
            try answers.removeFirst().get()
        }

        func checkIn(scanId: String, sessionId: String, code: String) async throws(APIError) -> ScanOutcome {
            sent.append(Sent(scanId: scanId, code: code, sessionId: sessionId, scoped: true))
            return try next()
        }

        func entrance(scanId: String, code: String, sessionId: String?) async throws(APIError) -> ScanOutcome {
            sent.append(Sent(scanId: scanId, code: code, sessionId: sessionId, scoped: false))
            return try next()
        }

        func recent(_ mode: ScanMode) async throws(APIError) -> RecentScans {
            recentReads += 1
            return RecentScans(count: 1, items: [RecentScan(studentName: "عمر", group: "الفجر", operatorName: "خالد", at: "2026-12-15T15:00:00Z", sessionId: nil)])
        }

        func capabilities() async throws(APIError) -> ScanCapabilities? { nil }
    }

    private let accepted = ScanOutcome(outcome: "accepted", studentName: "عمر", target: ScanTarget(
        sessionId: "s1", group: "الفجر", room: "1", startsAt: "2026-12-15T17:00:00Z", endsAt: "2026-12-15T18:30:00Z"
    ))
    private func choice(_ id: String) -> ScanChoice {
        ScanChoice(sessionId: id, group: "مجموعة \(id)", teacher: "معلم", room: nil, startsAt: "2026-12-15T17:00:00Z", endsAt: "2026-12-15T18:30:00Z")
    }

    @Test func oneMatchAnswersAndReadsTheRecentList() async {
        let api = FakeAPI([.success(accepted)])
        let model = CheckInModel(api: api, mode: .entrance)
        await model.scanned("mbc1:a")
        #expect(model.state == .answered(accepted))
        #expect(model.recent?.count == 1)
        #expect(await api.sent.map(\.code) == ["mbc1:a"])
    }

    @Test func scopedScanGoesToTheOpenRegisterOnly() async {
        let api = FakeAPI([.success(ScanOutcome(outcome: "not_on_roster"))])
        let model = CheckInModel(api: api, mode: .session("register-session"))
        await model.scanned("mbc1:other-group")
        #expect(await api.sent.first?.scoped == true)
        #expect(await api.sent.first?.sessionId == "register-session")
        #expect(model.state == .answered(ScanOutcome(outcome: "not_on_roster")))
    }

    @Test func severalMatchesPauseAndACancelWritesNothing() async {
        let several = ScanOutcome(outcome: "choose", choices: [choice("a"), choice("b")])
        let api = FakeAPI([.success(several)])
        let model = CheckInModel(api: api, mode: .entrance)
        await model.scanned("mbc1:a")
        #expect(model.state == .choosing(several, stale: false))
        #expect(!model.capturing)
        model.cancelChoice()
        #expect(model.state == .ready)
        #expect(await api.sent.count == 1)
    }

    @Test func aChoiceIsANewRequestWithTheSameCardAndTheChosenSession() async {
        let several = ScanOutcome(outcome: "choose", choices: [choice("a"), choice("b")])
        let api = FakeAPI([.success(several), .success(accepted)])
        let model = CheckInModel(api: api, mode: .entrance)
        await model.scanned("mbc1:a")
        await model.choose(choice("b"))
        let sent = await api.sent
        #expect(sent.count == 2)
        #expect(sent[1].code == "mbc1:a" && sent[1].sessionId == "b")
        #expect(sent[0].scanId != sent[1].scanId)
        #expect(model.state == .answered(accepted))
    }

    @Test func aStaleChoiceShowsTheRefreshedChoices() async {
        let several = ScanOutcome(outcome: "choose", choices: [choice("a"), choice("b")])
        let stale = ScanOutcome(outcome: "stale_choice", choices: [choice("b")])
        let model = CheckInModel(api: FakeAPI([.success(several), .success(stale)]), mode: .entrance)
        await model.scanned("mbc1:a")
        await model.choose(choice("a"))
        #expect(model.state == .choosing(stale, stale: true))
    }

    @Test func aRefusalIsNeutralAndALostGrantStopsTheCamera() async {
        let model = CheckInModel(api: FakeAPI([.success(ScanOutcome(outcome: "invalid")), .success(ScanOutcome(outcome: "not_authorised"))]), mode: .entrance)
        await model.scanned("x", now: Date(timeIntervalSince1970: 0))
        #expect(model.state == .answered(ScanOutcome(outcome: "invalid")))
        #expect(model.capturing)
        await model.scanned("y", now: Date(timeIntervalSince1970: 10))
        #expect(model.state == .stopped(ScanOutcome(outcome: "not_authorised")))
        #expect(!model.capturing && model.recent == nil)
    }

    @Test func theSameCardInFrontOfTheLensIsOneScan() async {
        let api = FakeAPI([.success(accepted), .success(ScanOutcome(outcome: "already_recorded"))])
        let model = CheckInModel(api: api, mode: .entrance)
        await model.scanned("mbc1:a", now: Date(timeIntervalSince1970: 100))
        await model.scanned("mbc1:a", now: Date(timeIntervalSince1970: 101))
        #expect(await api.sent.count == 1)
        await model.scanned("mbc1:a", now: Date(timeIntervalSince1970: 105))
        #expect(await api.sent.count == 2)
    }

    @Test func anUnknownResultIsSentAgainUnchangedBeforeAnyNewCard() async {
        let api = FakeAPI([.failure(.transport(.offline)), .success(accepted)])
        let model = CheckInModel(api: api, mode: .entrance)
        await model.scanned("mbc1:a", now: Date(timeIntervalSince1970: 0))
        #expect(model.state == .uncertain(.transport(.offline)))
        await model.scanned("mbc1:b", now: Date(timeIntervalSince1970: 60))
        #expect(await api.sent.count == 1)
        await model.retry()
        let sent = await api.sent
        #expect(sent.count == 2 && sent[0] == sent[1])
        #expect(model.state == .answered(accepted))
    }

    @Test func theBackgroundClearsWhatWasShown() async {
        let model = CheckInModel(api: FakeAPI([.success(accepted)]), mode: .entrance)
        await model.scanned("mbc1:a")
        model.clearProtected()
        #expect(model.state == .ready && model.recent == nil)
    }

    @Test func lateWordingSaysNothingAboutAlertsUntilTheirDeadlinePassed() {
        let until = Date(timeIntervalSince1970: 10_000)
        #expect(ScanLate.at(now: until.addingTimeInterval(-31 * 60), alertUntil: until) == .none)
        #expect(ScanLate.at(now: until.addingTimeInterval(-29 * 60), alertUntil: until) == .afterClose)
        #expect(ScanLate.at(now: until, alertUntil: until) == .afterClose)
        #expect(ScanLate.at(now: until.addingTimeInterval(1), alertUntil: until) == .noArrivalAlert)
        #expect(ScanLate.at(now: until, alertUntil: nil) == .none)
    }

    @Test func undoNeverRevertsAMarkThatIsNoLongerItsOwn() {
        let marks: [String: RegisterMark] = ["a": .present, "b": .present, "c": .absent, "d": .present]
        let kept = RegisterModel.undoable(
            ["a", "b", "c", "d"], marks: marks,
            conflicts: [SyncConflict(studentId: "b", serverMark: .present, setByName: nil, setAt: "")], scanned: ["d"]
        )
        #expect(kept == ["a"])
    }

    /// 028 FR-010: a refusal names the settings, at the entrance without a register to complete by hand; another try
    /// puts the camera back.
    @Test func aRefusedCameraStopsAndAnotherTryStartsItAgain() {
        let model = CheckInModel(api: FakeAPI([]), mode: .entrance)
        model.cameraProblem(.denied)
        #expect(!model.capturing)
        model.retryCamera()
        #expect(model.state == .ready && model.capturing)
        #expect(CameraProblem.denied.key(entrance: true) == "scan-camera-denied-entrance")
        #expect(CameraProblem.denied.key(entrance: false) == "scan-camera-denied")
        #expect(CameraProblem.failed.key(entrance: true) == "scan-camera-failed")
    }
}
