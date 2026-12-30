import Foundation
import Testing
@testable import Manbitna

// 040 behaviour notes T029: the compose sheet's rules, the register row's action, and the notes outbox (FR-003):
// notes leave after the register's marks, once, with the same `clientNoteId`; a refusal keeps the note with its
// reason. Fictional data only.

/// The fake school of the register tests, answering the 040 note call too and logging the order of arrivals.
actor NoteSchool: RegisterSyncAPI, BehaviourNoteSyncAPI {
    let marks: FakeSchool
    /// "marks" for a sync that reached the school, "note:<clientNoteId>" for a note.
    private(set) var log: [String] = []
    /// Every note attempt's id, reached or not.
    private(set) var noteAttempts: [String] = []
    private var noteFailures: [APIError] = []
    private var stored: Set<String> = []

    init(roster: [String]) { marks = FakeSchool(roster: roster) }

    func failNotes(_ failure: APIError...) { noteFailures += failure }

    func syncRegister(membershipId: String, sessionId: String, body: SyncBody, token: String) async throws(APIError) -> SyncReceipt {
        let receipt = try await marks.syncRegister(membershipId: membershipId, sessionId: sessionId, body: body, token: token)
        log.append("marks")
        return receipt
    }

    func register(membershipId: String, sessionId: String, token: String) async throws(APIError) -> RegisterSnapshot {
        try await marks.register(membershipId: membershipId, sessionId: sessionId, token: token)
    }

    func myRegisters(membershipId: String, from: String, to: String, token: String) async throws(APIError) -> [RegisterListing] {
        try await marks.myRegisters(membershipId: membershipId, from: from, to: to, token: token)
    }

    /// Idempotent per `clientNoteId`, as the school (a replay returns the stored note).
    func sendBehaviourNote(membershipId: String, sessionId: String, note: QueuedNote, token: String) async throws(APIError) {
        noteAttempts.append(note.clientNoteId)
        if !noteFailures.isEmpty { throw noteFailures.removeFirst() }
        if stored.insert(note.clientNoteId).inserted { log.append("note:\(note.clientNoteId)") }
    }
}

private func queued(_ id: String, pupil: String = "p-1") -> QueuedNote {
    QueuedNote(
        clientNoteId: id, studentId: pupil, kind: .praise, motives: ["praise.helped_classmate"], text: nil,
        audience: .both, groupId: "g-1", createdAt: firstMorning
    )
}

final class BehaviourOutboxTests {
    let root = freshRoot()
    let clock = TestClock()
    let sessions = SessionBox()
    let store: RegisterStore

    init() {
        store = makeStore(root: root, clock: clock)
        sessions.set(verifiedSession("tok-a", teacherA))
    }

    deinit { try? FileManager.default.removeItem(at: root) }

    private func engine(_ school: NoteSchool) -> SyncEngine {
        let sessions = sessions
        let clock = clock
        return SyncEngine(store: store, api: school, session: { sessions.current }, now: { clock.now })
    }

    @Test func aNoteLeavesAfterTheRegistersMarksAndOnlyOnce() async throws {
        let school = NoteSchool(roster: ["p-1", "p-2"])
        let engine = engine(school)
        try await store.recordMarks(teacherA, "s-1", ["p-1": .present, "p-2": .absent])
        try await store.queueNote(teacherA, "s-1", queued("n-1"))

        await engine.send(teacherA, "s-1")
        #expect(await school.log == ["marks", "note:n-1"])
        let r = try #require(await store.register(teacherA, "s-1"))
        #expect(r.notes?.first?.state == .sent)
        #expect(r.noteCount("p-1") == 1, "the row keeps its count on this phone")
        #expect(!r.hasUnsent)

        await engine.send(teacherA, "s-1")
        #expect(await school.noteAttempts == ["n-1"], "a sent note is never sent again")
    }

    @Test func aNoteWaitsWhileTheMarksCannotLeave() async throws {
        let school = NoteSchool(roster: ["p-1"])
        await school.marks.fail(APIError.transport(.offline))
        let engine = engine(school)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        try await store.queueNote(teacherA, "s-1", queued("n-1"))

        await engine.send(teacherA, "s-1")
        #expect(await school.noteAttempts.isEmpty, "never before the marks")
        #expect(await store.queued(teacherA.accountKey, membershipIds: [teacherA.membershipId]).count == 1)

        await engine.send(teacherA, "s-1")
        #expect(await school.log == ["marks", "note:n-1"])
    }

    @Test func aRetryCarriesTheSameClientNoteIdAndANoteAloneIsSentByTheBackgroundSend() async throws {
        let school = NoteSchool(roster: ["p-1"])
        await school.failNotes(APIError.transport(.timeout))
        let engine = engine(school)
        try await store.queueNote(teacherA, "s-1", queued("n-1"))
        try await store.queueNote(teacherA, "s-1", queued("n-1"))
        #expect(await store.register(teacherA, "s-1")?.notes?.count == 1, "the same id is stored once")

        await engine.send(teacherA, "s-1")
        #expect(try #require(await store.register(teacherA, "s-1")).waitingNotes.map(\.state) == [.queued])

        let report = await engine.sendPending()
        #expect(report.attempted == 1)
        #expect(await school.noteAttempts == ["n-1", "n-1"])
        #expect(await school.log == ["note:n-1"])
    }

    @Test func aRefusalKeepsTheNoteWithItsReasonUntilDismissed() async throws {
        let school = NoteSchool(roster: ["p-1"])
        await school.failNotes(.problem(APIProblem(status: 403, code: "forbidden", title: "", errors: ["studentId": "لم تعد تدرّس هذا التلميذ."])))
        let engine = engine(school)
        try await store.queueNote(teacherA, "s-1", queued("n-1"))

        await engine.send(teacherA, "s-1")
        let r = try #require(await store.register(teacherA, "s-1"))
        #expect(r.notes?.first?.state == .blocked)
        #expect(r.notes?.first?.problem == "لم تعد تدرّس هذا التلميذ.")
        #expect(r.hasUnsent, "kept on the phone, never dropped silently")
        #expect(r.noteCount("p-1") == 0)

        await engine.send(teacherA, "s-1")
        #expect(await school.noteAttempts.count == 1, "a refused note is not sent again")

        try await store.dismissNote(teacherA, "s-1", clientNoteId: "n-1")
        #expect(await store.register(teacherA, "s-1") == nil, "nothing else kept the file")
    }

    @Test func aRegisterHoldingOnlyANoteIsNamedBeforeSignOut() async throws {
        try await store.queueNote(teacherA, "s-1", queued("n-1"))
        #expect(await store.unsentMarks(teacherA.accountKey) == 1)
        #expect(await store.unsentRegisters(teacherA.accountKey).map(\.marks) == [1])
    }

    @Test func aRegisterFileWrittenBeforeNotesStillReads() async throws {
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .present)
        let url = store.fileURL(teacherA, "s-1")
        let json = try #require(String(data: Data(contentsOf: url), encoding: .utf8))
        #expect(!json.contains("\"notes\""), "no key until a note is written")
        #expect(await store.register(teacherA, "s-1")?.marks.count == 1)
        #expect(try await store.mutate(teacherA, "s-1") { r, _, _ in r?.notes == nil })
    }
}

// MARK: - Compose

@MainActor
struct BehaviourComposeTests {
    private static let words = BehaviourWire.Compose(
        studentName: "سلمى الهادي", guardianRecipients: 2,
        kinds: [
            .init(kind: .praise, label: "إشادة", motives: [
                .init(key: "praise.helped_classmate", label: "ساعدت زميلتها", other: false),
                .init(key: "praise.other", label: "أخرى", other: true),
            ]),
            .init(kind: .incident, label: "حادثة", motives: [.init(key: "incident.damaged_items", label: "إتلاف أدوات", other: false)]),
        ]
    )

    private func model(
        _ ids: [String] = ["p-1"], load: Result<BehaviourWire.Compose, APIError> = .success(words),
        sent: @escaping @MainActor (BehaviourWire.NewNotes) -> Void = { _ in }
    ) -> BehaviourComposeModel {
        BehaviourComposeModel(
            studentIds: ids, groupId: "g-1",
            load: { _ throws(APIError) in try load.get() },
            preview: { _ throws(APIError) in [] },
            submit: { request in
                sent(request)
                return .sent
            }
        )
    }

    @Test func otherAsksForTextAndAnotherKindDropsTheMotives() async {
        let m = model()
        await m.start()
        m.choose(.praise)
        m.toggle("praise.other")
        #expect(m.needsText && m.textInvalid && !m.canGoOn)
        m.text = "   "
        #expect(m.textInvalid, "blank text is no text")
        m.text = "رتّب القسم بعد الحصة"
        #expect(m.canGoOn)
        m.text = String(repeating: "ب", count: 281)
        #expect(m.textInvalid, "281 characters are refused")
        m.choose(.incident)
        #expect(m.motives.isEmpty && m.motiveChoices.map(\.key) == ["incident.damaged_items"])
    }

    @Test func thereIsNoDefaultAudienceAndEachPupilKeepsOneId() async {
        var requests: [BehaviourWire.NewNotes] = []
        let m = model(["p-1", "p-2"]) { requests.append($0) }
        await m.start()
        m.choose(.praise)
        m.toggle("praise.helped_classmate")
        await m.next()
        #expect(m.step == .audience)
        #expect(m.audience == nil)
        #expect(await m.send() == nil, "nothing leaves without a chosen audience")
        await m.choose(BehaviourWire.Audience.direction)
        #expect(await m.send() == .sent)
        #expect(await m.send() == .sent)
        #expect(requests.count == 2)
        #expect(requests[0].notes == requests[1].notes, "a second tap is the same notes")
        #expect(Set(requests[0].notes.map(\.clientNoteId)).count == 2, "one note per pupil")
        #expect(requests[0].text == nil && requests[0].groupId == "g-1")
    }

    @Test func offlineWithoutThePupilsWordsWritesNothing() async {
        let m = model(load: .failure(.transport(.offline)))
        await m.start()
        #expect(m.needsConnection)
        #expect(m.kindChoices.isEmpty && !m.canGoOn)
    }

    @Test func theRowSaysHowManyNotesTheLessonHas() {
        let ar = L10n(.ar)
        #expect(MbRegisterRow.noteLabel(nil, ar) == ar.t("behaviour-note-button"))
        #expect(MbRegisterRow.noteLabel(0, ar) == ar.t("behaviour-note-button"))
        #expect(MbRegisterRow.noteLabel(2, ar).contains("2"))
    }

    @Test func aBehaviourItemOpensItsRendererAndAnAttentionCardOpensTheNote() {
        #expect(BehaviourCards.routes["behaviour_note"]?("note-1") == SchoolRoute(.BehaviourNotes, id: "note-1"))
        let pending = PendingNotice(membershipId: "a", noticeId: "n", childItem: true, itemType: "behaviour_note")
        let opened = pending.opening(in: SchoolNavigation(scope: "s"), access: SchoolAccess(role: "guardian", permissions: []))
        #expect(opened?.current.route == SchoolRoute(.ChildItem, id: "n", relatedId: "behaviour_note"))
    }

    @Test func theRowCountIsTheSchoolsPlusWhatWaitsAndOfflineThePhonesOwn() {
        var sent = queued("n-1")
        sent.state = .sent
        var refused = queued("n-3")
        refused.state = .blocked
        let phone = [sent, queued("n-2"), refused, queued("n-4", pupil: "p-2")]
        #expect(RegisterNotes.counts(school: ["p-1": 3], phone: phone) == ["p-1": 4, "p-2": 1], "sent notes are in the school's count")
        #expect(RegisterNotes.counts(school: nil, phone: phone) == ["p-1": 2, "p-2": 1], "offline: sent and waiting, refused aside")
    }

    @Test func gendersWordTheAuthorAndUnknownIsTheDefaultForm() {
        let ar = L10n(.ar)
        #expect(BehaviourWords.gendered("behaviour-family-from", "مريم", gender: "female", ar) == ar.t("behaviour-family-from-female", "female", "مريم"))
        #expect(BehaviourWords.gendered("behaviour-family-from", "علي", gender: nil, ar) == ar.t("behaviour-family-from-male", "male", "علي"))
        #expect(BehaviourWords.status(.acknowledgedByDirection, ar, directorGender: "female")
            == ar.t("behaviour-state-acknowledged-direction-female", "female", ""))
    }

    /// 040 FR-046: the role held when writing signs; the role of who withdrew is named.
    @Test func aDirectorSignsAsDirector() {
        let ar = L10n(.ar)
        #expect(BehaviourWords.signedBy("نبيلة حداد", role: "director", gender: "female", ar) == "من المديرة \(isolate("نبيلة حداد"))")
        #expect(BehaviourWords.signedBy("أمينة", role: "teacher", gender: "female", ar) == "من المعلّمة \(isolate("أمينة"))")
        #expect(BehaviourWords.withdrawn(role: "director", gender: "male", ar) == "سحب المدير هذه الملاحظة")
        #expect(BehaviourWords.withdrawn(role: "teacher", gender: "female", ar) == "سحبت المعلّمة هذه الملاحظة")
        #expect(ar.t("behaviour-compose-push-line", "مدرسة النور").contains("مدرسة النور"), "no raw placeholder")
    }

    /// 040 FR-045: done and cancelled are different lines of the history.
    @Test func aFinishedFollowUpIsNotACancelledOne() {
        let ar = L10n(.ar)
        func event(_ done: Bool?) -> BehaviourWire.Event {
            .init(kind: .followUpCleared, followUpDone: done, actorName: "نبيلة", at: Date(timeIntervalSince1970: 0))
        }
        #expect(BehaviourWords.event(event(true), ar) == ar.t("behaviour-event-follow-up-done"))
        #expect(BehaviourWords.event(event(nil), ar) == ar.t("behaviour-event-follow-up-cleared"))
    }

    @Test func onlyTheDirectorHasTheFeedEntryAndATeacherOpensOnlyANote() {
        let roles = ["director", "administrator", "teacher", "finance_officer", "guardian", "student"]
        let feed = roles.filter { SchoolAccess(role: $0, permissions: ["manage_roles"]).allows(.BehaviourNotes) }
        let mine = roles.filter { SchoolAccess(role: $0, permissions: []).allows(.MyBehaviourNotes) }
        #expect(feed == ["director", "teacher"] && mine == ["teacher"], "no administrator, finance officer or family")
        let listed = { (role: String) in
            SchoolSections.places(SchoolAccess(role: role, permissions: [])).flatMap(\.tabs).map(\.page)
        }
        #expect(listed("director").contains(.BehaviourNotes) && !listed("director").contains(.MyBehaviourNotes))
        #expect(listed("teacher").contains(.MyBehaviourNotes) && !listed("teacher").contains(.BehaviourNotes))
        #expect(!listed("administrator").contains(.BehaviourNotes))
    }
}
