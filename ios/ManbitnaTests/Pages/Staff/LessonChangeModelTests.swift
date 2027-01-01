import Foundation
import Testing
@testable import Manbitna

/// Changing a lesson on the phone (066 FR-045; Android `LessonChangeViewModelTest`): the list of times, a swap, a typed
/// time, the confirmation, a refusal, no connection and undo. The school decides what fits; these tests pin what the
/// model sends and keeps.
@MainActor
struct LessonChangeModelTests {
    private final class Script: LessonChangeService, @unchecked Sendable {
        var lessons = [LessonChangeModelTests.lesson("s1", "2027-01-12", "08:00")]
        var applyFailure: APIError?
        var previewFailure: APIError?
        var undoFailure: APIError?
        var onceAllowed = true
        var scopeLocked: String?
        var dayCounts: [String: Int] = [:]
        private(set) var weeks: [String?] = []
        private(set) var regularWeeks: [Bool] = []
        private(set) var previews: [LessonWire.ChangeRequest] = []
        private(set) var regularPreviews: [Bool] = []
        private(set) var applied: [LessonWire.ConfirmRequest] = []
        private(set) var regularApplies: [Bool] = []
        private(set) var undone: [(String, String)] = []

        func week(_ date: String?, subject: LessonSubject) async throws -> LessonWire.Week {
            weeks.append(date)
            let days = ["2027-01-11", "2027-01-12", "2027-01-13"].map {
                LessonWire.Week.DaysPayloadPayload(date: $0, name: $0)
            }
            return .init(from: "2027-01-11", openDay: "2027-01-12", days: days, hours: [], lessons: lessons, movedAway: [], preparing: false)
        }

        func week(_ date: String?, subject: LessonSubject, regular: Bool) async throws -> TimetableWeek {
            regularWeeks.append(regular)
            let wire = try await week(date, subject: subject)
            return TimetableWeek(wire: wire, scopeLocked: scopeLocked ?? (regular ? "weekly" : nil), dayCounts: dayCounts)
        }

        func options(sessionId: String, week: String) async throws -> LessonWire.Options {
            .init(lesson: lessons[0], times: [], swaps: [], blocks: [], teachers: [], rooms: [])
        }

        func preview(_ request: LessonWire.ChangeRequest) async throws -> LessonWire.Preview {
            previews.append(request)
            if let previewFailure { throw previewFailure }
            return .init(
                before: lessons, after: [], once: .init(allowed: onceAllowed, from: "2027-01-12", findings: []),
                weekly: .init(allowed: true, from: "2027-01-12", findings: []), audience: .init(),
                fingerprints: .init(additionalProperties: ["s1": "f1"])
            )
        }

        func preview(_ request: LessonWire.ChangeRequest, regular: Bool) async throws -> LessonWire.Preview {
            regularPreviews.append(regular)
            return try await preview(request)
        }

        func apply(_ request: LessonWire.ConfirmRequest) async throws -> LessonWire.Change {
            applied.append(request)
            if let applyFailure { throw applyFailure }
            return Self.change("c1")
        }

        func apply(_ request: LessonWire.ConfirmRequest, regular: Bool) async throws -> LessonWire.Change {
            regularApplies.append(regular)
            return try await apply(request)
        }

        func recentChanges() async throws -> [LessonWire.Change] { [Self.change("c1")] }

        func undo(changeId: String, clientId: String) async throws -> LessonWire.Change {
            undone.append((changeId, clientId))
            if let undoFailure { throw undoFailure }
            return Self.change("c2")
        }

        func groupChoices() async throws -> [Sched.Ref] { [] }
        func slotChoices() async throws -> SlotChoices { SlotChoices() }

        static func change(_ id: String) -> LessonWire.Change {
            .init(id: id, action: "move", scope: .once, sentence: "x", byName: "N", at: Date(), canUndo: true)
        }
    }

    nonisolated static func lesson(_ id: String, _ date: String, _ start: String) -> LessonWire.Lesson {
        .init(
            sessionId: id, date: date, start: start, end: "09:00", group: .init(id: "g1", name: "G"), status: .scheduled,
            canChange: true, fingerprint: "f-\(id)"
        )
    }

    private static func problem(_ code: String) -> APIError {
        .problem(APIProblem(status: 409, code: code, title: code))
    }

    private func opened(_ script: Script) async -> LessonChangeModel {
        let model = LessonChangeModel(service: script, today: "2027-01-11")
        await model.load()
        model.open(script.lessons[0])
        return model
    }

    private func place(_ date: String, _ start: String, swapWith: LessonWire.Lesson? = nil) -> LessonWire.Place {
        .init(date: date, start: start, end: "11:30", swapWith: swapWith)
    }

    @Test func theSchoolsOpenDayShowsFirst() async {
        let model = await opened(Script())
        #expect(model.day == "2027-01-12")
        #expect(model.lessons.map(\.sessionId) == ["s1"])
        #expect(model.recent.map(\.id) == ["c1"])
    }

    @Test func theNextWeekKeepsTheWeekday() async {
        let script = Script()
        let model = await opened(script)
        let before = model.weekKey
        model.shift(weeks: 1)
        #expect(model.weekKey != before)
        await model.load()
        #expect(script.weeks.last == "2027-01-19")
    }

    @Test func timesListTheSameDayFirst() {
        let days = LessonChangeModel.timeDays(
            [place("2027-01-11", "10:00"), place("2027-01-12", "11:00"), place("2027-01-12", "10:00")], first: "2027-01-12"
        )
        #expect(days.map(\.date) == ["2027-01-12", "2027-01-11"])
        #expect(days[0].places.map(\.start) == ["10:00", "11:00"])
    }

    @Test func aListedTimeAsksForTheMove() async {
        let script = Script()
        let model = await opened(script)
        await model.choose(.times)
        await model.pick(place("2027-01-13", "10:30"))
        #expect(script.previews == [.init(action: .move, sessionId: "s1", date: "2027-01-13", start: "10:30", end: "11:30")])
        #expect(model.step == .confirm)
        #expect(model.scope == .once)
        #expect(script.applied.isEmpty)
    }

    @Test func aSwapNamesTheOtherLesson() async {
        let script = Script()
        let model = await opened(script)
        await model.pick(place("2027-01-13", "10:30", swapWith: Self.lesson("s2", "2027-01-13", "10:30")))
        #expect(script.previews == [.init(action: .swap, sessionId: "s1", withSessionId: "s2")])
    }

    @Test func aTypedTimeMustEndAfterItStarts() async {
        let script = Script()
        let model = await opened(script)
        model.openTyped()
        #expect(model.typedDate == "2027-01-12" && model.typedStart == "08:00")
        model.typedEnd = "07:00"
        await model.pickTyped()
        #expect(script.previews.isEmpty)
        model.typedEnd = "09:45"
        await model.pickTyped()
        #expect(script.previews.first?.end == "09:45")
    }

    @Test func confirmingSendsTheAnswerAndOffersUndo() async {
        let script = Script()
        let model = await opened(script)
        await model.pick(place("2027-01-13", "10:30"))
        model.scope = .weekly
        model.notifyFamilies = false
        #expect(await model.confirm() == nil)
        let sent = script.applied[0].value2
        #expect(sent.scope == .weekly && sent.notifyFamilies == false && sent.singleChanges == .keep)
        #expect(sent.fingerprints.additionalProperties == ["s1": "f1"])
        #expect(model.toast == .done("c1"))
        #expect(model.step == nil)
        #expect(model.day == "2027-01-13")
    }

    @Test func cancellingOnceIsLeftToTheCancelWindow() async {
        let script = Script()
        let model = await opened(script)
        await model.cancelLesson()
        #expect(model.cancelsOnce && model.canConfirm)
        #expect(await model.confirm() == "s1")
        #expect(script.applied.isEmpty)
    }

    @Test func cancellingEveryWeekIsAChange() async {
        let script = Script()
        let model = await opened(script)
        await model.cancelLesson()
        model.scope = .weekly
        #expect(await model.confirm() == nil)
        #expect(script.applied.first?.value1.action == .cancel)
    }

    @Test func aRefusedPlaceCannotBeConfirmed() async {
        let script = Script()
        script.onceAllowed = false
        let model = await opened(script)
        await model.pick(place("2027-01-13", "10:30"))
        #expect(!model.canConfirm)
        #expect(await model.confirm() == nil)
        #expect(script.applied.isEmpty)
    }

    @Test func theSchoolsRefusalStaysInTheSheet() async {
        let script = Script()
        script.applyFailure = Self.problem("place_taken")
        let model = await opened(script)
        await model.pick(place("2027-01-13", "10:30"))
        await model.confirm()
        #expect(model.step == .confirm)
        #expect(model.sheetFailure == Self.problem("place_taken"))
        #expect(model.toast == nil)
    }

    @Test func aLessonThatChangedIsShownAsItIsNow() async {
        let script = Script()
        script.applyFailure = Self.problem("lesson_changed")
        let model = await opened(script)
        await model.pick(place("2027-01-13", "10:30"))
        script.lessons = [Self.lesson("s1", "2027-01-12", "13:00")]
        await model.confirm()
        #expect(model.step == .menu)
        #expect(model.lesson?.start == "13:00")
        #expect(model.sheetFailure == Self.problem("lesson_changed"))
    }

    @Test func noConnectionSaysSoAndSendsTheSameRequestAgain() async {
        let script = Script()
        script.applyFailure = .transport(.timeout)
        let model = await opened(script)
        await model.pick(place("2027-01-13", "10:30"))
        await model.confirm()
        #expect(model.notSaved && model.step == .confirm)
        script.applyFailure = nil
        await model.confirm()
        #expect(script.applied.count == 2)
        #expect(script.applied[0].value2.clientId == script.applied[1].value2.clientId)
        #expect(model.toast == .done("c1"))
    }

    @Test func undoSendsOneIdForOneChange() async {
        let script = Script()
        script.undoFailure = .transport(.timeout)
        let model = await opened(script)
        await model.undo("c1")
        #expect(model.failure == .transport(.timeout))
        script.undoFailure = nil
        await model.undo("c1")
        #expect(script.undone.count == 2 && script.undone[0].1 == script.undone[1].1)
        #expect(model.toast == .undone)
    }

    @Test func teachersAreFoundByNameOrSubjectAndGroupedByWhetherTheyAreFree() {
        let choices = [
            choice("1", "أمينة", .busy, "العربية"), choice("2", "إلياس", .free, "الرياضيات"), choice("3", "رشيدة", .free, "العربية"),
        ]
        let found = LessonChangeModel.sections(choices, query: "عربيه", order: [.free, .busy])
        #expect(found.map(\.section) == [.free, .busy])
        #expect(found.flatMap(\.choices).map(\.value1.id) == ["3", "1"])
        #expect(LessonChangeModel.sections(choices, query: "الياس", order: [.free]).first?.choices.map(\.value1.id) == ["2"])
    }

    private func choice(
        _ id: String, _ name: String, _ section: LessonWire.Choice.Value2Payload.SectionPayload, _ subject: String
    ) -> LessonWire.Choice {
        .init(value1: .init(id: id, name: name), value2: .init(section: section, subject: subject))
    }

    // MARK: Adding (story 3)

    private final class Extras: ExtraSessionsService, @unchecked Sendable {
        private(set) var added: [Extra.Input] = []
        private var unused: APIError { .transport(.unrecognized) }

        func check(_ input: Extra.Input) async throws(APIError) -> Extra.Check { .init(findings: [], freeRooms: []) }
        func add(_ input: Extra.Input) async throws(APIError) -> Extra.Added {
            added.append(input)
            return .draft(changeId: nil)
        }
        func detail(id: String) async throws(APIError) -> Extra.Detail { throw unused }
        func edit(id: String, _ input: Extra.Input) async throws(APIError) -> Extra.Session { throw unused }
        func markSeen(id: String) async throws(APIError) {}
        func markAllSeen() async throws(APIError) {}
        func types(all: Bool) async throws(APIError) -> [Extra.SessionType] { [.init(id: "t1", label: "T", active: true)] }
        func addType(label: String) async throws(APIError) -> Extra.SessionType { throw unused }
        func changeType(id: String, label: String?, active: Bool?) async throws(APIError) -> Extra.SessionType { throw unused }
        func groups() async throws(APIError) -> [Sched.Ref] { [.init(id: "g1", name: "G"), .init(id: "g2", name: "H")] }
        func rooms() async throws(APIError) -> [Sched.Ref] { [.init(id: "r1", name: "R")] }
    }

    private func adding(_ subject: LessonSubject, _ script: Script, _ extras: Extras) async -> LessonAddModel {
        let model = LessonAddModel(
            service: script, extra: extras, day: "2027-01-12", hours: .init(start: "10:00", end: "10:45"),
            subject: subject, teacherName: "A"
        )
        await model.load()
        return model
    }

    @Test func aNewLessonTakesWhatTheTimetableShows() async {
        let group = await adding(.group("g2"), Script(), Extras())
        #expect(group.form.groupId == "g2" && group.form.start == "10:00" && group.form.end == "10:45")
        #expect(group.form.date == LocalDate(iso: "2027-01-12"))
        #expect(await adding(.teacher("p1"), Script(), Extras()).form.teacherId == "p1")
        #expect(await adding(.room("r1"), Script(), Extras()).form.roomId == "r1")
    }

    @Test func onceIsAnExtraSession() async {
        let script = Script(), extras = Extras()
        let model = await adding(.teacher("p1"), script, extras)
        #expect(!model.canContinue)
        model.form.groupId = "g1"
        #expect(await model.addOnce())
        #expect(extras.added.first?.typeId == "t1" && extras.added.first?.teacherId == "p1")
        #expect(script.applied.isEmpty)
    }

    @Test func everyWeekIsPreviewedThenApplied() async {
        let script = Script(), extras = Extras()
        let model = await adding(.group("g1"), script, extras)
        model.weekly = true
        model.notifyFamilies = false
        await model.showPreview()
        #expect(script.previews == [.init(action: .add, groupId: "g1", date: "2027-01-12", start: "10:00", end: "10:45")])
        #expect(script.applied.isEmpty)
        #expect(await model.confirm() == "c1")
        #expect(script.applied.first?.value2.scope == .weekly && script.applied.first?.value2.notifyFamilies == false)
        #expect(extras.added.isEmpty)
    }

    // MARK: 067 unified weekly overview & regular scope lock

    @Test func timetableWeekDecodesScopeLockedAndLessonCountsAndToleratesAbsence() throws {
        let with067 = """
        {
          "from": "2027-01-11",
          "openDay": "2027-01-12",
          "scopeLocked": "weekly",
          "days": [
            { "date": "2027-01-11", "name": "الاثنين", "lessonCount": 3 },
            { "date": "2027-01-12", "name": "الثلاثاء", "lessonCount": 0, "off": "عطلة" }
          ],
          "hours": [{ "start": "08:00", "end": "09:00" }],
          "lessons": [],
          "movedAway": [],
          "preparing": false
        }
        """.data(using: .utf8)!
        let decoded = try TimetableWeek.decode(data: with067)
        #expect(decoded.scopeLocked == "weekly")
        #expect(decoded.isScopeLockedWeekly)
        #expect(decoded.days.map(\.lessonCount) == [3, 0])

        let legacy066 = """
        {
          "from": "2027-01-11",
          "days": [{ "date": "2027-01-11", "name": "الاثنين" }],
          "hours": [],
          "lessons": [],
          "movedAway": [],
          "preparing": false
        }
        """.data(using: .utf8)!
        let legacy = try TimetableWeek.decode(data: legacy066)
        #expect(legacy.scopeLocked == nil)
        #expect(!legacy.isScopeLockedWeekly)
        #expect(legacy.days.map(\.lessonCount) == [nil])
    }

    @Test func regularModeLocksWeeklyScopeAndSendsRegularFlag() async {
        let script = Script()
        let model = LessonChangeModel(service: script, today: "2027-01-11", query: ["regular": "true", "date": "2020-01-01"])
        #expect(model.regular && model.scopeLocked && model.scope == .weekly)
        await model.load()
        #expect(script.regularWeeks == [true])
        #expect(script.weeks == [nil], "regular mode omits week date")
        model.open(script.lessons[0])
        await model.cancelLesson()
        #expect(model.scope == .weekly && !model.cancelsOnce && model.canConfirm)
        model.scope = .once
        #expect(await model.confirm() == nil)
        #expect(script.regularPreviews == [true])
        #expect(script.regularApplies == [true])
        #expect(script.applied.first?.value2.scope == .weekly)
    }

    @Test func dayLessonCountPrefersServerCountAndFallsBackToLessons() async {
        let script = Script()
        script.lessons = [
            Self.lesson("s1", "2027-01-12", "08:00"),
            Self.lesson("s2", "2027-01-12", "10:00"),
            .init(
                sessionId: "s3", date: "2027-01-12", start: "12:00", end: "13:00",
                group: .init(id: "g1", name: "G"), status: .cancelled, canChange: false, fingerprint: "f-s3"
            ),
        ]
        script.dayCounts = ["2027-01-11": 5]
        let model = await opened(script)
        let days = model.timetableWeek!.days
        #expect(model.dayLessonCount(days[0]) == 5, "uses server lessonCount when present")
        #expect(model.dayLessonCount(days[1]) == 2, "falls back to counting non-cancelled lessons when absent")
    }

    @Test func regularAddModelDefaultsWeeklyAndSendsRegularFlag() async {
        let script = Script(), extras = Extras()
        let model = LessonAddModel(
            service: script, extra: extras, day: "2027-01-12", hours: .init(start: "10:00", end: "10:45"),
            subject: .group("g1"), regular: true
        )
        await model.load()
        #expect(model.regular && model.weekly)
        await model.showPreview()
        #expect(script.regularPreviews == [true])
        #expect(await model.confirm() == "c1")
        #expect(script.regularApplies == [true])
        #expect(script.applied.first?.value2.scope == .weekly)
    }

    @Test func weekNavigatorMonthTagRules() {
        let l10n = L10n(.en)
        let digits = SchoolDigits()
        let sameMonth = [LocalDate(year: 2027, month: 1, day: 11)!, LocalDate(year: 2027, month: 1, day: 17)!]
        let crossMonth = [LocalDate(year: 2027, month: 1, day: 25)!, LocalDate(year: 2027, month: 1, day: 31)!, LocalDate(year: 2027, month: 2, day: 1)!]
        let crossYear = [LocalDate(year: 2026, month: 12, day: 28)!, LocalDate(year: 2027, month: 1, day: 3)!]

        #expect(MbWeekNavigator.monthTag(days: sameMonth, showsCurrent: false, language: "en", monthNames: nil, digits: digits, l10n: l10n).isEmpty)
        let single = MbWeekNavigator.monthTag(days: sameMonth, showsCurrent: true, language: "en", monthNames: nil, digits: digits, l10n: l10n)
        #expect(single.contains("2027"))
        let span = MbWeekNavigator.monthTag(days: crossMonth, showsCurrent: true, language: "en", monthNames: nil, digits: digits, l10n: l10n)
        #expect(span.contains("/") && span.contains("2027"))
        let yearSpan = MbWeekNavigator.monthTag(days: crossYear, showsCurrent: true, language: "en", monthNames: nil, digits: digits, l10n: l10n)
        #expect(yearSpan.contains("2026") && yearSpan.contains("2027"))
    }
}
