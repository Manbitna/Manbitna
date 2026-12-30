import Foundation
import HTTPTypes
import OpenAPIRuntime
import PupilAbsences059
import Testing
import os
@testable import Manbitna

/// The school of 059 behind the app's real client and middleware: one report per client id, no overlap, and only the
/// version that was read may be changed. Fictional data. Port of Android `FakeAbsenceNoticesApi`.
private final class AbsenceSchool: ClientTransport, Sendable {
    static let today = "2026-12-29"

    struct State {
        var items: [[String: Any]] = []
        /// The bodies of the writes that arrived.
        var writes: [NSDictionary] = []
        var offline = false
        /// The next write is recorded and its answer is lost on the way back.
        var loseAnswer = false
        /// The link ended, or was never verified.
        var refused = false
    }

    private let state = OSAllocatedUnfairLock(uncheckedState: State())
    @discardableResult func with<T>(_ body: (inout State) throws -> T) rethrows -> T { try state.withLockUnchecked { try body(&$0) } }

    static func notice(_ id: String, _ first: String = today, _ last: String? = nil, category: String = "illness", version: Int = 1, state: String = "active") -> [String: Any] {
        let open = state == "active"
        return [
            "id": id, "studentId": "p-1", "version": version, "firstDay": first, "lastDay": last ?? first, "category": category, "state": state,
            "started": first < today, "canChange": open, "canCancel": open,
            "history": [["version": 1, "event": "reported", "firstDay": first, "lastDay": last ?? first, "category": category, "at": "2026-12-29T07:10:00Z", "by": "you"]],
        ]
    }

    func send(_ request: HTTPRequest, body: HTTPBody?, baseURL: URL, operationID: String) async throws -> (HTTPResponse, HTTPBody?) {
        let data = if let body { try await Data(collecting: body, upTo: 1 << 20) } else { Data() }
        let parts = (request.path ?? "").split(separator: "/").map(String.init)
        let (status, json): (Int, [String: Any]) = try with { state in
            if state.offline { throw URLError(.notConnectedToInternet) }
            if state.refused { return (404, Self.problem(404, "not_found")) }
            let sent = (try? JSONSerialization.jsonObject(with: data)) as? NSDictionary ?? [:]
            let answer = Self.answer(&state, operationID, parts, sent)
            if operationID != "listPupilAbsenceNotices", state.loseAnswer {
                state.loseAnswer = false
                throw URLError(.timedOut)
            }
            return answer
        }
        let answer = try JSONSerialization.data(withJSONObject: json)
        return (HTTPResponse(status: .init(code: status), headerFields: [.contentType: status < 400 ? "application/json" : "application/problem+json"]), HTTPBody(answer))
    }

    private static func problem(_ status: Int, _ code: String, _ notice: [String: Any]? = nil) -> [String: Any] {
        var body: [String: Any] = ["title": "كلمات المدرسة", "status": status, "code": code]
        body["notice"] = notice
        return body
    }

    private static func answer(_ state: inout State, _ operation: String, _ parts: [String], _ sent: NSDictionary) -> (Int, [String: Any]) {
        func text(_ item: [String: Any], _ key: String) -> String { item[key] as? String ?? "" }
        let (first, last) = (sent["firstDay"] as? String ?? "", sent["lastDay"] as? String ?? "")
        let category = sent["category"] as? String ?? ""
        switch operation {
        case "listPupilAbsenceNotices":
            return (200, ["today": today, "maxDays": 14, "maxDaysAhead": 60, "canReport": true, "items": state.items])
        case "reportPupilAbsence":
            state.writes.append(sent)
            let id = sent["clientId"] as? String ?? ""
            if let known = state.items.first(where: { text($0, "id") == id }) { return (200, known) }
            if let other = state.items.first(where: { text($0, "state") == "active" && text($0, "firstDay") <= last && first <= text($0, "lastDay") }) {
                return (409, problem(409, "absence_overlap", other))
            }
            state.items.insert(notice(id, first, last, category: category), at: 0)
            return (201, state.items[0])
        default:
            state.writes.append(sent)
            guard let at = state.items.firstIndex(where: { parts.contains(text($0, "id")) }) else { return (404, problem(404, "not_found")) }
            let (id, version) = (text(state.items[at], "id"), state.items[at]["version"] as? Int ?? 0)
            guard sent["version"] as? Int == version else { return (409, problem(409, "stale_version", state.items[at])) }
            state.items[at] = operation == "changePupilAbsence"
                ? notice(id, first, last, category: category, version: version + 1)
                : notice(id, text(state.items[at], "firstDay"), text(state.items[at], "lastDay"), version: version + 1, state: "cancelled")
            return (200, state.items[at])
        }
    }
}

/// 059: reporting, changing and cancelling a child's absence from the phone. Port of Android `AbsenceNoticesModelTest`.
@MainActor
struct AbsenceNoticesTests {
    private let school = AbsenceSchool()
    private var today: String { AbsenceSchool.today }

    private func model(office: Bool = false) async -> AbsenceNoticesModel {
        let client = PupilAbsences059.Client(
            serverURL: URL(string: "https://school.example.test/api/v1")!, transport: school,
            middlewares: [ManbitnaMiddleware(credentials: StubCredentials(token: "tok"))]
        )
        let model = AbsenceNoticesModel(service: AbsenceNoticesService(client: client, membershipId: "m1"), studentId: "p-1", office: office)
        await model.load()
        return model
    }

    private var sent: [String?] { school.with { $0.writes.map { $0["clientId"] as? String } } }

    /// FR-001, SC-001: today is chosen and only the reason is missing.
    @Test func todayIsChosenAndOnlyTheReasonIsMissing() async throws {
        let m = await model()
        m.report()
        #expect(await m.send() == nil)
        #expect(m.draft?.refused == ["category": "absence-notice-problem-category"])
        #expect(sent.isEmpty, "nothing left the phone")
        m.draft?.category = "illness"
        #expect(await m.send() == "absence-notice-sent")
        #expect(m.draft == nil)
        let saved = try #require(m.list?.items.first)
        #expect(saved.firstDay == today && saved.lastDay == today && saved.category == "illness")
        #expect(school.with { $0.writes[0]["channel"] } == nil)
    }

    /// Edge case: a double tap or a retry makes one report.
    @Test func aRetryNeverMakesASecondReport() async {
        let m = await model()
        m.report()
        m.draft?.category = "travel"
        school.with { $0.loseAnswer = true }
        #expect(await m.send() == nil)
        #expect(m.draft?.problem?.key == "absence-notice-not-sent")
        // Closed and opened again: the same form, under the same id.
        m.dismiss()
        m.report()
        #expect(m.draft?.category == "travel")
        #expect(await m.send() == "absence-notice-sent")
        #expect(sent.count == 2 && sent[0] == sent[1])
        #expect(school.with { $0.items.count } == 1)
        #expect(m.list?.items.count == 1)
        // The next report is a new one.
        m.report()
        #expect(m.draft?.clientId != sent[0])
    }

    @Test func anEditAfterALostAnswerIsNotSaidToBeSent() async {
        let m = await model()
        m.report()
        m.draft?.category = "travel"
        school.with { $0.loseAnswer = true }
        _ = await m.send()
        m.draft?.day = .tomorrow
        #expect(await m.send() == nil)
        #expect(m.draft?.problem?.key == "absence-notice-problem-overlap")
        #expect(m.draft?.problem?.notice?.firstDay == today, "the report the school holds is offered to change")
        #expect(school.with { $0.items.count } == 1)
    }

    /// US1 AC4.
    @Test func withoutAConnectionNothingIsQueuedAndTheFormStays() async {
        let m = await model()
        school.with { $0.offline = true }
        m.report()
        m.draft?.category = "family"
        #expect(await m.send() == nil)
        #expect(m.draft?.problem?.key == "absence-notice-not-sent")
        #expect(m.draft?.category == "family" && m.draft?.saving == false)
        #expect(m.list?.items.isEmpty == true && sent.isEmpty)
    }

    /// FR-003.
    @Test func anOverlapOffersTheOtherReport() async throws {
        let m = await model()
        school.with { $0.items = [AbsenceSchool.notice("theirs", AbsenceSchool.today, "2026-12-30")] } // the other guardian, meanwhile
        m.report()
        m.draft?.category = "illness"
        #expect(await m.send() == nil)
        let offered = try #require(m.draft?.problem?.notice)
        #expect(offered.id == "theirs")
        m.change(offered)
        m.draft?.last = "2026-12-31"
        #expect(await m.send() == "absence-notice-changed")
        #expect(m.list?.items.map(\.lastDay) == ["2026-12-31"])
    }

    /// US4 AC2.
    @Test func aStaleChangeOverwritesNothingAndShowsTheNewerState() async throws {
        school.with { $0.items = [AbsenceSchool.notice("n", "2027-01-04", "2027-01-05")] }
        let m = await model()
        let read = try #require(m.list?.items.first)
        school.with { $0.items = [AbsenceSchool.notice("n", "2027-01-04", "2027-01-08", version: 2)] }
        m.change(read)
        m.draft?.last = "2027-01-04"
        #expect(await m.send() == nil)
        #expect(m.draft?.problem?.notice?.lastDay == "2027-01-08")
        #expect(m.list?.items.first?.lastDay == "2027-01-08")
        #expect(school.with { $0.items[0]["lastDay"] as? String } == "2027-01-08")
    }

    /// FR-001, FR-004, FR-005: the days are checked before anything is sent.
    @Test func theDaysAreCheckedBeforeSending() async {
        func refusal(_ m: AbsenceNoticesModel, _ first: String, _ last: String) async -> String? {
            m.draft?.first = first
            m.draft?.last = last
            let before = sent.count
            _ = await m.send()
            let refused = m.draft?.refused["days"]
            if refused != nil { #expect(sent.count == before) }
            return refused
        }
        let m = await model()
        m.report()
        m.draft?.day = .other
        m.draft?.category = "travel"
        #expect(await refusal(m, "2027-01-05", "2027-01-04") == "absence-notice-problem-order")
        #expect(await refusal(m, "2026-12-28", today) == "absence-notice-problem-past")
        #expect(await refusal(m, today, "2027-01-12") == "absence-notice-problem-too-long")
        #expect(await refusal(m, "2027-02-28", "2027-02-28") == "absence-notice-problem-too-far")
        #expect(await refusal(m, today, "2027-01-11") == nil)
        // A guardian's started report keeps its first day; its last day is not put in the past.
        school.with { $0.items = [AbsenceSchool.notice("s", "2026-12-27", "2026-12-31")] }
        await m.load()
        m.list?.items.first.map(m.change)
        #expect(await refusal(m, "2026-12-27", "2026-12-28") == "absence-notice-problem-past")
        // The office also records past days.
        school.with { $0.items = [] }
        let office = await model(office: true)
        office.report()
        office.draft?.day = .other
        office.draft?.category = "illness"
        #expect(await refusal(office, "2026-12-20", "2026-12-21") == nil)
        #expect(school.with { $0.items.count } == 1)
    }

    /// FR-005.
    @Test func theOfficeSaysHowItWasToldAndWhyItChanges() async {
        let m = await model(office: true)
        m.report()
        m.draft?.category = "appointment"
        m.draft?.channel = "desk"
        #expect(await m.send() == "absence-notice-recorded")
        #expect(school.with { $0.writes[0]["channel"] as? String } == "desk")
        m.list?.items.first.map(m.cancel)
        #expect(await m.send() == nil)
        #expect(m.draft?.refused == ["reason": "absence-notice-problem-reason"])
        m.draft?.reason = " سُجّل لتلميذ آخر "
        #expect(await m.send() == "absence-notice-cancelled")
        #expect(school.with { $0.writes.last?["reason"] as? String } == "سُجّل لتلميذ آخر")
        #expect(m.list?.items.first?.state == "cancelled")
    }

    /// FR-012.
    @Test func aLinkThatEndedTakesTheReportsAway() async {
        school.with { $0.items = [AbsenceSchool.notice("n")] }
        let m = await model()
        #expect(m.list?.items.count == 1)
        school.with { $0.refused = true }
        await m.load()
        #expect(m.list == nil)
        m.report()
        #expect(m.draft == nil)
    }

    @Test func thePageOpensWhatWasAskedOnce() async {
        school.with { $0.items = [AbsenceSchool.notice("n")] }
        let m = await model(office: true)
        m.begin("n")
        #expect(m.draft?.kind == .cancel)
        m.dismiss()
        m.begin("n")
        #expect(m.draft == nil)
        let new = await model(office: true)
        new.begin(AbsenceNoticesModel.startNew)
        #expect(new.draft?.kind == .report)
    }

    /// FR-013: whatever prints these values for a log or a crash report, the reason is not in it.
    @Test func theReasonIsReadButNeverPrinted() async throws {
        school.with { $0.items = [AbsenceSchool.notice("n", "2026-12-28", "2026-12-30")] }
        let m = await model()
        let list = try #require(m.list)
        #expect(list.items[0].category == "illness" && list.items[0].hasStarted)
        #expect(!String(describing: list).contains("illness"))
        m.report()
        m.draft?.category = "illness"
        _ = await m.send()
        let problem = try #require(m.draft?.problem)
        #expect(problem.notice?.category == "illness")
        #expect(!String(describing: problem).contains("illness"))
        #expect(!String(reflecting: problem).contains("illness"))
    }

    // MARK: Where the reports open from

    @Test func onlyTheOfficeAndGuardiansOpenTheReports() { // FR-012, FR-013
        func allows(_ role: String) -> Bool { SchoolAccess(role: role, permissions: ["contact_visibility"]).allows(.PupilAbsences) }
        #expect(["director", "administrator", "guardian"].allSatisfy(allows))
        #expect(!["teacher", "finance_officer", "student", "operator"].contains(where: allows))
        #expect(!SchoolRoute(.PupilAbsences).hasRequiredArguments)
        // FR-011: the push's link holds the pupil's id only.
        #expect(AttentionRoutes.production.route(key: "pupil_absence", id: "p-1") == SchoolRoute(.PupilAbsences, id: "p-1"))
    }

    @Test func homeSaysHowManyAndOpensThatView() throws { // FR-010
        let json = """
        {"role":"director","date":"2026-12-29","weekday":2,"now":"08:10","refreshSeconds":300,"quickActions":[],
         "announcedAbsences":{"count":3,"target":{"screen":"absent_today","query":{"view":"announced"},"webPath":"/x"}}}
        """
        let line = try #require(try JSONDecoder().decode(HomeWire.HomeSummary.self, from: Data(json.utf8)).announcedAbsences)
        #expect(line.count == 3)
        #expect(HomeAction(line.target).route == SchoolRoute(.AbsentPupils, prefill: ["view": "announced"]))
    }

    private struct Lists: QueueSource {
        func page(_ path: String, query: [(String, String)]) async throws(APIError) -> Data {
            let contact = #""contact":{"attempts":0,"last_outcome":null}"#
            let who = #""student":{"id":"p-1","name":"سلمى"},"group":{"id":"g-1","label":"الأولى أ"}"#
            return Data((query.contains { $0 == ("view", "announced") }
                ? #"{"items":[],"announced":[{"id":"n1",\#(who),\#(contact),"first_day":"2026-12-29","last_day":"2026-12-29"}]}"#
                : #"{"items":[{"mark_id":"m1","mark":"absent","announced":true,\#(who),\#(contact)}]}"#).utf8)
        }
        func post(_ path: String, json: Data?) async throws(APIError) -> Data { Data() }
    }

    @Test func theAnnouncedPupilsAreRowsWithoutAMarkAndWithoutTheReason() async throws { // FR-009, FR-013
        typealias Item = AbsentPupilsList.Item
        let source = AbsentPupilsSource(school: Lists())
        let l10n = L10n(.ar)
        let dates = SchoolDates(language: "ar", calendar: SchoolCalendar(), digits: SchoolDigits())
        var opened: [SchoolRoute] = []
        func row(_ view: String) async throws -> MbDataRow {
            let item = try #require(try QueuePage<Item>.decode(try await source.page("", query: [("view", view)])).items.first)
            return AbsentPupilsList.row(item, id: "x", l10n: l10n, dates: dates, canCall: true) { opened.append($0) }
        }
        let announced = try await row("announced")
        #expect(announced.chip?.label == l10n.t("contact-not-marked"))
        announced.button?.action()
        announced.menu.last?.action()
        #expect(opened == [SchoolRoute(.CallGuardian, id: "p-1"), SchoolRoute(.PupilAbsences, id: "p-1", prefill: ["start": "n1"])])
        let marked = try await row("all")
        #expect(marked.second.contains(l10n.t("contact-announced")))
        #expect(!marked.second.contains(l10n.t("contact-not-called")))
    }
}
