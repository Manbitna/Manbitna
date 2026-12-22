import Foundation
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
             "recentPayments":[],"target":{"screen":"tuition_follow_up","webPath":"/t"},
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
    }

    @Test func targetsOpenTheSameScreensAsTheWeb() throws {
        let decisions = try #require(try decode(Self.director).decisions)
        #expect(HomeAction(decisions.items[0].action).route == SchoolRoute(.Outstanding))
        #expect(HomeAction(decisions.items[1].action).route == SchoolRoute(.Students))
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
        func outstanding() async throws(APIError) -> [OutstandingRegister] { [] }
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
        let revision = try #require(model.fresh?.revision)
        let left = try #require(model.freshFor(revision: revision))
        #expect(left > .seconds(290) && left <= .seconds(300))
        #expect(model.freshFor(now: .now + .seconds(301), revision: revision) == nil, "the five minutes are over")
        #expect(model.freshFor(revision: revision + 1) == nil, "a write of the app's own")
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
