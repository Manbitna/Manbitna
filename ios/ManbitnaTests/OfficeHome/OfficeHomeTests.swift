import Foundation
import NotificationCenter041
import Testing
@testable import Manbitna

/// 012 FR-044 to FR-051, 017 FR-036: the office home draws what the school sends and nothing else.
@MainActor @Suite struct OfficeHomeTests {
    static let target = #"{"screen":"cover_desk","webPath":"/s/x/director/cover"}"#

    static let director = """
    {"role":"director","date":"2026-12-12","weekday":6,"now":"13:00","refreshSeconds":300,
     "quickActions":[{"id":"enrol_student","variant":"secondary","target":{"screen":"enrol_student","webPath":"/e"}},
                     {"id":"new_notice","variant":"primary","target":{"screen":"inbox_drafts","webPath":"/n"}}],
     "decisions":{"calm":false,"items":[
       {"id":"registers","count":2,"tone":"overdue","primary":true,
        "action":{"screen":"outstanding_registers","webPath":"/o"},
        "oldest":{"groupName":"الأولى أ","start":"08:00","end":"09:00","sessionId":"s-1","date":"2026-12-09"},
        "remindSessionId":"s-1"},
       {"id":"enrolment","count":3,"tone":"waiting","primary":false,
        "action":{"screen":"students","query":{"status":"applicant"},"webPath":"/s"},
        "names":["بلال","رياض"],"unverifiedGuardians":1}]},
     "uncoveredNone":true}
    """

    static let finance = """
    {"role":"finance_officer","date":"2026-12-12","weekday":6,"now":"13:00","refreshSeconds":300,"quickActions":[],
     "fees":{"outstanding":888500,"overdue":156500,"collectedThisMonth":0,"overdueCharges":3,"overduePayers":2,
             "recentPayments":[],"todayByMethod":[{"method":"cash","amount":70000}],
             "recordTarget":{"screen":"payers","webPath":"/p"},"target":{"screen":"tuition_follow_up","webPath":"/t"},
             "overdueTarget":{"screen":"tuition_follow_up","webPath":"/t"}}}
    """

    private func decode(_ json: String) throws -> HomeWire.HomeSummary {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return try decoder.decode(HomeWire.HomeSummary.self, from: Data(json.utf8))
    }

    @Test func theDirectorHomeKeepsTheOldestRegisterAndTheFilledAction() throws {
        let summary = try decode(Self.director)
        let decisions = try #require(summary.decisions)
        #expect(decisions.items.map(\.id.rawValue) == ["registers", "enrolment"])
        #expect(decisions.items.map(\.primary) == [true, false])
        let oldest = try #require(decisions.items[0].oldest)
        #expect(oldest.value1.groupName == "الأولى أ" && oldest.value2.date == "2026-12-09")
        #expect(decisions.items[0].remindSessionId == "s-1")
        #expect(summary.quickActions.map(\.id.rawValue) == ["enrol_student", "new_notice"])
    }

    @Test func aFinanceOfficerGetsFeesAndNothingElse() throws {
        let summary = try decode(Self.finance)
        #expect(summary.fees?.overdue == 156_500)
        #expect(summary.decisions == nil && summary.attendance == nil && summary.groups == nil)
        #expect(summary.quickActions.isEmpty)
        // 012 FR-025: today's receipts by method, and recording only for who may.
        #expect(summary.fees?.todayByMethod?.map(\.method) == ["cash"] && summary.fees?.recordTarget != nil)
        let reader = try decode(Self.finance.replacingOccurrences(of: #"{"screen":"payers","webPath":"/p"}"#, with: "null"))
        #expect(reader.fees?.recordTarget == nil)
    }

    /// 012 FR-021: the pupils to contact are a field of their own; without any there is no key.
    @Test func thePupilsToContactComeBesideTheDecisions() throws {
        #expect(try decode(Self.director).absentToContact == nil)
        let some = try decode(Self.director.replacingOccurrences(of: #""uncoveredNone":true"#, with: #""absentToContact":4,"uncoveredNone":true"#))
        #expect(some.absentToContact == 4)
    }

    /// 041 FR-006: a cover alert opens the desk on the day of the absence.
    @Test func aCoverAlertOpensTheDeskOnItsDay() throws {
        let target = try JSONDecoder().decode(NotificationCenter041.Components.Schemas.Target.self, from: Data(#"{"screen":"cover_desk","date":"2026-12-24"}"#.utf8))
        #expect(NotificationCenterPages.route(target) == SchoolRoute(.CoverDesk, date: "2026-12-24"))
    }

    @Test func targetsOpenTheSameScreensAsTheWeb() throws {
        let decisions = try #require(try decode(Self.director).decisions)
        #expect(HomeAction(decisions.items[0].action).route == SchoolRoute(.Outstanding))
        #expect(HomeAction(decisions.items[1].action).route == SchoolRoute(.Students, prefill: ["view": "applicant"]), "002 FR-029")
        #expect(HomeAction(decisions.items[1].action).webPath == "/s")
        // A target that needs an id and has none opens nothing: the web path is the way out.
        let withoutId = try JSONDecoder().decode(HomeWire.Target.self, from: Data(#"{"screen":"payer","webPath":"/p"}"#.utf8))
        #expect(HomeAction(withoutId).route == nil)
        let payer = try JSONDecoder().decode(HomeWire.Target.self, from: Data(#"{"screen":"payer","id":"p-1","webPath":"/p"}"#.utf8))
        #expect(HomeAction(payer).route == SchoolRoute(.TuitionPayer, id: "p-1"))
    }

    /// 005 FR-021: the home's unread line opens the list of families that have not opened the notice.
    @Test func noticeTargetsOpenTheNoticeAndItsReadList() throws {
        func target(_ screen: String) throws -> HomeWire.Target {
            try JSONDecoder().decode(HomeWire.Target.self, from: Data(#"{"screen":"\#(screen)","id":"n-1","webPath":"/n"}"#.utf8))
        }
        #expect(HomeAction(try target("notice")).route == SchoolRoute(.Inbox, id: "n-1"))
        #expect(HomeAction(try target("notice_recipients")).route == SchoolRoute(.Inbox, id: "n-1", relatedId: "status"))
    }

    /// 008 FR-011: the checklist of a new school, its count and the screen of each step.
    @Test func setupStepsKeepTheirOrderAndOpenTheirScreen() throws {
        func step(_ id: String, _ done: Bool, _ screen: String?, optional: Bool = false) -> String {
            let target = screen.map { #"{"screen":"\#($0)","id":null,"query":{},"webPath":"/w"}"# } ?? "null"
            return #"{"id":"\#(id)","label":"\#(id)","done":\#(done),"optional":\#(optional),"webOnly":\#(id == "fees"),"target":\#(target)}"#
        }
        let steps = [
            step("details", true, "school_settings"), step("year", false, "academic_years"), step("programme", false, "programmes"),
            step("rooms", false, "rooms", optional: true), step("teacher", false, "new_staff"), step("group", false, "groups"),
            step("students", false, "enrol_student"), step("timetable", false, "timetables"), step("fees", false, nil, optional: true),
        ]
        let summary = try decode(#"{"role":"director","date":"2026-12-12","weekday":6,"now":"13:00","refreshSeconds":300,"quickActions":[],"setup":[\#(steps.joined(separator: ","))]}"#)
        let setup = try #require(summary.setup)
        #expect(SetupChecklist.progress(setup) == (1, 7))
        #expect(setup.compactMap { $0.target.map { HomeAction($0).route } } == [
            SchoolRoute(.Settings), SchoolRoute(.Calendar, relatedId: "years"), SchoolRoute(.Calendar, relatedId: "programmes"),
            SchoolRoute(.Calendar, relatedId: "rooms"), SchoolRoute(.Staff, relatedId: "new"), SchoolRoute(.Groups), SchoolRoute(.Enrol),
            SchoolRoute(.Timetables),
        ])
        #expect(try decode(Self.director).setup == nil)
    }

    /// 021 FR-013: the selection goes as the list holds it, with one change.
    @Test func aBulkInventoryChangeSendsTheSelection() {
        var state = MbDataViewState()
        state.view = "good"
        state.q = "3"
        state.filters = ["room": "none"]
        let all = InventoryChange.move(roomId: nil).body(state.selectAll())
        #expect(all.change == .move && all.all == true && all.ids == nil && all.roomId == nil && all.view == .good && all.q == "3")
        #expect(all.filters?.additionalProperties == ["room": "none"])
        var some = MbDataViewState()
        some.ids = ["a"]
        let retire = InventoryChange.retire(reason: "broken").body(some)
        #expect(retire.change == .retire && retire.ids == ["a"] && retire.reason == "broken" && retire.all != true)
        #expect(InventoryChange.condition(repair: true).body(some).condition == .repair)
    }

    // MARK: Model

    private final class Script: OfficeHomeService, @unchecked Sendable {
        var answers: [Result<HomeWire.HomeSummary, APIError>]
        init(_ answers: [Result<HomeWire.HomeSummary, APIError>]) { self.answers = answers }
        func summary() async throws(APIError) -> HomeWire.HomeSummary { try answers.removeFirst().get() }
        func today() async throws(APIError) -> OfficeToday {
            func session(_ id: String, _ start: String, _ end: String, _ status: String = "scheduled") -> OfficeSession {
                OfficeSession(id: id, groupLabel: id, startTime: start, endTime: end, status: status, extra: false, needsTeacher: "none", changes: [])
            }
            return OfficeToday(
                date: "2026-12-12", needsTeacher: [],
                sessions: [session("over", "00:00", "00:01"), session("running", "00:00", "23:59"), session("cancelled", "00:00", "23:59", "cancelled")]
            )
        }
        func registers() async throws(APIError) -> RegisterProgress { RegisterProgress(submitted: 1, expected: 2) }
        func outstanding(until day: String) async throws(APIError) -> [OutstandingRegister] { [] }
        func absentPupils() async throws(APIError) -> [AbsentPupil] {
            ["absent", "late", "excused"].map {
                AbsentPupil(studentId: $0, studentName: $0, groupLabel: "g", mark: $0, markId: $0, attempts: 0)
            }
        }
    }

    @Test func aFailedRefreshKeepsTheLastAnswerOnScreen() async throws {
        let ok = try decode(Self.director)
        let model = OfficeHomeModel(service: Script([.success(ok), .failure(.transport(.offline))]))
        await model.load()
        #expect(model.summary != nil && model.failure == nil)
        await model.load()
        #expect(model.summary != nil, "the last answer stays")
        #expect(model.failure != nil)
        #expect(model.refreshSeconds == 300)
    }

    // 028 FR-036 with 012 FR-047: back on Home within the refresh time, after no write of the app, waits for the rest.
    @Test func aRecentAnswerIsNotAskedAgainUntilItsTimeOrAWrite() async throws {
        let model = OfficeHomeModel(service: Script([.success(try decode(Self.director))]))
        #expect(model.freshFor() == nil, "nothing loaded yet")
        await model.load()
        // The revision the load started from (other suites may write meanwhile).
        let (at, revision) = try #require(model.fresh.map { ($0.at, $0.revision) })
        #expect(model.freshFor(now: at + .seconds(10), revision: revision) == .seconds(290))
        #expect(model.freshFor(now: at + .seconds(301), revision: revision) == nil, "the five minutes are over")
        #expect(model.freshFor(now: at, revision: revision + 1) == nil, "a write of the app's own")
    }

    @Test func onlySessionsUnderWayRunAndALateArrivalIsNotAbsent() async throws {
        // A summary with a day: the sessions are read only when it has a timeline.
        let day = Self.director.replacingOccurrences(of: #""uncoveredNone":true"#, with: #""timeline":{"now":"13:00","done":0,"doneGroups":[],"upcoming":[],"upcomingTotal":0,"target":{"screen":"office_today","webPath":"/t"}}"#)
        let model = OfficeHomeModel(service: Script([.success(try decode(day))]))
        await model.load()
        #expect(model.running.map(\.id) == ["running"])
        await model.loadAbsentees()
        #expect(model.absentees?.map(\.mark) == ["absent", "excused"])
    }

    // 033 FR-020, US6/AC5: the «يحتاج انتباهك» cards arrive ordered by the school; the app shows five and expands.
    private static func card(_ id: String, urgent: Bool = false, route: String = "unregistered") -> String {
        """
        {"id":"\(id)","kind":"future_kind","word":"","title":"t-\(id)","status":"s","urgent":\(urgent),"escalated":false,
         "since":"2026-12-12T08:00:00Z","action":{"label":"فتح","route":"\(route)","id":null,"presentation":"page"}}
        """
    }

    private func director(attention: String) throws -> HomeWire.HomeSummary {
        try decode(Self.director.replacingOccurrences(of: #""uncoveredNone":true"#, with: #""attention":\#(attention),"uncoveredNone":true"#))
    }

    @Test func attentionIsNullForARoleWithoutCardsAndAbsentFromOlderAnswers() throws {
        #expect(try decode(Self.director).attention == nil)
        #expect(try director(attention: "null").attention == nil)
    }

    @Test func attentionShowsTheFirstFiveInTheSchoolsOrderAndExpandsInPlace() throws {
        let ids = (1...7).map { "c\($0)" }
        let cards = try #require(try director(attention: #"{"cards":[\#(ids.map { Self.card($0, urgent: $0 == "c1") }.joined(separator: ","))]}"#).attention?.cards)
        #expect(cards.map(\.id) == ids)
        #expect(AttentionBlock.shown(cards, expanded: false).map(\.id) == Array(ids.prefix(5)))
        #expect(AttentionBlock.hiddenCount(cards, expanded: false) == 7)
        #expect(AttentionBlock.shown(cards, expanded: true).map(\.id) == ids)
        #expect(AttentionBlock.hiddenCount(cards, expanded: true) == nil)
        #expect(AttentionBlock.hiddenCount(Array(cards.prefix(5)), expanded: false) == nil)
    }

    @Test func anUnknownCardTypeGetsTheBellAndAnUnknownRouteDisablesTheAction() throws {
        let cards = try #require(try director(attention: #"{"cards":[\#(Self.card("c1"))]}"#).attention?.cards)
        #expect(AttentionBlock.icon(kind: cards[0].kind) == "bell")
        #expect(AttentionBlock.route(for: cards[0].action) == nil)
        #expect(cards[0].action.presentation == .page && cards[0].action.id == nil)
    }
}
