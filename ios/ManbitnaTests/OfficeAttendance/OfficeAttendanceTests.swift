import Attendance004
import Foundation
import Testing
@testable import Manbitna

/// The guardian call from the absent-pupils follow-up and the settings draft (P35, P40; 004 US6, US7;
/// 015 FR-028; 017 FR-021).
@MainActor
struct OfficeAttendanceTests {
    // MARK: Scripted service

    private final class Followup: OfficeFollowupService, @unchecked Sendable {
        private let lock = NSLock()
        private var _starts: [(guardianId: String, topic: CallTopic, clientId: String)] = []
        private var _outcomes: [(attemptId: String, outcome: String)] = []
        var startFailures: [APIError] = []
        var tel: String? = "tel:+212600000000"

        var starts: [(guardianId: String, topic: CallTopic, clientId: String)] { lock.withLock { _starts } }
        var outcomes: [(attemptId: String, outcome: String)] { lock.withLock { _outcomes } }

        func absentPupils() async throws(APIError) -> [AbsentPupil] { [] }

        func callContext(studentId: String) async throws(APIError) -> CallContext {
            CallContext(studentName: "Yasmine", sex: "female", guardians: [], attempts: [])
        }

        func startCall(studentId: String, guardianId: String, topic: CallTopic, clientId: String) async throws(APIError)
            -> (attempt: ContactAttemptRecord, tel: String?)
        {
            let failure: APIError? = lock.withLock {
                _starts.append((guardianId, topic, clientId))
                return startFailures.isEmpty ? nil : startFailures.removeFirst()
            }
            if let failure { throw failure }
            let attempt = ContactAttemptRecord(
                id: "attempt-\(clientId)", studentId: studentId, guardianId: guardianId, attendanceMarkId: nil,
                startedAt: Date(timeIntervalSince1970: 0), outcome: nil
            )
            return (attempt, tel)
        }

        func recordOutcome(attemptId: String, outcome: String) async throws(APIError) -> ContactAttemptRecord {
            lock.withLock { _outcomes.append((attemptId, outcome)) }
            return ContactAttemptRecord(
                id: attemptId, studentId: "s1", guardianId: "g1", attendanceMarkId: "m1",
                startedAt: Date(timeIntervalSince1970: 0), outcome: outcome
            )
        }
    }

    private final class IdQueue: @unchecked Sendable {
        private let lock = NSLock()
        private var ids: [String]
        init(_ ids: [String]) { self.ids = ids }
        func next() -> String { lock.withLock { ids.isEmpty ? "extra" : ids.removeFirst() } }
    }

    private func model(_ service: Followup) -> FollowupCallModel {
        let queue = IdQueue(["c1", "c2", "c3"])
        return FollowupCallModel(studentId: "s1", topic: .absence(markId: "m1"), service: service, makeClientId: { queue.next() })
    }

    // MARK: Call outcome

    @Test func theOutcomeIsAskedOnceAfterTheDiallerAndRecordedAsOneAttempt() async {
        let service = Followup()
        let call = model(service)

        let url = await call.startCall(guardianId: "g1")
        #expect(url?.scheme == "tel")
        #expect(call.phase == .dialing)

        call.becameActive()
        #expect(call.phase == .asking)
        call.becameActive()
        #expect(call.phase == .asking)

        // The pending outcome blocks a second tap: one call, one attempt.
        #expect(await call.startCall(guardianId: "g1") == nil)
        #expect(service.starts.count == 1)

        #expect(await call.saveOutcome() == false)
        call.outcome = "no_answer"
        #expect(await call.saveOutcome())
        #expect(service.outcomes.count == 1)
        #expect(service.outcomes.first?.attemptId == "attempt-c1")
        #expect(service.outcomes.first?.outcome == "no_answer")
        #expect(call.phase == .idle)
        #expect(call.pending == nil)
        #expect(call.savedCount == 1)
    }

    /// 004 FR-031, issue 172: the saved call shows at once in the history of the page.
    @Test func aSavedCallIsListedAtOnce() async {
        let call = model(Followup())
        await call.load()
        _ = await call.startCall(guardianId: "g1")
        call.becameActive()
        call.outcome = "left_message"
        #expect(await call.saveOutcome())
        #expect(call.context?.attempts.map(\.id) == ["attempt-c1"])
        #expect(call.context?.attempts.first?.outcome == "left_message")
    }

    /// A pupil's calls hold those about a pickup request: a purpose the contract leaves out made the whole page unreadable.
    @Test func theCallsAboutAPickupRequestAreRead() {
        #expect(Attendance004.Components.Schemas.ContactAttempt.PurposePayload(rawValue: "presence_request") != nil)
    }

    /// 038 FR-065: the same page calls about an attendance entry or about a pickup request.
    @Test func theRouteSaysWhatTheCallIsAbout() {
        #expect(CallTopic(relatedId: "m1") == .absence(markId: "m1"))
        #expect(CallTopic(relatedId: nil) == .absence(markId: nil))
        let route = CallTopic.presenceRoute(studentId: "s1", requestId: "r1")
        #expect(route.page == .CallGuardian && route.id == "s1")
        #expect(CallTopic(relatedId: route.relatedId) == .presence(requestId: "r1"))
    }

    @Test func nothingIsAskedWithoutACallInProgress() {
        let call = model(Followup())
        call.becameActive()
        #expect(call.phase == .idle)
    }

    @Test func theAttemptNamesThePupilsMark() async {
        let service = Followup()
        _ = await model(service).startCall(guardianId: "g9")
        #expect(service.starts.first?.guardianId == "g9")
        #expect(service.starts.first?.topic == .absence(markId: "m1"))
    }

    @Test func aRetryableRefusalKeepsTheClientIdSoTheRetryIsTheSameAttempt() async {
        let service = Followup()
        service.startFailures = [.transport(.offline)]
        let call = model(service)

        #expect(await call.startCall(guardianId: "g1") == nil)
        #expect(call.problem != nil)
        #expect(call.phase == .idle)

        #expect(await call.startCall(guardianId: "g1") != nil)
        #expect(service.starts.map(\.clientId) == ["c1", "c1"])
    }

    @Test func aFinalRefusalStartsFreshNextTime() async {
        let service = Followup()
        service.startFailures = [.problem(APIProblem(status: 403, code: "forbidden", title: "", errors: nil))]
        let call = model(service)

        #expect(await call.startCall(guardianId: "g1") == nil)
        _ = await call.startCall(guardianId: "g1")
        #expect(service.starts.map(\.clientId) == ["c1", "c2"])
    }

    @Test func aDiallerThatCannotOpenAsksNoOutcomeAndReusesTheAttempt() async {
        let service = Followup()
        let call = model(service)

        _ = await call.startCall(guardianId: "g1")
        call.dialerFailed()
        #expect(call.dialerUnavailable)
        #expect(call.phase == .idle)
        call.becameActive()
        #expect(call.phase == .idle)

        _ = await call.startCall(guardianId: "g1")
        #expect(service.starts.map(\.clientId) == ["c1", "c1"])
    }

    @Test func aLinkThatIsNotATelLinkIsNeverOpened() async {
        let service = Followup()
        service.tel = "https://example.org"
        let call = model(service)
        #expect(await call.startCall(guardianId: "g1") == nil)
        #expect(call.dialerUnavailable)
        #expect(call.phase == .idle)
    }

    @Test func aNewCallAfterTheOutcomeIsANewAttempt() async {
        let service = Followup()
        let call = model(service)
        _ = await call.startCall(guardianId: "g1")
        call.becameActive()
        call.outcome = "reached"
        await call.saveOutcome()
        _ = await call.startCall(guardianId: "g1")
        #expect(service.starts.map(\.clientId) == ["c1", "c2"])
    }

    // MARK: Settings draft

    private let stored = OfficeAttendanceSettings(
        attendanceMode: "daily", releasePolicy: "on_submission", correctionWindowTeachingDays: 2,
        dailyCutoffTime: "10:00", sessionGraceMinutes: 15, coordinatorName: nil
    )

    @Test func theDraftStartsAsTheSchoolHasIt() {
        let change = try? OfficeSettingsDraft(stored).change().get()
        #expect(change == OfficeSettingsChange(
            releasePolicy: "on_submission", correctionWindowTeachingDays: 2, dailyCutoffTime: "10:00", sessionGraceMinutes: 15
        ))
    }

    @Test func theDraftReadsArabicIndicDigitsAndKeepsTheBounds() {
        var draft = OfficeSettingsDraft(stored)
        draft.windowDays = "٣"
        draft.graceMinutes = "240"
        #expect((try? draft.change().get())?.correctionWindowTeachingDays == 3)

        draft.windowDays = "6"
        draft.graceMinutes = "241"
        if case .failure(let invalid) = draft.change() {
            #expect(invalid.fields == [.window, .grace])
        } else {
            Issue.record("a window over five days and a grace over 240 minutes must not be sent")
        }

        draft.windowDays = ""
        if case .failure(let invalid) = draft.change() {
            #expect(invalid.fields.contains(.window))
        } else {
            Issue.record("an empty window must not be sent")
        }
    }
}
