import Foundation
import Scheduling003
import Testing
@testable import Manbitna

/// 039: the wire (R13), the extra mark (FR-017, FR-018), the form's rules (FR-001 to FR-015, FR-025), the list's
/// filters (FR-019) and where cards and staff pushes open (R13, FR-034).
@MainActor @Suite struct ExtraSessionsTests {
    // MARK: Wire

    private static func sessionJSON(extra: String, cancelReason: String = "null", status: String = "scheduled") -> String {
        """
        {"id":"s-1","group":{"id":"g-1","label":"الحفظ أ"},"session_date":"2026-12-15","start_time":"16:00","end_time":"17:00",
         "status":"\(status)","cancel_reason":\(cancelReason),"cancel_note":null,"room":null,"teacher":{"id":"t-1","name":"أمينة بوزيد"},
         "extra":\(extra == "null" ? "false" : "true"),"extra_session":\(extra),"changes":[],"needs_teacher":"none","cover":null}
        """
    }

    private func decodeSession(_ json: String) throws -> Scheduling003.Components.Schemas.SessionView {
        try JSONDecoder().decode(Scheduling003.Components.Schemas.SessionView.self, from: Data(json.utf8))
    }

    @Test func aSessionDecodesWithAndWithoutItsExtraPart() throws {
        let plain = FamilySession(try decodeSession(Self.sessionJSON(extra: "null")))
        #expect(plain.extraSession == nil && !plain.extra)
        let extra = FamilySession(try decodeSession(Self.sessionJSON(extra: #"{"type":"مراجعة إضافية","note":"أحضروا المصحف"}"#)))
        #expect(extra.extra && extra.extraSession == ExtraMark(type: "مراجعة إضافية", note: "أحضروا المصحف"))
        let noNote = FamilySession(try decodeSession(Self.sessionJSON(extra: #"{"type":"أخرى","note":null}"#)))
        #expect(noNote.extraSession == ExtraMark(type: "أخرى", note: nil))
    }

    @Test func aSessionTheTeacherCancelledStillDecodes() throws {
        let view = try decodeSession(Self.sessionJSON(extra: #"{"type":"أخرى"}"#, cancelReason: #""teacher""#, status: "cancelled"))
        #expect(view.cancelReason?.rawValue == "teacher" && FamilySession(view).status == "cancelled")
    }

    @Test func aRefusedAddCarriesItsCheck() throws {
        let body = #"""
        {"status":409,"code":"extra_room_taken","title":"تعارض","check":{"findings":[
          {"kind":"room_taken","severity":"block","text":"القاعة 2 محجوزة","field":"room"},
          {"kind":"pupil_overlap","severity":"warn","text":"لدى بعض طلابك حصة","pupils":["سارة"]}],
          "free_rooms":[{"id":"r-3","name":"القاعة 3"}],
          "free_teachers":[{"id":"t-2","name":"ب","free":false,"why_not":"لديه حصة"},{"id":"t-3","name":"ج","free":true,"why_not":null}]}}
        """#
        let problem = try JSONDecoder().decode(APIProblem.self, from: Data(body.utf8))
        let check = try #require(problem.check)
        #expect(problem.code == "extra_room_taken" && check.blocked)
        #expect(check.findings.map(\.field) == ["room", nil] && check.findings[1].pupils == ["سارة"])
        #expect(check.freeRooms == [Sched.Ref(id: "r-3", name: "القاعة 3")])
        #expect(check.teachersFreeFirst.map(\.id) == ["t-3", "t-2"] && check.teachersFreeFirst[1].whyNot == "لديه حصة")
    }

    @Test func aProblemWithoutACheckKeepsItsCode() throws {
        let problem = try JSONDecoder().decode(APIProblem.self, from: Data(#"{"status":409,"code":"extra_not_editable","title":"x","check":7}"#.utf8))
        #expect(problem.code == "extra_not_editable" && problem.check == nil)
    }

    @Test func anEditSendsNullForAClearedRoomNoteAndReason() {
        let input = Extra.Input(groupId: "g-1", date: "2026-12-15", start: "16:00", end: "17:00", roomId: nil, typeId: "ty-1", note: nil, reason: nil)
        let body = ExtraEdit.object(input)
        #expect(body["room_id"] is NSNull && body["note"] is NSNull && body["reason"] is NSNull)
        #expect(body["teacher_id"] == nil && body["group_id"] == nil && body["type_id"] as? String == "ty-1")
        var office = input
        office.teacherId = "t-2"
        #expect(ExtraEdit.object(office)["teacher_id"] as? String == "t-2")
    }

    // MARK: Mark

    @Test func theWeekMarksAnExtraSessionWithItsWordTypeAndNote() throws {
        let days = FamilyWeekLogic.days(today: try #require(LocalDate(iso: "2026-12-15")), weekendDays: [5, 6], offset: 0)
        var extra = FamilySession(
            id: "s-1", group: "الحفظ أ", date: "2026-12-15", start: "16:00", end: "17:00", status: "scheduled",
            cancelNote: nil, room: nil, teacher: "أمينة", extra: true, changes: []
        )
        extra.extraSession = ExtraMark(type: "مراجعة إضافية", note: "أحضروا المصحف")
        var cancelled = extra
        cancelled.id = "s-2"
        cancelled.status = "cancelled"
        let l10n = L10n(.ar)
        let lessons = FamilyWeekLogic.lessons(sessions: [extra, cancelled], days: days, l10n: l10n, digits: SchoolDigits(arabicIndic: false))
        let mark = try #require(lessons.first { $0.id == "s-1" })
        #expect(mark.extra && mark.statusWord == l10n.t("extra-mark") && mark.extraType == "مراجعة إضافية")
        #expect(mark.notes == [l10n.t("extra-notice-note", "أحضروا المصحف")] && mark.room == nil)
        let gone = try #require(lessons.first { $0.id == "s-2" })
        #expect(gone.cancelled && gone.statusWord == l10n.t("schedule-chip-cancelled"))
    }

    @Test func everyKeyTheFeatureBuildsExists() {
        let l10n = L10n(.ar)
        let keys = ["added", "edited", "cancelled", "seen", "notice_sent", "update_sent", "cancel_notice_sent", "flagged"].map(ExtraHistoryWords.event)
            + ["web", "android", "iphone", "mcp", "system"].map(ExtraHistoryWords.channel)
        for key in keys { #expect(l10n.t(key) != key, "\(key)") }
        #expect(ExtraHistoryWords.text(ExtraHistoryWords.event("something_new"), l10n) == nil)
    }

    // MARK: Form

    private final class Stub: ExtraSessionsService, @unchecked Sendable {
        var checks: [Extra.Input] = []
        var addResult: Result<Extra.Added, APIError> = .success(.draft(changeId: "c-1"))
        var checkResult = Extra.Check(findings: [], freeRooms: [])
        var detailResult: Extra.Detail?

        func check(_ input: Extra.Input) async throws(APIError) -> Extra.Check { checks.append(input); return checkResult }
        func add(_ input: Extra.Input) async throws(APIError) -> Extra.Added { try addResult.get() }
        func detail(id: String) async throws(APIError) -> Extra.Detail {
            guard let detailResult else { throw .problem(APIProblem(status: 404, code: "not_found", title: "", errors: nil)) }
            return detailResult
        }
        func edit(id: String, _ input: Extra.Input) async throws(APIError) -> Extra.Session { throw .transport(.offline) }
        func markSeen(id: String) async throws(APIError) {}
        func markAllSeen() async throws(APIError) {}
        func types(all: Bool) async throws(APIError) -> [Extra.SessionType] { [Extra.SessionType(id: "ty-1", label: "حصة تعويضية", active: true)] }
        func addType(label: String) async throws(APIError) -> Extra.SessionType { throw .transport(.offline) }
        func changeType(id: String, label: String?, active: Bool?) async throws(APIError) -> Extra.SessionType { throw .transport(.offline) }
        func groups() async throws(APIError) -> [Sched.Ref] { [Sched.Ref(id: "g-1", name: "الحفظ أ")] }
        func rooms() async throws(APIError) -> [Sched.Ref] { [] }
    }

    private func filled(_ model: ExtraFormModel) {
        model.date = LocalDate(iso: "2026-12-16")
        model.start = "8:30"
        model.end = "09:30"
    }

    /// 039 FR-014: the group's teacher is proposed until the person chooses.
    @Test func theGroupsTeacherIsProposedUntilOneIsChosen() async {
        let stub = Stub()
        let model = ExtraFormModel(service: stub, office: true)
        await model.load()
        filled(model)
        func answer(_ id: String) { stub.checkResult = Extra.Check(findings: [], freeRooms: [], freeTeachers: [.init(id: "t-9", name: "رشيد", free: true), .init(id: id, name: "أمينة", free: true, groupTeacher: true)]) }
        answer("t-1")
        await model.runCheck()
        #expect(model.teacherId == "t-1" && model.teacherName == "أمينة")
        answer("t-2")
        await model.runCheck()
        #expect(model.teacherId == "t-2", "another group, another teacher")
        model.pickTeacher(.init(id: "t-9", name: "رشيد", free: true))
        await model.runCheck()
        #expect(model.teacherId == "t-9")
    }

    @Test func aStartProposesAnEndOneHourLaterUntilTheEndIsPicked() {
        let model = ExtraFormModel(service: Stub(), office: false)
        model.pickStart("14:00")
        model.pickStart("14:30")
        #expect(model.end == "15:30" && model.timesValid)
        model.pickEnd("15:00")
        model.pickStart("15:15")
        #expect(model.end == "15:00" && !model.timesValid)
        let late = ExtraFormModel(service: Stub(), office: false)
        late.pickStart("23:30")
        #expect(late.end.isEmpty, "no end past midnight")
    }

    @Test func aTeachersFormNeedsGroupDateTimeAndTypeButNoTeacher() async {
        let stub = Stub()
        let model = ExtraFormModel(service: stub, office: false)
        await model.load()
        #expect(model.groupId == "g-1" && model.typeId == "ty-1" && !model.groupLocked)
        #expect(model.input == nil && model.checkKey.isEmpty)
        filled(model)
        model.end = "08:00"
        #expect(!model.timesValid && model.input == nil)
        model.end = "09:30"
        let input = model.input
        #expect(input?.start == "08:30" && input?.teacherId == nil && input?.roomId == nil && model.canContinue)
        model.note = String(repeating: "ن", count: 301)
        #expect(model.noteTooLong && !model.canSubmit)
    }

    @Test func theDirectionMustPickATeacherButChecksWithoutOne() async {
        let stub = Stub()
        let model = ExtraFormModel(service: stub, office: true, groupId: "g-1")
        await model.load()
        filled(model)
        #expect(model.groupLocked && model.checkInput != nil && model.input == nil && !model.canContinue)
        let before = model.checkKey
        model.pickTeacher(Extra.TeacherChoice(id: "t-2", name: "ب", free: true))
        #expect(model.input?.teacherId == "t-2" && model.checkKey != before && model.canContinue)
        await model.runCheck()
        #expect(stub.checks.last?.teacherId == "t-2")
    }

    @Test func aBlockStopsTheFormAndARefusedSaveReturnsToTheFirstStep() async {
        let stub = Stub()
        let block = Extra.Check(findings: [Extra.Finding(kind: "room_taken", severity: "block", text: "x", field: "room")], freeRooms: [])
        let model = ExtraFormModel(service: stub, office: false)
        await model.load()
        filled(model)
        model.next()
        #expect(model.step == .why)
        stub.addResult = .failure(.problem(APIProblem(status: 409, code: "extra_room_taken", title: "x", errors: nil, check: block)))
        await model.submit()
        #expect(model.step == .when && model.blocked && !model.canContinue && model.outcome == nil && model.failure != nil)
    }

    @Test func aDraftIsTheDirectionsOutcome() async {
        let stub = Stub()
        let model = ExtraFormModel(service: stub, office: true)
        await model.load()
        filled(model)
        model.pickTeacher(Extra.TeacherChoice(id: "t-2", name: "ب", free: true))
        await model.submit(draft: true)
        #expect(model.outcome == .draft)
    }

    @Test func anEditIsPrefilledLockedAndCheckedWithoutItself() async {
        let stub = Stub()
        let type = Extra.SessionType(id: "ty-9", label: "أخرى", active: false)
        stub.detailResult = Extra.Detail(
            session: Extra.Session(
                id: "s-1", group: Sched.Ref(id: "g-2", name: "التجويد ب"), date: "2026-12-16", start: "16:00:00", end: "17:00:00",
                room: Sched.Ref(id: "r-1", name: "القاعة 1"), teacher: Sched.Ref(id: "t-1", name: "أمينة"), type: type, note: "ملاحظة",
                status: "scheduled", addedByRole: "teacher", editable: false
            ),
            reason: "سبب الإضافة", check: nil, history: []
        )
        let model = ExtraFormModel(service: stub, office: false, editingId: "s-1")
        await model.load()
        #expect(model.groupLocked && model.groupId == "g-2" && model.start == "16:00" && model.roomId == "r-1" && model.typeId == "ty-9")
        #expect(model.checkInput?.sessionId == "s-1" && !model.editable && !model.canContinue)
        #expect(model.reason.isEmpty, "an edit carries its own reason")
    }

    // MARK: List

    @Test func markingSeenMovesTheListAndARowChipFollowsItsKind() async {
        let model = ExtraListModel(service: Stub())
        await model.markSeen("s-1")
        await model.markAllSeen()
        #expect(model.changes == 2 && model.failure == nil)
        #expect(MbStatusKind(wire: "late") == .late && MbStatusKind(wire: nil) == .neutral)
    }

    // MARK: Routing

    @Test func aStaffPushOpensTheSheetForTheDirectionAndTheDatedPageForATeacher() {
        let director = SchoolAccess(role: "director", permissions: [])
        let teacher = SchoolAccess(role: "teacher", permissions: [])
        #expect(ExtraSessionAlert.routeKey == "extra_session")
        #expect(ExtraSessionAlert.route(id: "s-1", access: director) == SchoolRoute(.ExtraSessions, id: "s-1"))
        #expect(ExtraSessionAlert.route(id: "s-1", access: teacher) == SchoolRoute(.Register, id: "s-1"))
        #expect(ExtraSessionAlert.route(id: nil, access: director) == nil)
        #expect(ExtraSessionAlert.route(id: "s-1", access: SchoolAccess(role: "guardian", permissions: [])) == nil)
    }

    @Test func theCarriersStaffAlertOpensTheRolesPageOverHome() {
        let deep = SchoolNavigation(scope: "s").push(SchoolRoute(.Inbox))
        let alert = PendingStaffAlert(membershipId: "a", route: "extra_session", id: "s-1")
        let office = alert.opening(in: deep, access: SchoolAccess(role: "director", permissions: []))
        #expect(office.current.route == SchoolRoute(.ExtraSessions, id: "s-1") && office.path.count == 1)
        let teacher = alert.opening(in: deep, access: SchoolAccess(role: "teacher", permissions: []))
        #expect(teacher.current.route == SchoolRoute(.Register, id: "s-1") && teacher.path.count == 1)
        let guardian = alert.opening(in: deep, access: SchoolAccess(role: "guardian", permissions: []))
        #expect(guardian.current.route == SchoolRoute(.Home))
    }

    @Test func bothCardsOpenTheList() throws {
        let unseen = try JSONDecoder().decode(
            HomeWire.AttentionAction.self, from: Data(#"{"label":"عرض","route":"extra_sessions","id":null,"presentation":"page"}"#.utf8)
        )
        let decision = try JSONDecoder().decode(
            HomeWire.AttentionAction.self, from: Data(#"{"label":"مراجعة","route":"extra_sessions","id":"s-9","presentation":"sheet"}"#.utf8)
        )
        // The card that counts new sessions opens the ones nobody reviewed (FR-045).
        #expect(AttentionBlock.route(for: unseen) == SchoolRoute(.ExtraSessions, relatedId: "unseen"))
        #expect(AttentionBlock.route(for: decision) == SchoolRoute(.ExtraSessions, id: "s-9"))
        #expect(AttentionBlock.icon(kind: "extra_sessions_unseen") == "plus")
    }

    @Test func theFormIsTeachersAndTheDirectionsTheListAndTypesTheDirectionsOnly() {
        let teacher = SchoolAccess(role: "teacher", permissions: [])
        let admin = SchoolAccess(role: "administrator", permissions: [])
        let guardian = SchoolAccess(role: "guardian", permissions: [])
        #expect(teacher.allows(.ExtraSessionForm) && !teacher.allows(.ExtraSessions) && !teacher.allows(.ExtraSessionTypes))
        #expect(admin.allows(.ExtraSessionForm) && admin.allows(.ExtraSessions) && admin.allows(.ExtraSessionTypes))
        #expect(!guardian.allows(.ExtraSessionForm) && !guardian.allows(.ExtraSessions))
        #expect(SchoolRoute(.ExtraSessionForm).hasRequiredArguments && SchoolRoute(.ExtraSessions).hasRequiredArguments)
    }
}
