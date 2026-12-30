import Foundation
import Observation

/// Why a report did not go through, when no field is to blame. `notice` is the one to change instead, or its newer state.
struct AbsenceProblem: Equatable {
    /// The Fluent id of the app's own words; nil shows what the school answered.
    var key: String?
    var error: APIError?
    var notice: AbsenceNotice?
}

/// What is typed in the sheet: a new report, a change of `notice`, or its cancellation. Kept in memory only (FR-013).
/// Port of Android `AbsenceDraft`.
@MainActor @Observable
final class AbsenceDraft {
    enum Kind { case report, change, cancel }
    enum Day: String { case today, tomorrow, other }

    let kind: Kind
    let notice: AbsenceNotice?
    fileprivate(set) var clientId: String
    /// A change always names its days.
    var day: Day
    /// One other day needs only the first field.
    var first: String { didSet { if last < first { last = first } } }
    var last: String
    var category: String?
    var channel = "phone"
    var reason = ""
    fileprivate(set) var saving = false
    fileprivate(set) var problem: AbsenceProblem?
    /// `days`, `category` or `reason` to the Fluent id of what is wrong with it.
    fileprivate(set) var refused: [String: String] = [:]

    init(_ kind: Kind, notice: AbsenceNotice? = nil, today: String = "", clientId: String = "") {
        self.kind = kind
        self.notice = notice
        self.clientId = clientId
        day = kind == .report ? .today : .other
        first = notice?.firstDay ?? today
        last = notice?.lastDay ?? today
        category = notice?.category
    }

    func span(today: String) -> (first: String, last: String) {
        switch day {
        case .today: (today, today)
        case .tomorrow: { ($0, $0) }(SchedDates.addingDays(1, to: today) ?? today)
        case .other: (first, last)
        }
    }
}

/// The announced absences of one pupil (059) and the sheet over them. Nothing is queued: without an answer the person
/// is told, and the next try carries the same id, so the school records one report. Port of Android `AbsenceNoticesModel`.
@MainActor @Observable
final class AbsenceNoticesModel {
    static let startNew = "new"

    let studentId: String
    let office: Bool
    private let service: AbsenceNoticesService

    private(set) var list: AbsenceNotices?
    private(set) var failure: APIError?
    private(set) var draft: AbsenceDraft?
    /// A new report whose answer never came: opening the form again finds it, with its id.
    private var unanswered: AbsenceDraft?
    private var begun = false

    init(service: AbsenceNoticesService, studentId: String, office: Bool = false) {
        self.service = service
        self.studentId = studentId
        self.office = office
    }

    private static func newId() -> String { UUID().uuidString.lowercased() }

    func load() async {
        do throws(APIError) {
            list = try await service.list(studentId)
            failure = nil
        } catch {
            guard !Task.isCancelled else { return }
            // The link may have ended (FR-012): what was read before goes with it.
            if case .problem(let p) = error, [403, 404].contains(p.status) { list = nil }
            failure = error
        }
    }

    /// Opens what the page before asked for, once: `new`, or the id of the report to cancel.
    func begin(_ start: String?) {
        guard !begun, let start, let items = list?.items else { return }
        begun = true
        if start == Self.startNew { report() } else if let notice = items.first(where: { $0.id == start && $0.canCancel }) { cancel(notice) }
    }

    func report() {
        guard let list, list.canReport else { return }
        draft = unanswered ?? AbsenceDraft(.report, today: list.today, clientId: Self.newId())
    }

    func change(_ notice: AbsenceNotice) { draft = AbsenceDraft(.change, notice: notice) }

    func cancel(_ notice: AbsenceNotice) { draft = AbsenceDraft(.cancel, notice: notice) }

    func dismiss() { draft = nil }

    /// Sends the draft; the Fluent id of what to tell the person once the school has it, else nil and the draft says why.
    func send() async -> String? {
        guard let d = draft, let list, !d.saving else { return nil }
        d.problem = nil
        d.refused = check(d, list)
        guard d.refused.isEmpty else { return nil }
        let days = d.span(today: list.today)
        let category = d.category ?? ""
        let reason = office ? d.reason.trimmingCharacters(in: .whitespacesAndNewlines) : nil
        if d.kind == .report { unanswered = d }
        d.saving = true
        defer { d.saving = false }
        do throws(APIError) {
            let saved: AbsenceNotice = switch (d.kind, d.notice) {
            case (.change, let notice?): try await service.change(notice, days: days, category: category, reason: reason)
            case (.cancel, let notice?): try await service.cancel(notice, reason: reason)
            default: try await service.report(studentId, clientId: d.clientId, days: days, category: category, channel: office ? d.channel : nil)
            }
            unanswered = nil
            keep(saved)
            // An earlier try had arrived and the form was edited since: the school holds what was sent first.
            if d.kind == .report, saved.firstDay != days.first || saved.lastDay != days.last || saved.category != category {
                d.clientId = Self.newId()
                d.problem = AbsenceProblem(key: "absence-notice-problem-overlap", notice: saved)
                return nil
            }
            if draft === d { draft = nil }
            return switch d.kind {
            case .report: office ? "absence-notice-recorded" : "absence-notice-sent"
            case .change: "absence-notice-changed"
            case .cancel: "absence-notice-cancelled"
            }
        } catch {
            d.problem = problem(error)
            return nil
        }
    }

    private func problem(_ error: APIError) -> AbsenceProblem {
        guard case .problem(let answer) = error else {
            if case .transport = error { return AbsenceProblem(key: "absence-notice-not-sent") }
            return AbsenceProblem(error: error)
        }
        // Refused, so nothing was recorded under this id; after a server error the next try still needs it.
        if answer.status < 500 { unanswered = nil }
        if let notice = answer.absence { keep(notice) }
        return AbsenceProblem(error: error, notice: answer.absence)
    }

    private func keep(_ notice: AbsenceNotice) {
        if let at = list?.items.firstIndex(where: { $0.id == notice.id }) {
            list?.items[at] = notice
        } else {
            list?.items.insert(notice, at: 0)
        }
    }

    /// The server's own rules (`domain::pupil_absence`), said beside the field before anything is sent.
    private func check(_ d: AbsenceDraft, _ list: AbsenceNotices) -> [String: String] {
        var refused: [String: String] = [:]
        if office, d.kind != .report, d.reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            refused["reason"] = "absence-notice-problem-reason"
        }
        guard d.kind != .cancel else { return refused }
        if d.category == nil { refused["category"] = "absence-notice-problem-category" }
        // ISO days compare as text.
        let days = d.span(today: list.today)
        let fixed = !office && d.notice?.hasStarted == true
        if days.last < days.first {
            refused["days"] = "absence-notice-problem-order"
        } else if !office, (fixed ? days.last : days.first) < list.today {
            refused["days"] = "absence-notice-problem-past"
        } else if let end = SchedDates.addingDays(list.maxDays, to: days.first), end <= days.last {
            refused["days"] = "absence-notice-problem-too-long"
        } else if let end = SchedDates.addingDays(list.maxDaysAhead, to: list.today), days.last > end {
            refused["days"] = "absence-notice-problem-too-far"
        }
        return refused
    }
}
