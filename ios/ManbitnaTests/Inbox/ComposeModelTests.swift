import Foundation
import Testing
@testable import Manbitna

/// Autosave of a notice draft (017 T050; research R14): a text field's echo is not an edit, and what is typed
/// while a save is under way is neither lost nor left unsaved.
@MainActor
struct ComposeModelTests {
    /// Only the two draft writes do anything; every other operation is refused.
    private final class Inbox: InboxService, @unchecked Sendable {
        /// The next write fails as when the connection drops.
        var offline = false
        private(set) var messages: [String] = []
        private(set) var published = 0
        var noticeJSON: String?
        var threadJSON: String?
        private func answer<T: Decodable>(_ json: String?) throws(APIError) -> T {
            guard let json else { throw .unauthenticated }
            let decoder = JSONDecoder()
            decoder.dateDecodingStrategy = .iso8601
            do { return try decoder.decode(T.self, from: Data(json.utf8)) } catch { throw .transport(.unrecognized) }
        }
        var onCreate: (@MainActor () -> Void)?
        private(set) var created: [InboxSchemas.DraftContent] = []
        private(set) var saved: [InboxSchemas.DraftContent] = []
        var existing: InboxSchemas.Draft?
        var publishFailure: APIError?
        var previewed: InboxSchemas.Preview?
        private(set) var previews = 0
        private let id = "11111111-1111-4111-8111-111111111111"

        func createDraft(_ content: InboxSchemas.DraftContent, key: String) async throws(APIError) -> InboxSchemas.Draft {
            if offline { throw .transport(.offline) }
            created.append(content)
            if let onCreate { await MainActor.run { onCreate() } }
            return InboxSchemas.Draft(id: id, revision: 1, content: content)
        }

        func saveDraft(_ id: String, _ update: InboxSchemas.DraftUpdate, key: String) async throws(APIError) -> InboxSchemas.Draft {
            saved.append(update.content)
            return InboxSchemas.Draft(id: id, revision: update.expectedRevision + 1, content: update.content)
        }

        func notices(view: InboxNoticeView, childId: String?, cursor: String?) async throws(APIError) -> InboxSchemas.NoticePage { throw .unauthenticated }
        func notice(_ id: String) async throws(APIError) -> InboxSchemas.NoticeDetail { try answer(noticeJSON) }
        func history(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.History { throw .unauthenticated }
        func opened(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt { throw .unauthenticated }
        func acknowledge(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt { throw .unauthenticated }
        func recipients(_ id: String, cursor: String?, view: String?, q: String) async throws(APIError) -> InboxSchemas.StatusPage { throw .unauthenticated }
        func pdf(_ list: InboxList, state: MbDataViewState) async throws(APIError) -> Data { throw .unauthenticated }
        func remind(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.ReminderResult { throw .unauthenticated }
        func correct(_ id: String, _ correction: InboxSchemas.Correction, key: String) async throws(APIError) -> InboxSchemas.NoticeRef { throw .unauthenticated }
        func archive(_ id: String, _ archive: InboxSchemas.Archive, key: String) async throws(APIError) -> InboxSchemas.NoticeRef { throw .unauthenticated }
        func drafts(cursor: String?) async throws(APIError) -> InboxSchemas.Drafts { throw .unauthenticated }
        func draft(_ id: String) async throws(APIError) -> InboxSchemas.Draft {
            guard let existing else { throw .unauthenticated }
            return existing
        }
        func preview(draft id: String) async throws(APIError) -> InboxSchemas.Preview {
            previews += 1
            guard let previewed else { throw .unauthenticated }
            return previewed
        }
        func publish(draft id: String, _ publish: InboxSchemas.Publish, key: String) async throws(APIError) -> InboxSchemas.NoticeRef {
            published += 1
            throw publishFailure ?? .unauthenticated
        }
        func options(_ kind: InboxOptionKind, cursor: String?) async throws(APIError) -> InboxSchemas.Options { throw .unauthenticated }
        func threads(view: InboxThreadView, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadPage { throw .unauthenticated }
        func thread(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadDetail { try answer(threadJSON) }
        func startThread(_ input: InboxSchemas.ThreadInput, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { try wrote(input.body) }
        func message(_ thread: String, _ message: InboxSchemas.Message, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { try wrote(message.body) }
        private func wrote(_ text: String) throws(APIError) -> InboxSchemas.ThreadRef {
            if offline { throw .transport(.offline) }
            messages.append(text)
            return InboxSchemas.ThreadRef(id: "t")
        }
        func review(_ thread: String, _ review: InboxSchemas.Review, key: String) async throws(APIError) -> InboxSchemas.ThreadDetail { throw .unauthenticated }
        func assign(_ thread: String, _ assignment: InboxSchemas.Assignment, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { throw .unauthenticated }
        func resolve(_ thread: String, key: String) async throws(APIError) -> InboxSchemas.ThreadRef { throw .unauthenticated }
        func preferences() async throws(APIError) -> InboxSchemas.NotificationPreferences { throw .unauthenticated }
        func settings() async throws(APIError) -> InboxSchemas.Settings { throw .unauthenticated }
        func setSettings(_ settings: InboxSchemas.Settings, key: String) async throws(APIError) -> InboxSchemas.Settings { throw .unauthenticated }
        func children() async throws(APIError) -> [InboxChild] { throw .unauthenticated }
    }

    /// 046 T018: only a previewed draft is published, ten at most, and a refused one is not counted as sent.
    @Test func aBulkPublishSendsOnlyWhatWasPreviewed() async {
        let inbox = Inbox()
        let recovery = DraftRecovery(
            scope: DraftScope(session: "session", schoolId: "school", membershipId: "membership"),
            keys: InMemoryDraftKeyStore(),
            directory: FileManager.default.temporaryDirectory.appendingPathComponent("drafts-\(UUID().uuidString)", isDirectory: true),
            now: { Date() }
        )
        let publisher = DraftsPublisher(service: inbox, recovery: recovery)
        let drafts = (1...12).map { (id: "d\($0)", label: "Draft \($0)") }

        let unready = await publisher.review(drafts)
        #expect(unready.count == 10 && unready.allSatisfy { $0.preview == nil })
        #expect(await publisher.publish(unready) == (sent: 0, total: 0))

        inbox.previewed = InboxSchemas.Preview(
            schoolName: "School", classLabels: [], recipientCount: 3, draftRevision: 1,
            audienceDigest: String(repeating: "a", count: 64)
        )
        inbox.publishFailure = .transport(.offline)
        let ready = await publisher.review(Array(drafts.prefix(2)))
        #expect(await publisher.publish(ready) == (sent: 0, total: 2))
    }

    private func model(_ inbox: Inbox, routeId: String? = nil, initial: NoticeDraftContent? = nil) -> ComposeModel {
        let recovery = DraftRecovery(
            scope: DraftScope(session: "session", schoolId: "school", membershipId: "membership"),
            keys: InMemoryDraftKeyStore(),
            directory: FileManager.default.temporaryDirectory.appendingPathComponent("compose-\(UUID().uuidString)", isDirectory: true),
            now: { Date() }
        )
        return ComposeModel(service: inbox, recovery: recovery, routeId: routeId, actions: InboxActions(), initial: initial)
    }

    private func content(_ body: String) -> NoticeDraftContent {
        NoticeDraftContent(
            body: body, selection: NoticeDraftSelection(mode: .allGuardians),
            flags: NoticeDraftFlags(important: false, requestAcknowledgement: false, pinUntil: nil)
        )
    }

    /// 044 FR-017, FR-018: a notice addressed from Spotlight opens with its audience and is saved only once edited.
    @Test func aSpotlightAudienceOpensUnsavedUntilEdited() async throws {
        let inbox = Inbox()
        let groups = NoticeDraftContent.spotlight(["groups": "g1,g2", "recipients": "guardians"])
        #expect(groups?.selection == NoticeDraftSelection(mode: .groups, groupIds: ["g1", "g2"], groupRecipients: .guardians))
        let pupil = NoticeDraftContent.spotlight(["student": "s1", "recipients": "guardians"])
        #expect(pupil?.selection == NoticeDraftSelection(mode: .pupils, studentIds: ["s1"]))
        #expect(NoticeDraftContent.spotlight([:]) == nil)

        let compose = model(inbox, initial: groups)
        await compose.start()
        #expect(compose.edit?.content == groups && compose.edit?.dirty == false && compose.edit?.id == nil)
        await compose.autosaveWhenQuiet(delay: .zero)
        #expect(inbox.created.isEmpty)

        var typed = try #require(groups)
        typed.body = "اجتماع الأولياء"
        compose.change(typed)
        await compose.autosaveWhenQuiet(delay: .zero)
        #expect(inbox.created.count == 1)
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
        inbox.onCreate = {
            #expect(model.canEdit, "a save on its own never takes the field from the person")
            model.change(self.content("Parents meeting"))
        }

        await model.persist(preview: false)

        #expect(inbox.created.map(\.body) == ["Parents"])
        #expect(inbox.saved.map(\.body) == ["Parents meeting"], "the later text is saved by the next round")
        #expect(model.edit?.content.body == "Parents meeting")
        #expect(model.edit?.dirty == false)
    }

    // 005 FR-029, T075: a selected-pupils draft is shown read-only and saved back with the same audience.
    private static let pupils = ["22222222-2222-4222-8222-222222222222", "33333333-3333-4333-8333-333333333333"]
    private static let pupilsJSON = """
    {"id":"44444444-4444-4444-8444-444444444444","revision":3,"content":{"body":"Trip","flags":{"important":false,"requestAcknowledgement":false,"pinUntil":null},
     "selection":{"mode":"pupils","studentIds":["\(pupils[0])","\(pupils[1])"]}}}
    """

    private func pupilsInbox() throws -> Inbox {
        let inbox = Inbox()
        inbox.existing = try JSONDecoder().decode(InboxSchemas.Draft.self, from: Data(Self.pupilsJSON.utf8))
        inbox.previewed = InboxSchemas.Preview(
            schoolName: "School", classLabels: [], recipientCount: 3, draftRevision: 3,
            audienceDigest: String(repeating: "a", count: 64),
            pupils: Self.pupils.enumerated().map {
                InboxSchemas.PupilPreview(studentId: $1, label: "Pupil \($0 + 1)", recipientCount: 1, flagged: false)
            }
        )
        return inbox
    }

    @Test func aPupilsDraftKeepsItsModeAndShowsTheNamesFromThePreview() async throws {
        let inbox = try pupilsInbox()
        let model = model(inbox, routeId: "44444444-4444-4444-8444-444444444444")
        await model.start()
        let selection = try #require(model.edit).content.selection
        #expect(selection.mode == .pupils && selection.studentIds == Self.pupils && selection.isChosen)
        #expect(model.pupilNames == ["Pupil 1", "Pupil 2"])
        #expect(inbox.previews == 1)
    }

    @Test func savingTheTextOfAPupilsDraftSendsTheSameModeAndPupils() async throws {
        let inbox = try pupilsInbox()
        let model = model(inbox, routeId: "44444444-4444-4444-8444-444444444444")
        await model.start()
        var next = try #require(model.edit).content
        next.body = "Trip on Friday"
        model.change(next)
        await model.persist(preview: false)

        let sent = try #require(inbox.saved.last)
        #expect(sent.body == "Trip on Friday")
        #expect(sent.selection.mode == .pupils)
        #expect(sent.selection.studentIds == Self.pupils)
        #expect(model.edit?.content.selection.mode == .pupils && model.edit?.dirty == false)
    }

    @Test func aPupilsNameListThatCannotBeReadStillLeavesTheCount() async throws {
        let inbox = try pupilsInbox()
        inbox.previewed = nil
        let model = model(inbox, routeId: "44444444-4444-4444-8444-444444444444")
        await model.start()
        #expect(model.pupilNames == nil)
        #expect(model.edit?.content.selection.studentIds?.count == 2)
    }

    // 005 FR-030: the school's 422 `pupils_unconfirmed` is told in the app's own words, in the usual banner.
    @Test func publishingAPupilsDraftWithAPupilWhoReachesNobodyShowsTheNoRecipientSentence() async throws {
        let inbox = try pupilsInbox()
        inbox.publishFailure = .problem(APIProblem(status: 422, code: "pupils_unconfirmed", title: "Server title", errors: nil))
        let model = model(inbox, routeId: "44444444-4444-4444-8444-444444444444")
        await model.start()
        var next = try #require(model.edit).content
        next.body = "Trip"
        model.change(next)
        await model.persist(preview: true)
        #expect(model.edit?.preview != nil)

        await model.publish()
        #expect(model.publishedId == nil)
        #expect(model.edit?.preview == nil, "the review closes so the refusal is read on the screen")
        let error = try #require(model.actions.error)
        let l10n = L10n(.en)
        #expect(error.inboxMessage(l10n) == l10n.t("inbox-publish-pupils-no-recipient"))
        #expect(error.inboxMessage(l10n) != "Server title")
        // Any other refusal keeps the school's own sentence.
        let other = APIError.problem(APIProblem(status: 422, code: "validation_failed", title: "Other title", errors: nil))
        #expect(other.inboxMessage(l10n) == "Other title")
    }

    // 005 FR-037 to FR-043.

    private func preview(_ count: Int, excluded: Int? = nil) -> InboxSchemas.Preview {
        InboxSchemas.Preview(
            schoolName: "School", classLabels: [], recipientCount: count, excludedUnverifiedCount: excluded, draftRevision: 1,
            audienceDigest: String(repeating: "a", count: 64)
        )
    }

    @Test func aNoticeForNobodyIsNotSentAndSaysWhy() async throws {
        let inbox = Inbox()
        inbox.previewed = preview(0, excluded: 3)
        let model = model(inbox)
        await model.start()
        model.change(content("Parents meeting"))
        await model.persist(preview: true)
        #expect(model.reachesNobody)
        await model.publish()
        #expect(inbox.published == 0)
        // A race the school refuses is told in the same words, and the drafts' bulk publish leaves it out.
        let l10n = L10n(.ar)
        let refusal = APIError.problem(APIProblem(status: 422, code: "no_recipients", title: "Server title", errors: nil))
        #expect(refusal.inboxMessage(l10n) == l10n.t("inbox-audience-nobody"))
        let recovery = DraftRecovery(
            scope: DraftScope(session: "s", schoolId: "s", membershipId: "m"), keys: InMemoryDraftKeyStore(),
            directory: FileManager.default.temporaryDirectory.appendingPathComponent("drafts-\(UUID().uuidString)", isDirectory: true), now: { Date() }
        )
        #expect(await DraftsPublisher(service: inbox, recovery: recovery).review([(id: "d", label: "d")]).allSatisfy { $0.preview == nil })
    }

    @Test func aNewNoticeHasNoAudienceAndSavesNothingWithoutText() async throws {
        let inbox = Inbox()
        let model = model(inbox)
        await model.start()
        #expect(model.edit?.content.selection.isChosen == false)
        var next = try #require(model.edit).content
        next.selection = NoticeDraftSelection(mode: .groups, groupIds: ["g1"]).withRecipients
        #expect(next.selection.groupRecipients == .guardians && next.selection.isChosen, "choosing a class is enough")
        model.change(next)
        await model.autosaveWhenQuiet(delay: .zero)
        #expect(await model.close() == false)
        #expect(inbox.created.isEmpty)
    }

    @Test func closingWithTextKeepsItInTheDraftsAndSaysSo() async {
        let inbox = Inbox()
        let written = model(inbox)
        await written.start()
        written.change(content("Parents meeting"))
        #expect(await written.close())
        #expect(inbox.created.map(\.body) == ["Parents meeting"])
        // Without an answer nothing is claimed, and the text is still there.
        inbox.offline = true
        let lost = model(inbox)
        await lost.start()
        lost.change(content("Trip"))
        #expect(await lost.close() == false)
        #expect(lost.edit?.content.body == "Trip")
    }

    private func notice(answered: Bool) -> String {
        """
        {"item":{"id":"n","sequence":1,"publishedAt":"2026-12-01T08:30:00Z","summary":"Text","attribution":{"kind":"office","label":"Office"},
          "flags":{"important":false,"requestAcknowledgement":false,"pinUntil":null},"classLabels":[],"state":"opened","archived":false},
         "body":"Text","canAcknowledge":false,"canReplyToOfficeWithoutChild":false,"replyChildren":[{"id":"c","label":"Yacine"}],
         "replyThreads":[\(answered ? #"{"childId":"c","threadId":"t"}"# : "")]}
        """
    }

    @Test func aReplyThatFailsIsNotLostAndTheNextOneOpensTheConversation() async throws {
        let inbox = Inbox()
        inbox.noticeJSON = notice(answered: false)
        let model = NoticeModel(id: "n", service: inbox)
        await model.reload()
        #expect(try #require(model.detail).onlyThread == nil)
        let input = InboxSchemas.ThreadInput(kind: .noticeReply, noticeId: "n", childId: "c", body: "We will come")
        inbox.offline = true
        #expect(await model.reply(input) == nil, "the sheet keeps the text when nothing was sent")
        inbox.offline = false
        inbox.noticeJSON = notice(answered: true)
        #expect(await model.reply(input) == "t")
        #expect(inbox.messages == ["We will come"])
        #expect(model.detail?.onlyThread == "t", "the notice offers the conversation, not an empty form")
    }

    @Test func aMessageEmptiesTheBoxOnlyOnceItIsSent() async {
        let inbox = Inbox()
        inbox.threadJSON = """
        {"thread":{"id":"t","label":"Office","state":"open","updatedAt":"2026-12-01T10:00:00Z","canReply":true,"canAssign":false,"canResolve":false},
         "items":[{"kind":"message","at":"2026-12-01T10:00:00Z","actor":"Office","mine":false,"text":"Welcome"},
                  {"kind":"message","at":"2026-12-01T09:00:00Z","actor":"Nadia","mine":true,"text":"When?"}],"nextCursor":null}
        """
        let model = ThreadModel(id: "t", service: inbox)
        await model.load()
        #expect(model.entries.reversed().map(\.text) == ["When?", "Welcome"])
        model.text = "Thank you"
        inbox.offline = true
        await model.send()
        #expect(model.text == "Thank you" && model.writing.canRetry)
        inbox.offline = false
        await model.send()
        #expect(model.text.isEmpty && inbox.messages == ["Thank you"])
    }
}
