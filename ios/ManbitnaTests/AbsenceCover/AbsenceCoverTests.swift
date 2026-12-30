import Foundation
import Testing
@testable import Manbitna

/// Absence and cover logic (P32 to P34; 004 US1, US2; 015 FR-027, FR-029, FR-041).
@MainActor
struct AbsenceCoverTests {
    // MARK: Scripted services

    private final class Absences: AbsenceService, @unchecked Sendable {
        private let lock = NSLock()
        private var _reports: [(staffId: String?, reason: String?, lateReason: String?)] = []
        private var _details = 0
        var confirmFailure: APIError?
        var reportFailure: APIError?
        private(set) var updated: [(id: String, endsAt: Date, reason: String?)] = []
        var stored = Absences.sample(status: "reported")

        var reports: [(staffId: String?, reason: String?, lateReason: String?)] { lock.withLock { _reports } }
        var details: Int { lock.withLock { _details } }

        static func sample(status: String) -> AbsenceRecord {
            AbsenceRecord(
                id: "a1", staff: AbsenceStaffRef(id: "s1", name: "Amina"), startsAt: Date(timeIntervalSince1970: 0),
                endsAt: Date(timeIntervalSince1970: 86_400), reason: nil, status: status, reportedBy: "Amina",
                onBehalf: false, enteredAfterStart: false, lateReason: nil, confirmedBy: nil, withdrawnReason: nil,
                affectedSessions: []
            )
        }

        func report(staffId: String?, startsAt: Date, endsAt: Date, reason: String?, lateReason: String?) async throws(APIError) -> AbsenceRecord {
            lock.withLock { _reports.append((staffId, reason, lateReason)) }
            if let reportFailure { throw reportFailure }
            return Absences.sample(status: "reported")
        }

        func list(staffId: String?) async throws(APIError) -> [AbsenceRecord] { [stored] }

        func detail(id: String) async throws(APIError) -> AbsenceRecord {
            lock.withLock { _details += 1 }
            return stored
        }

        func confirm(id: String) async throws(APIError) -> AbsenceRecord {
            if let confirmFailure { throw confirmFailure }
            return Absences.sample(status: "confirmed")
        }

        func withdraw(id: String, reason: String) async throws(APIError) -> AbsenceRecord { Absences.sample(status: "withdrawn") }

        func update(id: String, startsAt: Date, endsAt: Date, reason: String?) async throws(APIError) -> AbsenceRecord {
            updated.append((id, endsAt, reason))
            return Absences.sample(status: "reported")
        }
    }

    private final class Cover: CoverService, @unchecked Sendable {
        private let lock = NSLock()
        private var _requests: [CoverDecisionRequest] = []
        var decideFailure: APIError?
        var desk = CoverDeskSnapshot(date: "2026-12-07", items: [])
        var options = CoverOptionsData(free: [], override: [], blocked: [])

        var requests: [CoverDecisionRequest] { lock.withLock { _requests } }

        func desk(date: String?) async throws(APIError) -> CoverDeskSnapshot { desk }
        func options(sessionId: String) async throws(APIError) -> CoverOptionsData { options }
        func history(sessionId: String) async throws(APIError) -> [CoverDecisionRecord] { [] }

        func decide(sessionId: String, request: CoverDecisionRequest) async throws(APIError) -> CoverDecisionRecord {
            lock.withLock { _requests.append(request) }
            if let decideFailure { throw decideFailure }
            return CoverDecisionRecord(id: "d-new", kind: request.kind)
        }
    }

    private static func code(_ error: APIError?) -> String? {
        if case .problem(let problem)? = error { problem.code } else { nil }
    }

    private static let algiers = TimeZone(identifier: "Africa/Algiers")!
    private static let auckland = TimeZone(identifier: "Pacific/Auckland")!

    private static func item(decision: CoverDecisionRecord? = nil) -> CoverDeskItem {
        CoverDeskItem(
            sessionId: "sess", groupLabel: "6A", sessionDate: "2026-12-07", startTime: "08:00", endTime: "09:00",
            roomName: nil, absenceId: "a1", absenceStatus: "confirmed", absentTeacher: AbsenceStaffRef(id: "s1", name: "Amina"),
            state: decision == nil ? "pending" : "assigned", decision: decision
        )
    }

    private static let free = CoverCandidate(staffId: "t1", name: "Yusuf", hasAccount: true, overrideFlags: [], blockedReasons: [])
    private static let busy = CoverCandidate(staffId: "t2", name: "Nour", hasAccount: false, overrideFlags: ["busy"], blockedReasons: [])
    private static let blocked = CoverCandidate(staffId: "t3", name: "Sara", hasAccount: true, overrideFlags: [], blockedReasons: ["not_active"])

    // MARK: Window (015 FR-041)

    @Test func aWholeDayAbsenceRunsFromTheStartOfItsFirstDayToTheStartOfTheDayAfterItsLast() throws {
        let window = try #require(absenceWindow(
            span: .allDay, startDate: LocalDate(iso: "2026-12-07"), endDate: LocalDate(iso: "2026-12-08"),
            startTime: nil, endTime: nil, zone: Self.algiers
        ))
        var calendar = absenceCalendar(Self.algiers)
        calendar.timeZone = Self.algiers
        #expect(calendar.dateComponents([.day, .hour, .minute], from: window.startsAt) == DateComponents(day: 7, hour: 0, minute: 0))
        #expect(calendar.dateComponents([.day, .hour, .minute], from: window.endsAt) == DateComponents(day: 9, hour: 0, minute: 0))
    }

    @Test func anHoursAbsenceKeepsItsTimesAndIsNeverWidenedToADay() throws {
        let window = try #require(absenceWindow(
            span: .hours, startDate: LocalDate(iso: "2026-12-07"), endDate: LocalDate(iso: "2026-12-07"),
            startTime: AbsenceClock("07:30"), endTime: AbsenceClock("11:00"), zone: Self.algiers
        ))
        #expect(window.endsAt.timeIntervalSince(window.startsAt) == 3.5 * 3600)
    }

    @Test func theWindowFollowsTheSchoolsZoneNotThePhones() throws {
        func start(_ zone: TimeZone) throws -> Date {
            try #require(absenceWindow(
                span: .hours, startDate: LocalDate(iso: "2026-12-07"), endDate: LocalDate(iso: "2026-12-07"),
                startTime: AbsenceClock("08:00"), endTime: AbsenceClock("09:00"), zone: zone
            )).startsAt
        }
        // Auckland is UTC+13 in December, Algiers UTC+1: the same wall-clock time is twelve hours apart.
        #expect(try start(Self.algiers).timeIntervalSince(start(Self.auckland)) == 12 * 3600)
    }

    @Test func anEndThatDoesNotComeAfterTheStartOrAMissingDateGivesNoWindow() {
        let day = LocalDate(iso: "2026-12-07")
        #expect(absenceWindow(span: .allDay, startDate: day, endDate: LocalDate(iso: "2026-12-06"), startTime: nil, endTime: nil, zone: Self.algiers) == nil)
        #expect(absenceWindow(span: .hours, startDate: day, endDate: day, startTime: AbsenceClock("09:00"), endTime: AbsenceClock("09:00"), zone: Self.algiers) == nil)
        #expect(absenceWindow(span: .hours, startDate: day, endDate: day, startTime: nil, endTime: AbsenceClock("09:00"), zone: Self.algiers) == nil)
        #expect(absenceWindow(span: .allDay, startDate: nil, endDate: day, startTime: nil, endTime: nil, zone: Self.algiers) == nil)
    }

    // MARK: Report (004 US1, FR-011)

    private func window(starting offset: TimeInterval, now: Date) -> AbsenceWindow {
        AbsenceWindow(startsAt: now.addingTimeInterval(offset), endsAt: now.addingTimeInterval(offset + 3600))
    }

    /// FR-011: only the school knows whether an affected session has started; the form asks once it says so.
    @Test func theLateReasonIsAskedOnlyWhenTheSchoolSaysASessionHasStarted() async {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let service = Absences()
        let model = ReportAbsenceModel(service: service)
        let today = window(starting: -1800, now: now)

        service.reportFailure = .problem(APIProblem(status: 422, code: "late_reason_required", title: "", errors: nil))
        #expect(!(await model.submit(staffId: "s1", window: today, reason: nil, lateReason: "")))
        #expect(service.reports.count == 1 && model.lateReasonNeeded)
        #expect(!(await model.submit(staffId: "s1", window: today, reason: nil, lateReason: " ab ")))
        #expect(service.reports.count == 1, "the school is not asked again without a reason")

        service.reportFailure = nil
        #expect(await model.submit(staffId: "s1", window: today, reason: " flu ", lateReason: " phoned at 7 "))
        #expect(service.reports.last?.staffId == "s1" && service.reports.last?.reason == "flu")
        #expect(service.reports.last?.lateReason == "phoned at 7")
    }

    /// FR-043: a teacher changes a report nobody confirmed, in place.
    @Test func changingAReportAddsNone() async {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let service = Absences()
        let model = ReportAbsenceModel(service: service)
        let later = window(starting: 0, now: now)
        #expect(await model.submit(staffId: nil, window: later, reason: "", lateReason: nil, absenceId: "a1"))
        #expect(service.reports.isEmpty)
        #expect(service.updated.first?.id == "a1" && service.updated.first?.endsAt == later.endsAt && service.updated.first?.reason == nil)
    }

    /// FR-043: a whole day by its day, several by the first and the last, anything else with its times.
    @Test func anAbsenceIsWrittenByItsDaysOrItsTimes() throws {
        let l10n = L10n(.ar), digits = SchoolDigits(arabicIndic: false)
        let setting = AbsencePageSetting(zone: Self.algiers, monthNames: "maghreb", showHijri: false, weekendDays: [])
        func day(_ iso: String) throws -> String {
            formatSessionDay(try #require(LocalDate(iso: iso)), language: "ar", monthNames: "maghreb", digits: digits)
        }
        func write(_ from: String, _ to: String, _ span: AbsenceSpan, _ clocks: (String, String)? = nil) throws -> String {
            let w = try #require(absenceWindow(
                span: span, startDate: LocalDate(iso: from), endDate: LocalDate(iso: to), startTime: clocks.flatMap { AbsenceClock($0.0) },
                endTime: clocks.flatMap { AbsenceClock($0.1) }, zone: Self.algiers
            ))
            return AbsenceFormat.range(w.startsAt, w.endsAt, setting, l10n: l10n, digits: digits)
        }
        #expect(try write("2026-12-07", "2026-12-07", .allDay) == l10n.t("absence-whole-day", day("2026-12-07")))
        #expect(try write("2026-12-07", "2026-12-09", .allDay) == l10n.t("absence-range", day("2026-12-07"), day("2026-12-09")))
        #expect(try write("2026-12-07", "2026-12-07", .hours, ("10:00", "12:15")) == "\(day("2026-12-07")) \(timeRange("10:00", "12:15", digits))")
    }

    @Test func aWindowThatEndsBeforeItStartsIsRefusedBeforeTheCall() async {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let service = Absences()
        let model = ReportAbsenceModel(service: service)
        #expect(!(await model.submit(staffId: nil, window: AbsenceWindow(startsAt: now, endsAt: now), reason: nil, lateReason: nil)))
        #expect(Self.code(model.problem) == "validation_failed")
        #expect(service.reports.isEmpty)
    }

    // MARK: Confirm (015 FR-029)

    @Test func confirmingShowsTheNewStatusAndARefusalReloadsTheStateButKeepsTheReason() async {
        let service = Absences()
        let model = AbsencesModel(service: service)
        #expect(await model.confirm("a1"))
        #expect(model.detail?.status == "confirmed")

        service.confirmFailure = .problem(APIProblem(status: 409, code: "absence_status_invalid", title: "", errors: nil))
        service.stored = Absences.sample(status: "withdrawn")
        #expect(!(await model.confirm("a1")))
        #expect(model.detail?.status == "withdrawn", "the page shows the state the school holds now")
        #expect(Self.code(model.problem) == "absence_status_invalid", "and says why the action did not happen")
        #expect(service.details == 1)
    }

    @Test func withdrawingNeedsAReason() async {
        let model = AbsencesModel(service: Absences())
        #expect(!(await model.withdraw("a1", reason: " x ")))
        #expect(Self.code(model.problem) == "reason_required")
        #expect(await model.withdraw("a1", reason: "She is back"))
        #expect(model.detail?.status == "withdrawn")
    }

    // MARK: Cover decisions (015 FR-027)

    @Test func aBlockedTeacherIsNeverSentAndAnOverrideNeedsItsReason() async {
        let cover = Cover()
        let model = CoverOptionsModel(service: cover)
        model.begin(with: Self.item())

        #expect(!(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.blocked, overrideReason: "", changeReason: "", inviteEmail: "", allowAnnouncements: false)))
        #expect(Self.code(model.problem) == "substitute_unavailable")
        #expect(!(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.busy, overrideReason: "no", changeReason: "", inviteEmail: "", allowAnnouncements: false)))
        #expect(Self.code(model.problem) == "override_reason_required")
        #expect(cover.requests.isEmpty)

        #expect(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.busy, overrideReason: " covering a free period ", changeReason: "", inviteEmail: " n@example.test ", allowAnnouncements: true))
        let sent = cover.requests.last
        #expect(sent?.kind == "assigned")
        #expect(sent?.substituteStaffId == "t2")
        #expect(sent?.overrideReason == "covering a free period")
        #expect(sent?.inviteEmail == "n@example.test", "a substitute without an account is invited")
        #expect(sent?.expectedDecisionId == nil)
        #expect(sent?.allowAnnouncements == true)
    }

    @Test func aFreeTeacherWithAnAccountSendsNoOverrideAndNoInvitation() async {
        let cover = Cover()
        let model = CoverOptionsModel(service: cover)
        model.begin(with: Self.item())
        #expect(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.free, overrideReason: "stale", changeReason: "", inviteEmail: "stale@example.test", allowAnnouncements: false))
        #expect(cover.requests.last?.overrideReason == nil)
        #expect(cover.requests.last?.inviteEmail == nil)
    }

    @Test func replacingADecisionExpectsItAndNeedsAChangeReason() async {
        let cover = Cover()
        let model = CoverOptionsModel(service: cover)
        model.begin(with: Self.item(decision: CoverDecisionRecord(id: "d1", kind: "assigned", substituteName: "Yusuf")))

        #expect(!(await model.leaveUncovered(sessionId: "sess", absenceId: "a1", note: "nobody free", changeReason: "")))
        #expect(Self.code(model.problem) == "reason_required")
        #expect(await model.leaveUncovered(sessionId: "sess", absenceId: "a1", note: "nobody free", changeReason: "Yusuf is ill"))
        #expect(cover.requests.last?.expectedDecisionId == "d1")
        #expect(cover.requests.last?.changeReason == "Yusuf is ill")
    }

    /// FR-011: a session that has started needs a reason, for a substitute and for leaving it uncovered.
    @Test func aStartedSessionNeedsAReasonAndThenTakesASubstitute() async {
        let cover = Cover()
        cover.options = CoverOptionsData(free: [Self.free], override: [], blocked: [], absenceStatus: "confirmed", changeReasonRequired: true)
        let model = CoverOptionsModel(service: cover)
        model.begin(with: Self.item())
        #expect(await model.loadOptions(sessionId: "sess"))
        #expect(model.needsReason && !model.replacesDecision)
        #expect(!(await model.leaveUncovered(sessionId: "sess", absenceId: "a1", note: "nobody free", changeReason: "")))
        #expect(Self.code(model.problem) == "reason_required" && cover.requests.isEmpty)
        #expect(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.free, overrideReason: "", changeReason: "Called late", inviteEmail: "", allowAnnouncements: false))
        #expect(cover.requests.last?.changeReason == "Called late")
    }

    /// FR-042: confirming reads the choices again.
    @Test func confirmingTheAbsenceReadsTheChoicesAgain() async {
        let cover = Cover()
        cover.options = CoverOptionsData(free: [], override: [], blocked: [], absenceStatus: "confirmed", canCancel: true)
        let model = CoverOptionsModel(service: cover)
        #expect(await model.confirmAbsence("a1", sessionId: "sess", with: Absences()))
        #expect(model.options?.absenceStatus == "confirmed")
    }

    @Test func leavingUncoveredNeedsANote() async {
        let cover = Cover()
        let model = CoverOptionsModel(service: cover)
        model.begin(with: Self.item())
        #expect(!(await model.leaveUncovered(sessionId: "sess", absenceId: "a1", note: " ", changeReason: "")))
        #expect(Self.code(model.problem) == "reason_required")
        #expect(cover.requests.isEmpty)
        #expect(await model.leaveUncovered(sessionId: "sess", absenceId: "a1", note: "Trip", changeReason: ""))
        #expect(cover.requests.last?.kind == "uncovered" && cover.requests.last?.note == "Trip")
    }

    /// FR-010, 038 FR-048: the row of a covered session leads to the composer addressed to its group's guardians.
    @Test func theFamiliesRouteAddressesTheGroupsGuardians() {
        let route = CoverQueueItem.familiesRoute(group: "g1")
        #expect(route.page == .Inbox && route.relatedId == "compose")
        #expect(route.prefill == ["groups": "g1", "recipients": "guardians"])
    }

    @Test func aConflictShowsTheDecisionNowInForceAndTheNextTryExpectsIt() async {
        let cover = Cover()
        cover.options = CoverOptionsData(free: [Self.free], override: [], blocked: [])
        var conflict = APIProblem(status: 409, code: "cover_conflict", title: "", errors: nil)
        conflict.currentDecision = CurrentCoverDecision(id: "d9", kind: "assigned", substituteName: "Nour")
        cover.decideFailure = .problem(conflict)
        let model = CoverOptionsModel(service: cover)
        model.begin(with: Self.item())

        #expect(!(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.free, overrideReason: "", changeReason: "", inviteEmail: "", allowAnnouncements: false)))
        #expect(model.conflictDetected)
        #expect(model.conflictDecision?.id == "d9")
        #expect(model.conflictDecision?.substituteName == "Nour")
        #expect(model.options?.free == [Self.free], "the options are read again")
        #expect(model.replacesDecision, "deciding again replaces what the other person decided, with a reason")

        cover.decideFailure = nil
        #expect(!(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.free, overrideReason: "", changeReason: "", inviteEmail: "", allowAnnouncements: false)))
        #expect(await model.assign(sessionId: "sess", absenceId: "a1", candidate: Self.free, overrideReason: "", changeReason: "I need Yusuf here", inviteEmail: "", allowAnnouncements: false))
        #expect(cover.requests.last?.expectedDecisionId == "d9")
        #expect(!model.conflictDetected)
    }

    @Test func aConflictWithoutTheDecisionReadsTheDeskForIt() async {
        let cover = Cover()
        cover.desk = CoverDeskSnapshot(date: "2026-12-07", items: [Self.item(decision: CoverDecisionRecord(id: "d7", kind: "cancelled"))])
        cover.decideFailure = .problem(APIProblem(status: 409, code: "cover_conflict", title: "", errors: nil))
        let model = CoverOptionsModel(service: cover)
        model.begin(with: Self.item())
        _ = await model.leaveUncovered(sessionId: "sess", absenceId: "a1", note: "none", changeReason: "")
        #expect(model.conflictDecision?.id == "d7")
        #expect(model.expectedDecisionId == "d7")
    }

    // MARK: Words

    @Test func aProblemWithCurrentDecisionDecodes() throws {
        let json = """
        {"status":409,"code":"cover_conflict","title":"x","current_decision":{"id":"d1","session_id":"s","absence_id":"a","kind":"assigned","late":false,"decided_by":"Dina","decided_at":"2026-12-07T07:30:00Z","substitute":{"staff_id":"t","name":"Yusuf","override_flags":[],"invited":false}}}
        """
        let problem = try JSONDecoder().decode(APIProblem.self, from: Data(json.utf8))
        #expect(problem.currentDecision?.id == "d1")
        #expect(problem.currentDecision?.decidedBy == "Dina")
        #expect(problem.currentDecision?.substituteName == "Yusuf")
        let plain = try JSONDecoder().decode(APIProblem.self, from: Data(#"{"status":409,"code":"cover_conflict","title":"x","current_decision":7}"#.utf8))
        #expect(plain.code == "cover_conflict", "a decision that does not decode never loses the problem")
        #expect(plain.currentDecision == nil)
    }

    @Test func refusalsThisAppRaisesItselfAreWordedInTheAppLanguage() {
        let l10n = L10n(.en)
        func message(_ code: String, title: String = "") -> String {
            AbsenceWords.message(.problem(APIProblem(status: 422, code: code, title: title, errors: nil)), l10n)
        }
        #expect(message("late_reason_required") == l10n.t("android-absence-error-late-reason"))
        #expect(message("override_reason_required") == l10n.t("problem-override-reason-required"))
        #expect(message("substitute_unavailable") == l10n.t("problem-substitute-unavailable"))
        #expect(message("late_reason_required", title: "The school's own sentence") == "The school's own sentence")
    }
}

private extension CoverDecisionRecord {
    init(id: String, kind: String, substituteName: String? = nil) {
        self.init(id: id, kind: kind, note: nil, changeReason: nil, decidedBy: nil, decidedAt: nil, substituteName: substituteName)
    }
}

private extension CurrentCoverDecision {
    init(id: String, kind: String, substituteName: String?) {
        let json = #"{"id":"\#(id)","kind":"\#(kind)"\#(substituteName.map { #","substitute":{"name":"\#($0)"}"# } ?? "")}"#
        self = try! JSONDecoder().decode(CurrentCoverDecision.self, from: Data(json.utf8))
    }
}
