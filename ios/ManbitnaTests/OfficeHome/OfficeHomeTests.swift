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
        var reminders: [Result<Void, APIError>] = []
        init(_ answers: [Result<HomeWire.HomeSummary, APIError>]) { self.answers = answers }
        func summary() async throws(APIError) -> HomeWire.HomeSummary { try answers.removeFirst().get() }
        func remind(sessionId: String) async throws(APIError) { try reminders.removeFirst().get() }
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

    @Test func aReminderIsSentOnceAndARateLimitMeansAlreadyReminded() async {
        let script = Script([])
        let limited = APIProblem(status: 429, code: "rate_limited", title: "", errors: nil)
        script.reminders = [.success(()), .failure(.problem(limited)), .failure(.transport(.offline))]
        let model = OfficeHomeModel(service: script)
        await model.remind("a")
        await model.remind("b")
        #expect(model.reminded == ["a", "b"] && model.remindFailure == nil)
        await model.remind("c")
        #expect(!model.reminded.contains("c") && model.remindFailure != nil)
    }
}
