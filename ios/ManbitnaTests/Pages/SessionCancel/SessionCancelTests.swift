import Foundation
import Testing
@testable import Manbitna

/// 038 FR-047 to FR-061 on the iPhone. Fictional data.
@MainActor @Suite struct SessionCancelTests {
    static func preview(revision: String = "r1", cancelled: Bool = false) throws -> PresenceWire.SessionCancelPreview {
        try JSONDecoder().decode(PresenceWire.SessionCancelPreview.self, from: Data("""
        {"sessionId":"s1","revision":"\(revision)","sessionLabel":"الأولى أ · الإثنين 14 ديسمبر · 14:00","teacherName":"أمينة بوزيد",
         "status":"\(cancelled ? "cancelled" : "scheduled")","canCancel":\(!cancelled),"refusal":null,"canRestore":\(cancelled),
         "canCallGuardians":false,"openPresenceGroupId":null,"reasonRequired":true,"noticeOffered":true,"noticeTicked":true,
         "guardianCount":18,"noticePreview":"أُلغيت الحصة","callOffered":true,"callTicked":true,"officeWillBeAlerted":false,
         "call":{"pupilCount":12,"recipientCount":18,"withoutAppCount":3,"excluded":[],"messagePreview":"نرجو حضوركم"}}
        """.utf8))
    }

    final class FakeService: SessionCancelService, @unchecked Sendable {
        var next: PresenceWire.SessionCancelPreview
        var refusal: APIError?
        var sent: [PresenceWire.SessionCancelInput] = []
        var seenCount = 0

        init(_ next: PresenceWire.SessionCancelPreview) { self.next = next }

        func preview(_ sessionId: String) async throws(APIError) -> PresenceWire.SessionCancelPreview { next }
        func cancel(_ sessionId: String, _ input: PresenceWire.SessionCancelInput) async throws(APIError) -> String? {
            sent.append(input)
            if let refusal { throw refusal }
            next.status = "cancelled"
            next.canCancel = false
            next.canRestore = true
            return input.callGuardians ? "g1" : nil
        }
        func restore(_ sessionId: String) async throws(APIError) { next.status = "scheduled" }
        func callGuardians(_ sessionId: String, waitingPlace: String?) async throws(APIError) -> String? { "g2" }
        func seen(_ sessionId: String) async throws(APIError) { seenCount += 1 }
    }

    @Test func aReasonIsAskedForThenTheChoicesAreSentAndThePageShowsTheResult() async throws {
        let service = FakeService(try Self.preview())
        let model = SessionCancelModel(service: service, sessionId: "s1", office: true)
        await model.load()
        #expect(model.notify && model.call.askGuardians)
        #expect(await model.cancel() == nil)
        #expect(model.reasonError == "session-cancel-reason-required")
        model.reason = .other
        model.reasonText = " x "
        _ = await model.cancel()
        #expect(model.reasonError == "session-cancel-reason-text" && service.sent.isEmpty)

        model.reasonText = " عطل في الكهرباء "
        model.call.waitingPlace = " "
        #expect(await model.cancel() == "g1")
        let sent = try #require(service.sent.first)
        #expect(sent.revision == "r1" && sent.reason == .other && sent.reasonText == "عطل في الكهرباء" && sent.waitingPlace == nil)
        #expect(sent.notifyFamilies && sent.callGuardians)
        #expect(model.preview?.status == "cancelled" && model.done == "session-cancel-done")
        #expect(service.seenCount == 1)
        await model.restore()
        #expect(model.preview?.status == "scheduled" && model.done == "session-restore-done")
    }

    @Test func aLostConnectionKeepsTheSameConfirmAndAChangedLessonReloadsIt() async throws {
        let service = FakeService(try Self.preview())
        let model = SessionCancelModel(service: service, sessionId: "s1", office: false)
        await model.load()
        model.reason = .tooFewPupils
        service.refusal = .transport(.offline)
        _ = await model.cancel()
        let changed = try JSONDecoder().decode(APIProblem.self, from: Data(#"{"status":409,"code":"session_changed","title":"تغيّرت"}"#.utf8))
        service.refusal = .problem(changed)
        service.next = try Self.preview(revision: "r2")
        _ = await model.cancel()
        #expect(service.sent[0].cancellationId == service.sent[1].cancellationId)
        #expect(model.failure != nil && model.reason == .tooFewPupils)
        service.refusal = nil
        _ = await model.cancel()
        #expect(service.sent[2].revision == "r2" && service.sent[2].cancellationId != service.sent[1].cancellationId)
        #expect(service.seenCount == 0)
    }

    @Test func theCardAndTheAlertOpenTheSessionAndAFamilyNeverDoes() throws {
        #expect(PresenceCards.routes["session"]?("s1") == SchoolRoute(.Register, id: "s1"))
        #expect(PresenceCards.routes["session_cancellation"]?("s1") == SchoolRoute(.SessionCancellation, id: "s1"))
        #expect(PresenceCards.routes["student"]?("p1") == SchoolRoute(.StudentRecord, id: "p1"))
        #expect(SchoolAccess(role: "teacher", permissions: []).allows(.SessionCancellation))
        #expect(!SchoolAccess(role: "guardian", permissions: []).allows(.SessionCancellation))
        #expect(!SchoolRoute(.SessionCancellation).hasRequiredArguments)
        #expect(SessionCancelEntry.action(try Self.preview())?.0 == "session-cancel-action")
        #expect(SessionCancelEntry.action(try Self.preview(cancelled: true))?.0 == "session-restore-action")
    }
}
