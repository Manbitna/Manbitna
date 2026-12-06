#if DEMO
import Foundation
import Testing
@testable import Manbitna

/// The demo mailbox's reading (010 US4, FR-012): more pages added and a failure said in words.
@MainActor
struct DemoMailboxModelTests {
    private final class Pages: @unchecked Sendable {
        private let lock = NSLock()
        private var cursors: [String?] = []
        func record(_ cursor: String?) { lock.withLock { cursors.append(cursor) } }
        var all: [String?] { lock.withLock { cursors } }
    }

    private struct StubService: DemoMailboxService {
        var results: [String?: Result<DemoMailboxPage, APIError>]
        let pages = Pages()

        func mailbox(cursor: String?) async throws(APIError) -> DemoMailboxPage {
            pages.record(cursor)
            return try (results[cursor] ?? .failure(.transport(.offline))).get()
        }
    }

    private func message(_ id: String) -> DemoMailboxMessage {
        DemoMailboxMessage(
            id: id, kind: "invitation", recipient: "a@example.test", subject: "S\(id)", body: "B", createdAt: "2026-12-03T13:30:00Z"
        )
    }

    @Test func aNextPageIsAddedAndAResetReplacesIt() async {
        let service = StubService(results: [
            nil: .success(DemoMailboxPage(messages: [message("1")], nextCursor: "c2")),
            "c2": .success(DemoMailboxPage(messages: [message("2")], nextCursor: nil)),
        ])
        let model = DemoMailboxModel(service: service)

        await model.load()
        await model.load(reset: false)
        #expect(model.messages.map(\.id) == ["1", "2"])
        #expect(model.nextCursor == nil)

        await model.load(reset: false)
        #expect(service.pages.all == [nil, "c2"])

        await model.load()
        #expect(model.messages.map(\.id) == ["1"])
        #expect(model.nextCursor == "c2")
    }

    @Test func aFailureSaysWhyInWordsNeverWithExceptionText() async {
        let model = DemoMailboxModel(service: StubService(results: [:]))

        await model.load()

        #expect(model.notice == DemoNotice(message: .fluent("offline-issue-offline"), isError: true))
        #expect(model.messages.isEmpty)
        #expect(!model.loading)
    }
}
#endif
