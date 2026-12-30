import Foundation
import Testing
@testable import Manbitna

/// 030 FR-003: the unsent text and its id survive a failed send and go when the school or role changes.
@MainActor
struct SuggestionDraftTests {
    private final class School: @unchecked Sendable {
        var scope: String? = "school-a/teacher"
    }

    private final class Service: SuggestionsService, @unchecked Sendable {
        var offline = true
        var sends: [(id: String, text: String)] = []
        /// What the school already holds under the id, when an earlier try did arrive.
        var stored: String?
        var onSend: () -> Void = {}

        func send(id: String, text: String, title: String?) async throws(APIError) -> SugWire.Suggestion {
            sends.append((id, text))
            onSend()
            if offline { throw APIError.transport(.offline) }
            return .init(id: id, text: stored ?? text, sentAt: Date(), state: .received, version: 1, unseen: false)
        }

        func access() async throws(APIError) -> SugWire.Access { throw APIError.transport(.offline) }
        func get(_ id: String) async throws(APIError) -> SugWire.Suggestion { throw APIError.transport(.offline) }
        func act(_ id: String, version: Int, state: String, explanation: String?, correctionReason: String?) async throws(APIError) -> SugWire.Suggestion {
            throw APIError.transport(.offline)
        }
        func participation(staff: Bool, guardians: Bool, reason: String) async throws(APIError) -> SugWire.Access { throw APIError.transport(.offline) }
    }

    private func make() -> (School, Service, SuggestionDraft) {
        let (school, service) = (School(), Service())
        return (school, service, SuggestionDraft(service: service) { school.scope })
    }

    @Test func aFailedSendKeepsTextAndId() async {
        let (_, service, draft) = make()
        draft.text = "  تغيير القاعات \n"
        #expect(await draft.send() == false)
        #expect(draft.text == "  تغيير القاعات \n")
        #expect(draft.failure == .transport(.offline))
        let id = draft.sendId

        service.offline = false
        #expect(await draft.send())
        #expect(service.sends.map(\.id) == [id, id])
        #expect(service.sends.last?.text == "تغيير القاعات")
        #expect(draft.text.isEmpty)
        #expect(draft.sendId == nil)

        draft.text = "next"
        await draft.send()
        #expect(service.sends.last?.id != id)
    }

    @Test func anotherSchoolOrRoleClearsTheDraftAndSendsNothing() async {
        let (school, service, draft) = make()
        draft.text = "idea"
        await draft.send()
        school.scope = "school-a/guardian"
        service.offline = false
        #expect(await draft.send() == false)
        #expect(service.sends.count == 1)
        #expect(draft.text.isEmpty)
        #expect(draft.sendId == nil)
        #expect(draft.failure == nil)
    }

    @Test func aChangeWhileSendingShowsNothingFromTheOldContext() async {
        let (school, service, draft) = make()
        draft.text = "idea"
        service.offline = false
        service.onSend = { school.scope = nil }
        #expect(await draft.send() == false)
        #expect(!draft.sent)
        #expect(draft.text.isEmpty)
    }

    @Test func textEditedAfterALostAcknowledgementIsNotDropped() async {
        let (_, service, draft) = make()
        draft.text = "first"
        await draft.send()
        service.offline = false
        service.stored = "first"
        draft.text = "first and more"
        #expect(await draft.send())
        #expect(draft.text == "first and more")
        #expect(draft.sendId == nil)
    }

    @Test func theLimitCountsCodePointsAsTheSchoolDoes() {
        #expect(SuggestionText.valid(String(repeating: "ع", count: 1000)))
        #expect(!SuggestionText.valid(String(repeating: "عَ", count: 501)))
        #expect(!SuggestionText.valid(" \n\t "))
    }

    @Test func theEntryNeedsTheSchoolsAnswerAndIsNeverAStudents() {
        #expect(!MessagesSegments.segments(SchoolAccess(role: "teacher", permissions: [])).contains(.Suggestions))
        #expect(MessagesSegments.segments(SchoolAccess(role: "teacher", permissions: [], suggestionBox: true)).contains(.Suggestions))
        #expect(SchoolAccess(role: "teacher", permissions: []).allows(.Suggestions))
        #expect(!SchoolAccess(role: "student", permissions: [], suggestionBox: true).allows(.Suggestions))
    }

    @Test func requestsDoNotRepeatTheApiPrefix() async {
        final class Paths: URLProtocol, @unchecked Sendable {
            nonisolated(unsafe) static var seen: [String] = []
            override class func canInit(with request: URLRequest) -> Bool { true }
            override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
            override func startLoading() {
                Self.seen.append(request.url?.path ?? "")
                client?.urlProtocol(self, didFailWithError: URLError(.notConnectedToInternet))
            }
            override func stopLoading() {}
        }
        struct NoCredentials: APICredentials {
            func bearerToken() async -> String? { nil }
            func language() async -> String? { nil }
            func sessionRejected() async {}
        }
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [Paths.self]
        let api = API(baseURL: URL(string: "https://example.test/api/v1")!, credentials: NoCredentials(), session: URLSession(configuration: configuration))
        let id = "0190a000-0000-7000-8000-000000000001"
        _ = try? await LiveSuggestionsService(client: api.suggestions, membershipId: id).access()
        #expect(Paths.seen == ["/api/v1/m/\(id)/suggestions/access"])
    }

    /// 030 FR-005: the list reads the school's RFC 3339 times, with and without a fraction of a second.
    @Test func aQueuePageOfSuggestionsDecodesItsTimes() throws {
        func page(_ at: String) -> Data {
            Data("""
            {"items": [{"id": "s-1", "text": "تغيير القاعات", "sentAt": "\(at)", "state": "received", "version": 1, "unseen": true,
              "events": [{"state": "received", "at": "\(at)"}]}],
             "views": [{"key": "open", "count": 1}], "total": 1, "next_cursor": null}
            """.utf8)
        }
        for at in ["2026-12-28T09:30:00+01:00", "2026-12-28T09:30:00.123456+00:00"] {
            let answer = try QueuePage<SugWire.Suggestion>.decode(page(at))
            #expect(answer.items.map(\.id) == ["s-1"])
            #expect(answer.count(of: "open") == 1)
        }
    }
}
