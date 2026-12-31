import Foundation
import Spotlight044
import Testing
@testable import Manbitna

@MainActor @Suite struct SpotlightTests {
    private struct Fake: SpotlightService {
        var fails = false
        var answer = SpotlightAnswer(rows: [SpotlightRow(id: "student:s1", title: "ليلى", record: "student:s1")], total: 1)
        func answer(_ step: SpotlightStep) async throws -> SpotlightAnswer {
            if fails { throw CancellationError() }
            return answer
        }
    }

    @Test func recordsWaitLongerThanTasksAndShortcutsNotAtAll() {
        #expect(SpotlightRules.pause("") == nil)
        #expect(SpotlightRules.pause("ل") == .milliseconds(80))
        #expect(SpotlightRules.pause("لي") == .milliseconds(300))
    }

    @Test func backUnwindsOneStepAtATime() async {
        let model = SpotlightModel(service: Fake())
        model.browse("student:s1")
        model.all = true
        await model.run { _ in "" }
        #expect(model.answer?.rows.map(\.id) == ["student:s1"])
        model.stepBack()
        #expect(!model.all && model.step.record == "student:s1")
        model.stepBack()
        #expect(!model.canStepBack)
    }

    @Test func aTargetOpensItsScreen() {
        #expect(spotlightRoute(SpotlightTarget(screen: "student_attendance", id: "s1"), role: "director") == SchoolRoute(.PupilAttendance, id: "s1"))
        #expect(spotlightRoute(SpotlightTarget(screen: "page", query: ["page": "my-week"]), role: "teacher") == SchoolRoute(.Week))
        #expect(spotlightRoute(SpotlightTarget(screen: "register"), role: "teacher") == nil)
        // 044 FR-005: a guardian's statement and writing to the school about a child.
        #expect(spotlightRoute(SpotlightTarget(screen: "statement"), role: "guardian") == SchoolRoute(.Statement))
        #expect(spotlightRoute(SpotlightTarget(screen: "enquiry", id: "c1"), role: "guardian") == SchoolRoute(.Enquiry, id: "c1"))
    }

    /// 044 FR-053: every tab the school may name (`places.rs`) opens a page here, or its row is not shown.
    @Test func aPageRowOpensAPageOrIsNotShown() async throws {
        let source = try String(contentsOf: Self.fixtures
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("crates/app/src/places.rs"), encoding: .utf8)
        let ids = Set(source.matches(of: /tab\("([a-z-]+)"/).map { String($0.1) })
        #expect(ids.contains("attendance") && ids.contains("inbox-settings"))
        func row(_ id: String) -> SpotlightRow {
            SpotlightRow(id: id, title: id, target: SpotlightTarget(screen: "page", query: ["page": id]))
        }
        let rows = ids.sorted().map(row)
        let model = SpotlightModel(service: Fake(answer: SpotlightAnswer(rows: rows, total: rows.count))) {
            spotlightOpens($0, role: "director", allows: { _ in true }, writesNotes: true)
        }
        await model.run { _ in "" }
        let shown = Set(model.answer?.rows.map(\.id) ?? [])
        #expect(ids.subtracting(shown) == ["presence", "tuition-reconciliation", "tuition-schedules", "progress-settings", "tuition-settings"])
        #expect(model.answer?.total == shown.count)
        #expect(spotlightRoute(SpotlightTarget(screen: "page", query: ["page": "inbox-settings"]), role: "director") == SchoolRoute(.Inbox, relatedId: "settings"))
        #expect(spotlightRoute(SpotlightTarget(screen: "page", query: ["page": "attendance"]), role: "guardian") == SchoolRoute(.FamilyAttendance))

        let finance = SchoolAccess(role: "finance_officer", permissions: ["tuition"])
        #expect(!spotlightOpens(row("people"), role: "finance_officer", allows: finance.allows, writesNotes: false))
        #expect(spotlightOpens(row("tuition"), role: "finance_officer", allows: finance.allows, writesNotes: false))
    }

    // MARK: Stage 2 (typed dates, amounts and audiences), against the contract fixtures

    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("specs/044-spotlight/contracts/fixtures")

    private func fixture(_ name: String) throws -> SpotlightAnswer {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        let data = try Data(contentsOf: Self.fixtures.appendingPathComponent("\(name).json"))
        return SpotlightAnswer(try decoder.decode(Spotlight044.Components.Schemas.Spotlight.self, from: data))
    }

    private func routes(_ name: String, role: String = "director") throws -> [SchoolRoute?] {
        try fixture(name).rows.map { $0.target.flatMap { spotlightRoute($0, role: role) } }
    }

    @Test func everyFixtureDecodesAndEveryRowOpensAScreen() throws {
        let names = try FileManager.default.contentsOfDirectory(atPath: Self.fixtures.path)
            .filter { $0.hasPrefix("spotlight-") && $0.hasSuffix(".json") }
        #expect(names.count == 13)
        for name in names {
            let answer = try fixture(String(name.dropLast(5)))
            for row in answer.rows {
                let route = row.target.flatMap { spotlightRoute($0, role: "director") }
                #expect(route?.hasRequiredArguments == true, "\(name) \(row.id)")
            }
            #expect(answer.rows.isEmpty || answer.parts.allSatisfy { $0.problem == nil }, "a problem withholds the rows: \(name)")
        }
    }

    @Test func aDatedLessonOpensItsRegisterWithThePupilAndTheMarkOnly() throws {
        let answer = try fixture("spotlight-dated-attendance")
        #expect(answer.parts == [SpotlightPart(kind: "date", label: "الاثنين 21 ديسمبر 2026", without: "غياب مريم")])
        #expect(answer.validUntil == ISO8601DateFormatter().date(from: "2026-12-22T23:00:00Z"))
        let first = try #require(try routes("spotlight-dated-attendance", role: "teacher").first ?? nil)
        #expect(first == SchoolRoute(
            .Register, id: "5e550000-0000-4000-8000-000000000001",
            prefill: ["student": "5a1c0000-0000-4000-8000-000000000001", "mark": "absent"]
        ))
    }

    @Test func datesFillTheTimetableTheChangeSheetTheCoverOptionsAndTheAbsenceForm() throws {
        #expect(try routes("spotlight-dated-timetable") == [
            SchoolRoute(.SubjectWeek, id: "5a1c0000-0000-4000-8000-000000000002", relatedId: "student", date: "2026-12-23"),
        ])
        #expect(try routes("spotlight-lesson-change") == [SchoolRoute(.SessionCancellation, id: "5e550000-0000-4000-8000-000000000003", date: "2026-12-23")])
        #expect(try routes("spotlight-cover-and-absence") == [
            SchoolRoute(.CoverOptions, id: "5e550000-0000-4000-8000-000000000003", relatedId: "ab5e0000-0000-4000-8000-000000000001", date: "2026-12-23"),
            SchoolRoute(.ReportTeacherAbsence, id: "57af0000-0000-4000-8000-000000000001", date: "2026-12-23", prefill: ["staffName": "أمينة سعدي"]),
        ])
        // A teacher's timetable on a typed date opens her week, as on Android; without one, her record.
        let teacher = SpotlightTarget(screen: "staff_member", id: "s1", query: [:])
        #expect(spotlightRoute(teacher, role: "director") == SchoolRoute(.StaffDetail, id: "s1"))
        #expect(spotlightRoute(SpotlightTarget(screen: "staff_member", id: "s1", query: ["date": "2026-12-23"]), role: "director")
            == SchoolRoute(.SubjectWeek, id: "s1", relatedId: "teacher", date: "2026-12-23"))
        // The cover coordinator reports a colleague's absence, as the server offers it.
        let coordinator = SchoolAccess(role: "teacher", permissions: [], verifiedCoverCoordinator: true)
        #expect(coordinator.allows(.ReportTeacherAbsence))
        #expect(!SchoolAccess(role: "teacher", permissions: []).allows(.ReportTeacherAbsence))
        #expect(!SchoolAccess(role: "finance_officer", permissions: ["tuition"]).allows(.ReportTeacherAbsence))
        #expect(spotlightRoute(SpotlightTarget(screen: "family_week", id: "c1", query: ["date": "2026-12-23"]), role: "guardian")
            == SchoolRoute(.FamilyWeek, id: "c1", date: "2026-12-23"))
        // 066 FR-043: both timetable actions open the office's day, carrying what was typed.
        let asked = ["group": "g1", "date": "2027-01-06", "start": "09:15", "once": "1"]
        #expect(spotlightRoute(SpotlightTarget(screen: "new_lesson", id: nil, query: asked), role: "director")
            == SchoolRoute(.Week, date: "2027-01-06", prefill: asked))
        #expect(spotlightRoute(SpotlightTarget(screen: "office_week", id: nil, query: ["teacher": "t1"]), role: "director")
            == SchoolRoute(.Week, prefill: ["teacher": "t1"]))
    }

    @Test func anAmountOpensOnePaymentFormPerPayerAndAnAudienceAnUnsavedComposer() throws {
        #expect(try routes("spotlight-payment-amount").map { $0?.page } == [.RecordPayment, .RecordPayment])
        #expect(try routes("spotlight-payment-amount").first ?? nil == SchoolRoute(
            .RecordPayment, id: "9a7e0000-0000-4000-8000-000000000001", prefill: ["amount": "5000"]
        ))
        let notices = try routes("spotlight-group-notice")
        #expect(notices.first ?? nil == SchoolRoute(.Inbox, relatedId: "compose", prefill: [
            "groups": "6a0b0000-0000-4000-8000-000000000001,6a0b0000-0000-4000-8000-000000000002", "recipients": "guardians",
        ]))
        #expect(notices.allSatisfy { $0.map { InboxRoute($0) == .compose(nil) } ?? false })
        #expect(try routes("spotlight-pupil-message") == [
            SchoolRoute(.Inbox, relatedId: "compose", prefill: ["student": "5a1c0000-0000-4000-8000-000000000002", "recipients": "guardians"]),
            SchoolRoute(.StudentRecord, id: "5a1c0000-0000-4000-8000-000000000002"),
        ])
    }

    @Test func aValueThatNeedsAChoiceOffersTheServersQueries() throws {
        let year = try #require(try fixture("spotlight-date-year").parts.first)
        #expect(year.problem != nil && year.choices.map(\.q) == ["جدول أحمد 2026-01-02", "جدول أحمد 2027-01-02"])
        let separator = try #require(try fixture("spotlight-amount-separator").parts.first)
        #expect(separator.choices.map(\.q) == ["دفعة أحمد 1500", "دفعة أحمد 1.5"])
        let recipients = try #require(try fixture("spotlight-recipients-missing").parts.first)
        #expect(recipients.kind == "recipients" && recipients.without == "رسالة الثالثة" && recipients.choices.count == 3)
    }

    @Test func aPrefillIsNeverSavedWithTheBackStack() throws {
        let route = SchoolRoute(.RecordPayment, id: "p1", prefill: ["amount": "5000"])
        let back = try JSONDecoder().decode(SchoolRoute.self, from: JSONEncoder().encode(route))
        #expect(back == SchoolRoute(.RecordPayment, id: "p1"))
    }

    /// FR-013: past `validUntil` a row does not open; the same words are asked again.
    @Test func aStaleAnswerIsAskedAgainInsteadOfOpening() async {
        let now = Date()
        var stale = Fake().answer
        stale.validUntil = now.addingTimeInterval(-1)
        let model = SpotlightModel(service: Fake(answer: stale))
        await model.run { _ in "" }
        #expect(model.mayOpen(at: now.addingTimeInterval(-2)))
        let attempt = model.attempt
        #expect(!model.mayOpen(at: now))
        #expect(model.stale && model.attempt == attempt + 1)
    }

    /// FR-014: the register suggests the mark; nothing in it marks.
    @Test func theRegisterSuggestsTheMarkAndNeverMarks() {
        let prefill = ["student": "s1", "mark": "absent"]
        let names = ["s1": "مريم"]
        func of(_ marks: [String: RegisterMark] = [:], canWrite: Bool = true, submitted: Bool = false, prefill: [String: String] = prefill) -> RegisterSuggestion? {
            RegisterSuggestion.of(prefill: prefill, names: names, marks: marks, canWrite: canWrite, submitted: submitted)?.suggestion
        }
        #expect(of() == .suggest(name: "مريم"))
        #expect(of(["s1": .present]) == .suggest(name: "مريم"))
        #expect(of(["s1": .absent]) == .already(name: "مريم"))
        #expect(of(canWrite: false, submitted: true) == .submitted(name: "مريم"))
        #expect(of(canWrite: false) == nil)
        #expect(of(prefill: ["student": "s2", "mark": "absent"]) == nil)
        #expect(of(prefill: ["student": "s1", "mark": "present"]) == nil)
        #expect(of(prefill: [:]) == nil)
    }
}

/// 044 FR-011, FR-023: the best hit's own actions, and a chosen task keeping its role.
@MainActor @Suite struct SpotlightRoleTests {
    private struct Fake: SpotlightService {
        func answer(_ step: SpotlightStep) async throws -> SpotlightAnswer { SpotlightAnswer() }
    }

    @Test func bestHitCarriesItsOwnRolesActionsOnly() {
        let best = SpotlightRow(id: "student:1", title: "مريم", subject: "student:1")
        let own = (1...4).map { SpotlightRow(id: "t\($0)", title: "فعل", task: "attendance", subject: "student:1") }
        let other = SpotlightRow(id: "o", title: "فعل", task: "child-progress", subject: "student:1", membershipId: "m2")
        #expect(SpotlightRules.quick(best, in: [best, other] + own).map(\.id) == ["t1", "t2", "t3"])
        #expect(SpotlightRules.quick(nil, in: own).isEmpty)
    }

    @Test func aChosenTaskStaysUnderItsRoleUntilItIsRemoved() {
        let model = SpotlightModel(service: Fake())
        model.choose(task: "child-progress", label: "التقدّم", acting: "m2")
        #expect(model.step.acting == "m2" && model.choice == "التقدّم")
        model.stepBack()
        #expect(model.step.acting == nil && model.choice == nil && !model.canStepBack)
    }
}
