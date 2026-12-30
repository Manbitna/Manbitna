import Foundation
import Observation

/// 019: the subject of a week, as a route argument (`relatedId`) and as a query (`group_id` …).
enum SubjectKind: String, CaseIterable, Sendable {
    case group, teacher, room, student

    var titleKey: String { "subject-week-title-\(rawValue)" }
}

struct WeekSubject: Hashable, Sendable {
    var kind: SubjectKind
    var id: String
}

enum SubjectWeekRoute {
    /// The week page of one subject (Android `subjectWeek`): the id, then the kind; the date stays unset (this week).
    static func route(_ kind: SubjectKind, id: String) -> SchoolRoute {
        SchoolRoute(.SubjectWeek, id: id, relatedId: kind.rawValue)
    }
}

/// What the header says of a subject: its name, and whether it is still active.
struct SubjectHeading: Equatable, Sendable {
    var name: String
    var active: Bool
}

/// A session of the week with the ids its links need; `week` is what the table shows.
struct SubjectSession: Identifiable, Equatable, Sendable {
    var week: FamilySession
    var group: Sched.Ref
    var teacher: Sched.Ref?
    var room: Sched.Ref?

    var id: String { week.id }
}

/// A day with holidays or closures of the programmes the subject meets in.
struct SubjectDay: Equatable, Sendable {
    var date: String
    var names: [String]
}

/// What the subject week reads (Android `SchedulingApi` 019 methods). The server decides access:
/// a refused or unknown subject fails, and the page says so instead of showing an empty week.
protocol SubjectWeekReading: Sendable {
    func subjectSessions(_ subject: WeekSubject, from: String, to: String) async throws -> [SubjectSession]
    /// The signed-in teacher's own week, cover sessions included: `/sessions` is the office's (019 FR-010).
    func mySessions(from: String, to: String) async throws -> [SubjectSession]
    func subjectDays(_ subject: WeekSubject, from: String, to: String) async throws -> [SubjectDay]
    func projection(timetableId: String, subject: WeekSubject, from: String, to: String) async throws -> [SubjectSession]
    func openDrafts() async throws -> [Sched.Timetable]
    func myGroupIds() async throws -> Set<String>
    func heading(_ subject: WeekSubject, today: LocalDate) async throws -> SubjectHeading?
}

enum SubjectWeekLogic {
    /// Sessions meeting at the same time as another of the same day, neither cancelled. Times are `HH:mm`.
    static func overlapping(_ sessions: [FamilySession]) -> Set<String> {
        let live = sessions.filter { $0.status != "cancelled" }
        var ids = Set<String>()
        for (i, a) in live.enumerated() {
            for (j, b) in live.enumerated() where i != j && a.date == b.date && b.start < a.end && a.start < b.end {
                ids.insert(a.id)
            }
        }
        return ids
    }

    /// The other subjects a week links to, in the order met: groups (a teacher's own only), then, for the office,
    /// teachers and rooms.
    static func links(_ sessions: [SubjectSession], groups: Set<String>?, office: Bool, except subject: WeekSubject) -> [(WeekSubject, String)] {
        var seen = Set<WeekSubject>([subject])
        var out: [(WeekSubject, String)] = []
        func add(_ kind: SubjectKind, _ ref: Sched.Ref?) {
            guard let ref else { return }
            let target = WeekSubject(kind: kind, id: ref.id)
            if seen.insert(target).inserted { out.append((target, ref.name)) }
        }
        for s in sessions where groups?.contains(s.group.id) ?? true { add(.group, s.group) }
        if office {
            for s in sessions { add(.teacher, s.teacher) }
            for s in sessions { add(.room, s.room) }
        }
        return out
    }
}

/// Port of Android `SubjectWeekViewModel`.
@Observable @MainActor
final class SubjectWeekModel: Failing {
    enum Answer: Equatable { case waiting, received, unavailable }

    let subject: WeekSubject
    let office: Bool
    let today: LocalDate
    let weekendDays: [Int]
    var loading = false
    var failure: APIError?
    private(set) var offset = 0
    private(set) var draftId: String?
    private(set) var sessions: [SubjectSession] = []
    private(set) var exceptions: [SubjectDay] = []
    private(set) var drafts: [Sched.Timetable] = []
    private(set) var linkableGroups: Set<String>?
    private(set) var heading: SubjectHeading?
    private(set) var answer = Answer.waiting

    @ObservationIgnored private let anchor: LocalDate
    /// The day a link asked for (the teacher home's day buttons): the table opens on it.
    let focus: LocalDate?
    @ObservationIgnored private let service: any SubjectWeekReading

    init(service: any SubjectWeekReading, subject: WeekSubject, office: Bool, today: LocalDate, week: LocalDate? = nil, weekendDays: [Int]) {
        self.service = service
        self.subject = subject
        self.office = office
        self.today = today
        self.anchor = week ?? today
        self.focus = week
        self.weekendDays = weekendDays
    }

    var days: [LocalDate] { FamilyWeekLogic.days(today: anchor, weekendDays: weekendDays, offset: offset) }
    var draft: Sched.Timetable? { drafts.first { $0.id == draftId } }
    var links: [(WeekSubject, String)] {
        SubjectWeekLogic.links(sessions, groups: office ? nil : linkableGroups, office: office, except: subject)
    }

    func previous() { offset -= 1 }
    func next() { offset += 1 }
    func current() { offset = 0 }

    /// The timetable in force (nil) or an open draft; a draft that starts after the week shown opens on its first week.
    func show(draft id: String?) {
        if let id, let start = drafts.first(where: { $0.id == id }).flatMap({ LocalDate(iso: $0.effectiveFrom) }) {
            while let last = days.last, start > last { offset += 1 }
        }
        draftId = id
    }

    /// Reads what the header, links and switch need once. Failures only leave them out.
    func loadContext() async {
        heading = try? await service.heading(subject, today: today)
        if office {
            drafts = (try? await service.openDrafts()) ?? []
        } else {
            linkableGroups = (try? await service.myGroupIds()) ?? []
        }
    }

    func load() async {
        guard let window = FamilyWeekLogic.window(of: days) else { return }
        answer = .waiting
        let subject = subject
        let draftId = draftId
        let service = service
        let office = office
        let ok = await attempt {
            async let rows = Self.rows(service, subject, office, draftId, window.from, window.to)
            async let days = service.subjectDays(subject, from: window.from, to: window.to)
            sessions = (try await rows).sorted { ($0.week.date, $0.week.start) < ($1.week.date, $1.week.start) }
            exceptions = try await days
        }
        if !ok {
            sessions = []
            exceptions = []
        }
        answer = ok ? .received : .unavailable
    }

    private nonisolated static func rows(
        _ service: any SubjectWeekReading, _ subject: WeekSubject, _ office: Bool, _ draftId: String?, _ from: String, _ to: String
    ) async throws -> [SubjectSession] {
        if let draftId { return try await service.projection(timetableId: draftId, subject: subject, from: from, to: to) }
        // Only their own: the calendar read beside this one refuses a colleague's id.
        if !office, subject.kind == .teacher { return try await service.mySessions(from: from, to: to) }
        return try await service.subjectSessions(subject, from: from, to: to)
    }
}
