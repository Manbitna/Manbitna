import Foundation
import Testing
@testable import Manbitna

/// Autosave of a notice draft (017 T050; research R14): a text field's echo is not an edit, and what is typed
/// while a save is under way is neither lost nor left unsaved.
@MainActor
struct ComposeModelTests {
    /// Only the two draft writes do anything; every other operation is refused.
    private final class Inbox: InboxService, @unchecked Sendable {
        var onCreate: (@MainActor () -> Void)?
        private(set) var created: [InboxSchemas.DraftContent] = []
        private(set) var saved: [InboxSchemas.DraftContent] = []
        private let id = "11111111-1111-4111-8111-111111111111"

        func createDraft(_ content: InboxSchemas.DraftContent, key: String) async throws(APIError) -> InboxSchemas.Draft {
            created.append(content)
            if let onCreate { await MainActor.run { onCreate() } }
            return InboxSchemas.Draft(id: id, revision: 1, content: content)
        }

        func saveDraft(_ id: String, _ update: InboxSchemas.DraftUpdate, key: String) async throws(APIError) -> InboxSchemas.Draft {
            saved.append(update.content)
            return InboxSchemas.Draft(id: id, revision: update.expectedRevision + 1, content: update.content)
        }

        func notices(view: InboxNoticeView, childId: String?, cursor: String?) async throws(APIError) -> InboxSchemas.NoticePage { throw .unauthenticated }
        func notice(_ id: String) async throws(APIError) -> InboxSchemas.NoticeDetail { throw .unauthenticated }
        func history(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.History { throw .unauthenticated }
        func opened(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt { throw .unauthenticated }
        func acknowledge(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt { throw .unauthenticated }
        func recipients(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.StatusPage { throw .unauthenticated }
        func remind(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.ReminderResult { throw .unauthenticated }
        func correct(_ id: String, _ correction: InboxSchemas.Correction, key: String) async throws(APIError) -> InboxSchemas.NoticeRef { throw .unauthenticated }
        func archive(_ id: String, _ archive: InboxSchemas.Archive, key: String) async throws(APIError) -> InboxSchemas.NoticeRef { throw .unauthenticated }
        func drafts(cursor: String?) async throws(APIError) -> InboxSchemas.Drafts { throw .unauthenticated }
        func draft(_ id: String) async throws(APIError) -> InboxSchemas.Draft { throw .unauthenticated }
        func preview(draft id: String) async throws(APIError) -> InboxSchemas.Preview { throw .unauthenticated }
        func publish(draft id: String, _ publish: InboxSchemas.Publish, key: String) async throws(APIError) -> InboxSchemas.NoticeRef { throw .unauthenticated }
        func options(_ kind: InboxOptionKind, cursor: String?) async throws(APIError) -> InboxSchemas.Options { throw .unauthenticated }
        func threads(view: InboxThreadView, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadPage { throw .unauthenticated }
        func thread(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadDetail { throw .unauthenticated }
        func startThread(_ input: InboxSchemas.ThreadInput, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { throw .unauthenticated }
        func message(_ thread: String, _ message: InboxSchemas.Message, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { throw .unauthenticated }
        func review(_ thread: String, _ review: InboxSchemas.Review, key: String) async throws(APIError) -> InboxSchemas.ThreadDetail { throw .unauthenticated }
        func assign(_ thread: String, _ assignment: InboxSchemas.Assignment, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { throw .unauthenticated }
        func resolve(_ thread: String, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { throw .unauthenticated }
        func preferences() async throws(APIError) -> InboxSchemas.NotificationPreferences { throw .unauthenticated }
        func setEmail(enabled: Bool, key: String) async throws(APIError) { throw .unauthenticated }
        func settings() async throws(APIError) -> InboxSchemas.Settings { throw .unauthenticated }
        func setSettings(_ settings: InboxSchemas.Settings, key: String) async throws(APIError) -> InboxSchemas.Settings { throw .unauthenticated }
        func children() async throws(APIError) -> [InboxChild] { throw .unauthenticated }
    }

    private func model(_ inbox: Inbox) -> ComposeModel {
        let recovery = DraftRecovery(
            scope: DraftScope(session: "session", schoolId: "school", membershipId: "membership"),
            keys: InMemoryDraftKeyStore(),
            directory: FileManager.default.temporaryDirectory.appendingPathComponent("compose-\(UUID().uuidString)", isDirectory: true),
            now: { Date() }
        )
        return ComposeModel(service: inbox, recovery: recovery, routeId: nil, actions: InboxActions())
    }

    private func content(_ body: String) -> NoticeDraftContent {
        NoticeDraftContent(
            body: body, selection: NoticeDraftSelection(mode: .allGuardians),
            flags: NoticeDraftFlags(important: false, requestAcknowledgement: false, pinUntil: nil)
        )
    }

    @Test func aTextFieldEchoingItsValueIsNotAnEdit() async throws {
        let model = model(Inbox())
        await model.start()
        model.change(content("Parents meeting"))
        await model.persist(preview: false)
        #expect(model.edit?.dirty == false)

        model.change(try #require(model.edit).content)
        #expect(model.edit?.dirty == false, "the echo of what was saved must not queue another save")
    }

    @Test func textTypedWhileASaveIsUnderWayIsKeptAndSavedNext() async throws {
        let inbox = Inbox()
        let model = model(inbox)
        await model.start()
        model.change(content("Parents"))
        inbox.onCreate = { model.change(self.content("Parents meeting")) }

        await model.persist(preview: false)

        #expect(inbox.created.map(\.body) == ["Parents"])
        #expect(inbox.saved.map(\.body) == ["Parents meeting"], "the later text is saved by the next round")
        #expect(model.edit?.content.body == "Parents meeting")
        #expect(model.edit?.dirty == false)
    }
}
