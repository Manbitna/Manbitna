import Foundation
import Observation

// State holders of the absence and cover pages (feature 004 US1, US2; port of Android `AbsenceViewModels.kt` and
// `CoverViewModels.kt`). Rules the school enforces again are checked here first so
// the person is told at the action, not after a round trip.

/// How an absence is entered: whole days, or from one time to another (015 FR-041).
enum AbsenceSpan: String, CaseIterable, Sendable {
    case allDay, hours
}

/// The absence window as two instants, in the school's time zone (never the phone's).
struct AbsenceWindow: Equatable, Sendable {
    var startsAt: Date
    var endsAt: Date
}

/// A time of day without a date, written `HH:mm` as the server writes `TimeOfDay`.
struct AbsenceClock: Equatable, Hashable, Sendable {
    var hour: Int
    var minute: Int

    init?(hour: Int, minute: Int) {
        guard (0..<24).contains(hour), (0..<60).contains(minute) else { return nil }
        self.hour = hour
        self.minute = minute
    }

    init?(_ text: String) {
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        guard parts.count == 2, parts[0].count == 2, parts[1].count == 2,
              let hour = Int(parts[0]), let minute = Int(parts[1]) else { return nil }
        self.init(hour: hour, minute: minute)
    }

    var text: String { String(format: "%02d:%02d", hour, minute) }

    /// Quarter-hour choices for a whole day: every value is a real time, none needs typing.
    static let quarterHours: [AbsenceClock] = (0..<96).compactMap { AbsenceClock(hour: $0 / 4, minute: ($0 % 4) * 15) }
}

extension LocalDate {
    /// `YYYY-MM-DD`, as routes and the server write a date.
    var absenceISO: String { String(format: "%04d-%02d-%02d", year, month, day) }
}

func absenceCalendar(_ zone: TimeZone) -> Calendar {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = zone
    return calendar
}

/// The school's day of an instant.
func absenceToday(now: Date, zone: TimeZone) -> LocalDate {
    let parts = absenceCalendar(zone).dateComponents([.year, .month, .day], from: now)
    return LocalDate(year: parts.year ?? 2000, month: parts.month ?? 1, day: parts.day ?? 1) ?? LocalDate(year: 2000, month: 1, day: 1)!
}

/// Builds the window the server receives. A whole-day absence runs from the start of its first day to the start
/// of the day after its last; an hours absence keeps the chosen start and end times, so a two-hour absence is
/// never widened to a whole day. Nil when a date or time is missing or the end does not come after the start.
func absenceWindow(
    span: AbsenceSpan, startDate: LocalDate?, endDate: LocalDate?, startTime: AbsenceClock?, endTime: AbsenceClock?,
    zone: TimeZone
) -> AbsenceWindow? {
    guard let startDate, let endDate else { return nil }
    let calendar = absenceCalendar(zone)
    func moment(_ day: LocalDate, _ clock: AbsenceClock) -> Date? {
        calendar.date(from: DateComponents(
            year: day.year, month: day.month, day: day.day, hour: clock.hour, minute: clock.minute
        ))
    }
    let window: AbsenceWindow
    switch span {
    case .allDay:
        guard let first = moment(startDate, AbsenceClock(hour: 0, minute: 0)!),
              let lastStart = moment(endDate, AbsenceClock(hour: 0, minute: 0)!),
              let next = calendar.date(byAdding: .day, value: 1, to: lastStart)
        else { return nil }
        window = AbsenceWindow(startsAt: first, endsAt: next)
    case .hours:
        guard let startTime, let endTime, let first = moment(startDate, startTime), let last = moment(endDate, endTime)
        else { return nil }
        window = AbsenceWindow(startsAt: first, endsAt: last)
    }
    return window.endsAt > window.startsAt ? window : nil
}

private func validation(_ code: String, status: Int = 422) -> APIError {
    .problem(APIProblem(status: status, code: code, title: "", errors: nil))
}

private func trimmedOrNil(_ text: String?) -> String? {
    let trimmed = text?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    return trimmed.isEmpty ? nil : trimmed
}

/// A reason of at least 3 characters once trimmed (004 `reason_required`).
func absenceReasonIsValid(_ text: String?) -> Bool {
    (text?.trimmingCharacters(in: .whitespacesAndNewlines).count ?? 0) >= 3
}

// MARK: - Report

/// Teacher self-report and office on-behalf entry (004 US1).
@Observable @MainActor
final class ReportAbsenceModel {
    private(set) var submitting = false
    private(set) var created: AbsenceRecord?
    private(set) var problem: APIError?

    private let service: any AbsenceService
    private let now: @Sendable () -> Date

    init(service: any AbsenceService, now: @escaping @Sendable () -> Date = { Date() }) {
        self.service = service
        self.now = now
    }

    /// An on-behalf entry for an absence that already started says why it is late (FR-011).
    func needsLateReason(onBehalf: Bool, startsAt: Date) -> Bool {
        onBehalf && now() > startsAt
    }

    func clearProblem() {
        problem = nil
    }

    @discardableResult
    func submit(staffId: String?, window: AbsenceWindow, reason: String?, lateReason: String?) async -> Bool {
        guard !submitting else { return false }
        guard window.endsAt > window.startsAt else {
            problem = validation("validation_failed")
            return false
        }
        let onBehalf = !(staffId ?? "").isEmpty
        let late = needsLateReason(onBehalf: onBehalf, startsAt: window.startsAt)
        if late && !absenceReasonIsValid(lateReason) {
            problem = validation("late_reason_required")
            return false
        }
        submitting = true
        problem = nil
        defer { submitting = false }
        do throws(APIError) {
            created = try await service.report(
                staffId: onBehalf ? staffId : nil, startsAt: window.startsAt, endsAt: window.endsAt,
                reason: trimmedOrNil(reason), lateReason: late ? trimmedOrNil(lateReason) : nil
            )
            return true
        } catch {
            problem = error
            return false
        }
    }
}

// MARK: - Absences

/// The teacher's own absences, and the office's and coordinator's list and detail (004 US1).
@Observable @MainActor
final class AbsencesModel {
    private(set) var loading = false
    private(set) var loaded = false
    private(set) var items: [AbsenceRecord] = []
    private(set) var detail: AbsenceRecord?
    private(set) var problem: APIError?

    private let service: any AbsenceService

    init(service: any AbsenceService) {
        self.service = service
    }

    @discardableResult
    func loadList(staffId: String? = nil) async -> Bool {
        await run { () async throws(APIError) in items = try await service.list(staffId: staffId) }
    }

    @discardableResult
    func loadDetail(_ id: String) async -> Bool {
        await run { () async throws(APIError) in detail = try await service.detail(id: id) }
    }

    /// Confirming refreshes the absence and its sessions; a refusal (it was already decided, or this role may
    /// not) reloads the page so it shows the state the school holds, with the reason beside the action (015 FR-029).
    @discardableResult
    func confirm(_ id: String) async -> Bool {
        let confirmed = await run { () async throws(APIError) in detail = try await service.confirm(id: id) }
        if !confirmed, case .problem(let refusal)? = problem, refusal.code == "absence_status_invalid" || refusal.status == 403 {
            let reason = problem
            await loadDetail(id)
            problem = reason
        }
        return confirmed
    }

    @discardableResult
    func withdraw(_ id: String, reason: String) async -> Bool {
        guard absenceReasonIsValid(reason) else {
            problem = validation("reason_required")
            return false
        }
        return await run { () async throws(APIError) in
            detail = try await service.withdraw(id: id, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
        }
    }

    private func run(_ work: () async throws(APIError) -> Void) async -> Bool {
        loading = true
        problem = nil
        defer {
            loading = false
            loaded = true
        }
        do throws(APIError) {
            try await work()
            return true
        } catch {
            problem = error
            return false
        }
    }
}

// MARK: - Staff

/// The staff directory the office picks an absent teacher from (a selection only).
@Observable @MainActor
final class AbsenceStaffPickerModel {
    private(set) var loading = false
    private(set) var loaded = false
    private(set) var choices: [AbsenceStaffChoice] = []
    private(set) var problem: APIError?

    private let service: any AbsenceStaffService

    init(service: any AbsenceStaffService) {
        self.service = service
    }

    func search(_ query: String) async {
        loading = true
        problem = nil
        defer {
            loading = false
            loaded = true
        }
        do throws(APIError) {
            let found = try await service.search(query)
            if !Task.isCancelled { choices = found }
        } catch {
            if !Task.isCancelled { problem = error }
        }
    }
}

// MARK: - Cover desk

/// The cover desk for a date (004 US2).
@Observable @MainActor
final class CoverDeskModel {
    /// Undecided states come before the decided ones.
    static let order = ["pending", "pending_confirmation", "uncovered", "assigned", "cancelled"]

    private(set) var loading = false
    private(set) var loaded = false
    private(set) var date: String?
    private(set) var items: [CoverDeskItem] = []
    private(set) var problem: APIError?

    private let service: any CoverService

    init(service: any CoverService) {
        self.service = service
    }

    func grouped() -> [(state: String, items: [CoverDeskItem])] {
        Self.order.compactMap { state in
            let inState = items.filter { $0.state == state }
            return inState.isEmpty ? nil : (state, inState)
        }
    }

    var pendingCount: Int { items.filter { $0.state == "pending" }.count }

    @discardableResult
    func load(date requested: String? = nil) async -> Bool {
        loading = true
        problem = nil
        defer {
            loading = false
            loaded = true
        }
        do throws(APIError) {
            let desk = try await service.desk(date: requested)
            date = desk.date
            items = desk.items
            return true
        } catch {
            problem = error
            return false
        }
    }
}

// MARK: - Cover options and history

/// The cover choices of one session and its decision history (004 US2).
@Observable @MainActor
final class CoverOptionsModel {
    private(set) var loading = false
    private(set) var loaded = false
    private(set) var options: CoverOptionsData?
    private(set) var history: [CoverDecisionRecord] = []
    private(set) var latestDecision: CoverDecisionRecord?
    /// The decision in force that this person has seen: sent as `expected_decision_id`.
    private(set) var expectedDecisionId: String?
    /// Someone else decided first (`cover_conflict`): the decision now in force, which the person must read
    /// before deciding again.
    private(set) var conflictDecision: CoverDecisionRecord?
    private(set) var conflictDetected = false
    private(set) var problem: APIError?

    private let service: any CoverService
    private var sessionDate: String?

    init(service: any CoverService) {
        self.service = service
    }

    /// Starts from the desk row the person opened.
    func begin(with item: CoverDeskItem) {
        expectedDecisionId = item.decision?.id
        sessionDate = item.sessionDate
    }

    func needsOverrideReason(_ candidate: CoverCandidate) -> Bool {
        !candidate.overrideFlags.isEmpty
    }

    /// A decision that replaces one, or answers a conflict, says why (004 `reason_required`).
    var replacesDecision: Bool { expectedDecisionId != nil }

    @discardableResult
    func loadOptions(sessionId: String) async -> Bool {
        await run { () async throws(APIError) in options = try await service.options(sessionId: sessionId) }
    }

    @discardableResult
    func loadHistory(sessionId: String) async -> Bool {
        await run { () async throws(APIError) in history = try await service.history(sessionId: sessionId) }
    }

    @discardableResult
    func assign(
        sessionId: String, absenceId: String, candidate: CoverCandidate, overrideReason: String, changeReason: String,
        inviteEmail: String, allowAnnouncements: Bool
    ) async -> Bool {
        guard candidate.blockedReasons.isEmpty else {
            problem = validation("substitute_unavailable")
            return false
        }
        if needsOverrideReason(candidate) && !absenceReasonIsValid(overrideReason) {
            problem = validation("override_reason_required")
            return false
        }
        if replacesDecision && !absenceReasonIsValid(changeReason) {
            problem = validation("reason_required")
            return false
        }
        return await decide(sessionId: sessionId, CoverDecisionRequest(
            absenceId: absenceId, expectedDecisionId: expectedDecisionId, kind: "assigned",
            substituteStaffId: candidate.staffId,
            overrideReason: needsOverrideReason(candidate) ? trimmedOrNil(overrideReason) : nil,
            note: nil, changeReason: trimmedOrNil(changeReason),
            inviteEmail: candidate.hasAccount ? nil : trimmedOrNil(inviteEmail), allowAnnouncements: allowAnnouncements
        ))
    }

    /// `kind` is `uncovered` or `cancelled`; both need the note.
    @discardableResult
    func close(
        sessionId: String, absenceId: String, kind: String, note: String, changeReason: String, presence: CoverCancelPresence? = nil
    ) async -> Bool {
        guard absenceReasonIsValid(note) else {
            problem = validation("reason_required")
            return false
        }
        if replacesDecision && !absenceReasonIsValid(changeReason) {
            problem = validation("reason_required")
            return false
        }
        return await decide(sessionId: sessionId, CoverDecisionRequest(
            absenceId: absenceId, expectedDecisionId: expectedDecisionId, kind: kind, substituteStaffId: nil,
            overrideReason: nil, note: trimmedOrNil(note), changeReason: trimmedOrNil(changeReason),
            inviteEmail: nil, allowAnnouncements: nil, presence: kind == "cancelled" ? presence : nil
        ))
    }

    private func decide(sessionId: String, _ request: CoverDecisionRequest) async -> Bool {
        guard !loading else { return false }
        TelemetryHub.current.action("decide")
        conflictDetected = false
        conflictDecision = nil
        loading = true
        problem = nil
        defer { loading = false }
        do throws(APIError) {
            latestDecision = try await service.decide(sessionId: sessionId, request: request)
            return true
        } catch {
            problem = error
            if case .problem(let refusal) = error, refusal.code == "cover_conflict" {
                conflictDetected = true
                await adoptCurrentDecision(of: refusal, sessionId: sessionId)
            }
            return false
        }
    }

    /// The conflict carries the decision now in force; without it the desk is read again. Either way the next
    /// attempt expects that decision, and the options are read again.
    private func adoptCurrentDecision(of refusal: APIProblem, sessionId: String) async {
        if let current = refusal.currentDecision {
            conflictDecision = CoverDecisionRecord(current)
        } else if let desk = try? await service.desk(date: sessionDate) {
            conflictDecision = desk.items.first { $0.sessionId == sessionId }?.decision
        }
        expectedDecisionId = conflictDecision?.id
        if let fresh = try? await service.options(sessionId: sessionId) { options = fresh }
    }

    private func run(_ work: () async throws(APIError) -> Void) async -> Bool {
        loading = true
        problem = nil
        defer {
            loading = false
            loaded = true
        }
        do throws(APIError) {
            try await work()
            return true
        } catch {
            problem = error
            return false
        }
    }
}

private extension CoverDecisionRecord {
    init(_ current: CurrentCoverDecision) {
        self.init(
            id: current.id, kind: current.kind, note: current.note, changeReason: current.changeReason,
            decidedBy: current.decidedBy, decidedAt: current.decidedAt.flatMap { try? LenientISO8601().decode($0) },
            substituteName: current.substituteName
        )
    }
}

// MARK: - Cover coordinator

/// Whether this teacher is the verified cover coordinator: the school answers the cover desk only for an active
/// coordinator, so this exact read is the check (Android `MainActivity`). Sets `AppModel.verifiedCoverCoordinator`,
/// which `SchoolAccess.coverDesk` reads; never widens anything the school does not confirm.
@MainActor
enum CoverCoordinatorCheck {
    static func verify(app: AppModel) async {
        guard app.context?.role == "teacher", !app.isOffline, let membershipId = app.context?.membershipId else {
            app.verifiedCoverCoordinator = false
            return
        }
        let service = LiveCoverService(client: app.api.attendance, membershipId: membershipId)
        do throws(APIError) {
            _ = try await service.desk(date: nil)
            app.verifiedCoverCoordinator = true
        } catch {
            app.verifiedCoverCoordinator = false
        }
    }
}
