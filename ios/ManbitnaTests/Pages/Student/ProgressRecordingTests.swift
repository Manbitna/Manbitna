import Foundation
import HTTPTypes
import OpenAPIRuntime
import os
import Progress029
import Testing
@testable import Manbitna

/// A school that keeps lessons by id as the server does (029 FR-035), behind the app's real client and middleware.
/// Fictional pupils. Port of Android `FakeProgressApi`.
private final class ProgressSchool: ClientTransport, Sendable {
    struct State {
        var lessons: [String: (student: String, body: NSDictionary)] = [:]
        var writes: [String] = []
        var changes: [NSDictionary] = []
        var absent: Set<String> = ["p3"]
        /// The next write is recorded, then its answer is lost.
        var loseAnswer = false
        var offline = false
        var refused: [String: [String: String]] = [:]
        var reports = 0
    }

    private let state = OSAllocatedUnfairLock(uncheckedState: State())
    func with<T>(_ body: (inout State) throws -> T) rethrows -> T { try state.withLockUnchecked { try body(&$0) } }

    static func around(_ n: Int) -> [String: Any] {
        func one(_ n: Int) -> [String: Any] { ["passage": "\(n)-\(n)", "label": "صفحة \(n)"] }
        return one(n).merging(["previous": one(n - 1), "next": one(n + 1)]) { $1 }
    }

    private static var offered: [String: Any] {
        ["kinds": [["key": "new", "label": "الحفظ الجديد"]], "surahs": [["number": 2, "name": "البقرة", "verses": 285]], "today": "2026-12-29"]
    }

    func send(_ request: HTTPRequest, body: HTTPBody?, baseURL: URL, operationID: String) async throws -> (HTTPResponse, HTTPBody?) {
        let data = if let body { try await Data(collecting: body, upTo: 1 << 20) } else { Data() }
        let path = URLComponents(string: request.path ?? "")!
        let (status, json): (Int, [String: Any]) = try with { state in
            if state.offline { throw URLError(.notConnectedToInternet) }
            let sent = (try? JSONSerialization.jsonObject(with: data)) as? NSDictionary ?? [:]
            return try Self.answer(&state, operationID, path, sent)
        }
        let answer = try JSONSerialization.data(withJSONObject: json)
        return (HTTPResponse(status: .init(code: status), headerFields: [.contentType: status < 400 ? "application/json" : "application/problem+json"]), HTTPBody(answer))
    }

    private static func answer(_ state: inout State, _ operation: String, _ path: URLComponents, _ sent: NSDictionary) throws -> (Int, [String: Any]) {
        let parts = path.path.split(separator: "/").map(String.init)
        func query(_ name: String) -> String? { path.queryItems?.first { $0.name == name }?.value }
        func problem(_ status: Int, _ code: String, _ errors: [String: String] = [:]) -> (Int, [String: Any]) {
            (status, ["type": "about:blank", "title": "راجع الحقول", "status": status, "code": code, "errors": errors])
        }
        func written(_ id: String, _ status: Int) throws -> (Int, [String: Any]) {
            state.writes.append(id)
            if state.loseAnswer {
                state.loseAnswer = false
                throw URLError(.timedOut)
            }
            return (status, ["lessonId": "l1"])
        }
        switch operation {
        case "getRecitationSheet":
            let day = query("date") ?? "2026-12-29"
            let pupils = [("p1", "إلياس عمراني"), ("p2", "بلال شريف"), ("p3", "ريم قاسمي"), ("p4", "سعاد بن عبد الرحمن")].map { id, name -> [String: Any] in
                let recorded = state.lessons.filter { $0.value.student == id && $0.value.body["date"] as? String == day }
                    .map { ["lessonId": $0.key, "label": "صفحة 5", "mark": "\($0.value.body["mark"] ?? "") من 20"] }
                return ["studentId": id, "name": name, "unitLabel": "صفحة", "absent": state.absent.contains(id), "suggested": around(5), "recorded": recorded]
            }
            return (200, offered.merging(["date": day, "groupLabel": "الأولى أ", "absentLabel": "غائب", "pupils": pupils]) { $1 })
        case "getPassageOptions":
            let at = query("passage").flatMap { Int($0.prefix { $0 != "-" }) } ?? 5
            return (200, offered.merging(["unitLabel": "صفحة", "selected": around(at)]) { $1 })
        case "recordLesson":
            let (student, id) = (parts[parts.count - 4], parts[parts.count - 1])
            if let there = state.lessons[id] {
                return there.student == student && there.body == sent ? try written(id, 200) : problem(409, "idempotency_key_reused")
            }
            if let errors = state.refused[student] { return problem(422, "validation_failed", errors) }
            state.lessons[id] = (student, sent)
            return try written(id, 201)
        case "correctLesson", "voidLesson", "addPractice":
            if operation == "addPractice", sent["count"] as? Int == 0 { return problem(422, "validation_failed", ["count": "عدد غير صالح"]) }
            state.changes.append(sent)
            return try written(sent["id"] as? String ?? "", 200)
        case "getProgressReport":
            state.reports += 1
            return (200, [
                "canRecord": true, "student": ["id": "p1", "name": "إلياس عمراني"], "attendance": true, "unit": "صفحة",
                "period": ["kind": "month", "on": "2026-12-01", "label": "ديسمبر 2026"],
                "results": [["key": "absence", "label": "الغياب", "value": "1 دون عذر · 1 بعذر", "short": "يومان", "detail": "الخصم: 2"]],
                "goals": [], "awards": [], "subjects": [], "outstanding": [],
                "lessons": [[
                    "passage": "صفحة 5", "corrected": false, "date": "", "kind": "", "mark": "17", "slips": "", "repetition": "", "lessonId": "l1",
                    "values": ["date": "2026-12-29", "kind": "new", "passage": "5-5", "mark": 17, "errors": 1, "prompts": 0, "target": 10, "done": 5],
                ]],
            ])
        default: return problem(404, "not_found")
        }
    }
}

@MainActor
struct ProgressRecordingTests {
    private let school = ProgressSchool()
    private let service: StudentProgressService
    private let sheet: RecitationModel

    init() {
        let client = Progress029.Client(
            serverURL: URL(string: "https://school.example.test/api/v1")!, transport: school,
            middlewares: [ManbitnaMiddleware(credentials: StubCredentials(token: "tok"))]
        )
        service = StudentProgressService(client: client, membershipId: "m1")
        sheet = RecitationModel(service: service, groupId: "g1")
    }

    /// FR-033: the pupil after, past the absent one.
    @Test func savingAPupilLeadsToTheNextWhoIsThere() async throws {
        await sheet.load()
        #expect(sheet.open == "p1")
        #expect(sheet.advancedTo == nil, "the keyboard waits for the teacher")
        try #require(sheet.drafts["p1"]).mark = "17"
        await sheet.save("p1")
        #expect(sheet.open == "p2" && sheet.advancedTo == "p2")
        #expect(sheet.sheet?.pupils.first?.recorded.first?.mark == "17 من 20")
        await sheet.save("p2")
        #expect(sheet.open == "p4", "the absent pupil is passed over")
        sheet.toggle("p3")
        #expect(sheet.drafts["p3"] == nil)
    }

    /// FR-035, FR-036: the answer was lost, so the teacher sends again.
    @Test func aRetryAfterATimeoutRecordsOnce() async throws {
        await sheet.load()
        let draft = try #require(sheet.drafts["p1"])
        draft.mark = "17"
        draft.errors = "2"
        school.with { $0.loseAnswer = true }
        await sheet.save("p1")
        #expect(draft.problem == .notSaved)
        #expect(draft.mark == "17" && draft.errors == "2" && sheet.open == "p1")
        await sheet.save("p1")
        let writes = school.with { $0.writes }
        #expect(writes.count == 2 && Set(writes).count == 1, "the same id twice")
        #expect(school.with { $0.lessons.count } == 1)
        #expect(sheet.open == "p2")
    }

    /// FR-036: nothing leaves the phone, nothing is lost, nothing is queued.
    @Test func withoutAConnectionTheValuesStayUntilTheTeacherSendsAgain() async throws {
        await sheet.load()
        let draft = try #require(sheet.drafts["p1"])
        draft.mark = "12"
        let id = draft.id
        school.with { $0.offline = true }
        await sheet.save("p1")
        #expect(draft.problem == .notSaved && draft.mark == "12")
        #expect(school.with { $0.lessons.isEmpty })
        school.with { $0.offline = false }
        await sheet.save("p1")
        #expect(school.with { Array($0.lessons.keys) } == [id])
    }

    /// FR-035: other values under an id the school already has.
    @Test func aChangeAfterALostAnswerIsNotRecordedOverTheFirst() async throws {
        await sheet.load()
        let draft = try #require(sheet.drafts["p1"])
        draft.mark = "17"
        let id = draft.id
        school.with { $0.loseAnswer = true }
        await sheet.save("p1")
        draft.mark = "11"
        await sheet.save("p1")
        #expect(draft.problem == .reused)
        #expect(school.with { $0.lessons[id]?.body["mark"] as? Int } == 17)
        #expect(sheet.sheet?.pupils.first?.recorded.count == 1, "the recorded lesson is on show")
        #expect(draft.id != id && draft.mark == "11")
    }

    /// FR-033: one refusal never loses or blocks another.
    @Test func oneRefusedPupilKeepsTheirValuesAndTheOthersAreSaved() async throws {
        await sheet.load()
        school.with { $0.refused = ["p1": ["mark": "علامة من 0 إلى 20."]] }
        let refused = try #require(sheet.drafts["p1"])
        refused.mark = "25"
        await sheet.save("p1")
        #expect(refused.refused["mark"] == "علامة من 0 إلى 20." && refused.problem == nil)
        sheet.toggle("p2")
        try #require(sheet.drafts["p2"]).mark = "14"
        await sheet.save("p2")
        #expect(school.with { $0.lessons.values.map(\.student) } == ["p2"])
        sheet.toggle("p1")
        #expect(sheet.drafts["p1"] === refused && refused.mark == "25")
    }

    /// FR-033: marked absent by someone else while the teacher typed.
    @Test func aPupilMarkedAbsentMeanwhileKeepsWhatWasTypedBesideTheRefusal() async throws {
        await sheet.load()
        try #require(sheet.drafts["p1"]).mark = "15"
        school.with { $0.absent.insert("p1"); $0.refused = ["p1": ["date": "التلميذ مسجَّل غائبًا في هذا اليوم."]] }
        await sheet.save("p1")
        let pupil = try #require(sheet.sheet?.pupils.first)
        #expect(pupil.absent && sheet.writable(pupil) && sheet.drafts["p1"]?.mark == "15")
    }

    /// FR-032: what was typed goes to the date on show.
    @Test func theDateOnShowIsTheOneRecorded() async throws {
        await sheet.load()
        try #require(sheet.drafts["p1"]).mark = "15"
        await sheet.setDate("2026-12-28")
        await sheet.save("p1")
        #expect(school.with { $0.lessons.values.first?.body["date"] as? String } == "2026-12-28")
    }

    /// FR-034: the neighbours of the passage, and any other one. FR-012: no mark is unassessed.
    @Test func theTeacherStepsOrTypesAnotherPassage() async throws {
        let draft = LessonDraft(date: "2026-12-29", choice: try await service.passages("p1", passage: nil).selected)
        await draft.step(to: try #require(draft.choice?.next), studentId: "p1", service: service)
        #expect(draft.choice?.passage == "6-6" && draft.choice?.next?.passage == "7-7")
        school.with { $0.offline = true }
        await draft.step(to: try #require(draft.choice?.next), studentId: "p1", service: service)
        #expect(draft.choice?.passage == "7-7" && draft.choice?.previous?.passage == "6-6", "the way back stays without a connection")
        #expect(draft.input().passage == "7-7")
        draft.choosing = true
        draft.surah = "2"
        draft.from = "1"
        draft.to = "x"
        let typed = draft.input()
        #expect(typed.passage == nil && typed.surah == 2 && typed.from == 1)
        #expect(typed.to == -1, "text that is no number is for the school to refuse")
        #expect(typed.mark == nil)
    }

    /// FR-024, FR-031: a row of the report opens what was typed.
    @Test func aLessonIsCorrectedVoidedAndPractisedFromTheReport() async throws {
        let model = StudentProgressModel(studentId: "p1", service: service, onFailure: { _ in })
        await model.load()
        #expect(model.report?.results.first?.short == "يومان" && model.report?.results.first?.detail == "الخصم: 2")
        await model.correct("l1")
        let task = try #require(model.task)
        #expect(task.draft.mark == "17" && task.draft.choice?.passage == "5-5" && task.assigned)
        task.draft.mark = "18"
        task.draft.reason = "خطأ في الكتابة"
        school.with { $0.loseAnswer = true }
        #expect(await model.save(task) == false)
        #expect(model.task?.draft.problem == .notSaved)
        let reads = school.with { $0.reports }
        #expect(await model.save(task))
        #expect(model.task == nil)
        #expect(school.with { $0.reports } == reads + 1, "the page reads again")
        #expect(Set(school.with { $0.writes }).count == 1)

        model.practise("l1", about: "", today: "2026-12-29")
        let practice = try #require(model.task)
        practice.draft.count = "كثير"
        #expect(await model.save(practice) == false)
        #expect(practice.draft.refused["count"] == "عدد غير صالح")
        practice.draft.count = "-2"
        #expect(await model.save(practice))
        model.void("l1", about: "")
        try #require(model.task).draft.reason = "سُجّل للتلميذ الخطأ"
        #expect(await model.save(try #require(model.task)))
        let changes = school.with { $0.changes }
        #expect(changes.count == 4)
        #expect(changes[1]["mark"] as? Int == 18 && changes[2]["count"] as? Int == -2 && changes[3]["reason"] as? String == "سُجّل للتلميذ الخطأ")
    }

    /// A new lesson starts at the passage tapped on the map or the plan.
    @Test func aRecordSheetStartsAtTheChosenPassage() async throws {
        let model = StudentProgressModel(studentId: "p1", service: service, onFailure: { _ in })
        school.with { $0.offline = true }
        await model.record(at: "9-9")
        let task = try #require(model.task)
        #expect(task.failure != nil)
        school.with { $0.offline = false }
        await model.prepare(task)
        #expect(task.draft.choice?.passage == "9-9" && task.draft.date == "2026-12-29")
        #expect(await model.save(task))
        #expect(school.with { $0.lessons.values.first?.body["passage"] as? String } == "9-9")
    }
}
