import Foundation
import Observation

// The state of each family screen (feature 017 US2). Each model reads through `FamilyReading` and keeps
// what the school answered; loading, nothing to show and unavailable are three different states (015 FR-033).

/// Result of one read, so independent reads can run side by side.
@MainActor private func capture<T: Sendable>(_ read: () async throws(APIError) -> T) async -> Result<T, APIError> {
    do throws(APIError) { return .success(try await read()) } catch { return .failure(error) }
}

/// What the family pages remember while the app runs: the child a guardian chose and the school's rest days.
@MainActor
final class FamilyMemory {
    static let shared = FamilyMemory()
    private var chosen: [String: String] = [:]
    private var weekend: [String: [Int]] = [:]

    func chosen(in membershipId: String) -> String? { chosen[membershipId] }
    func choose(_ studentId: String, in membershipId: String) { chosen[membershipId] = studentId }
    func weekendDays(in membershipId: String) -> [Int]? { weekend[membershipId] }
    func keep(weekendDays: [Int], in membershipId: String) { weekend[membershipId] = weekendDays }
}

/// Whom a family page is about: the guardian's selected child, or the student themself.
@Observable @MainActor
final class FamilySubjectModel {
    private(set) var children: [FamilyChild] = []
    private(set) var subject: FamilySubject?
    private(set) var failure: APIError?
    /// True once the school has answered (or refused), so "no children" is never said while loading.
    private(set) var settled = false

    let isGuardian: Bool
    private let reader: any FamilyReading
    private let membershipId: String
    private let routeChild: String?
    private let memory: FamilyMemory
    private let onFailure: @MainActor (APIError) -> Void

    init(
        reader: any FamilyReading, membershipId: String, isGuardian: Bool, routeChild: String?,
        memory: FamilyMemory = .shared, onFailure: @escaping @MainActor (APIError) -> Void = { _ in }
    ) {
        self.reader = reader
        self.membershipId = membershipId
        self.isGuardian = isGuardian
        self.routeChild = routeChild
        self.memory = memory
        self.onFailure = onFailure
    }

    func load() async {
        failure = nil
        do throws(APIError) {
            if isGuardian {
                children = try await reader.children()
                let chosen = FamilyChildChoice.resolve(
                    children: children, route: routeChild, remembered: memory.chosen(in: membershipId)
                )
                subject = chosen.map { FamilySubject(id: $0.id, name: $0.trimmedName, isOwn: false) }
                // A child opened from search or a link is the selected one everywhere (012 FR-023).
                if let chosen { memory.choose(chosen.id, in: membershipId) }
            } else {
                let own = try await reader.ownProfile()
                subject = FamilySubject(id: own.studentId, name: own.displayName, isOwn: true)
            }
        } catch {
            guard !Task.isCancelled else { return }
            failure = error
            onFailure(error)
        }
        settled = !Task.isCancelled
    }

    /// Follows a child chosen on Home or another family tab since this page loaded (012 FR-023).
    func followChoice() {
        guard isGuardian, let chosen = memory.chosen(in: membershipId), chosen != subject?.id else { return }
        select(chosen)
    }

    /// The guardian picks another listed child; only a listed child can be picked.
    func select(_ id: String) {
        guard let child = children.first(where: { $0.id == id }) else { return }
        memory.choose(child.id, in: membershipId)
        subject = FamilySubject(id: child.id, name: child.trimmedName, isOwn: false)
    }
}

/// The child's attendance page: today, the week so far and the released history.
@Observable @MainActor
final class FamilyAttendanceModel {
    let subject: FamilySubject
    let today: LocalDate
    private(set) var attendance: FamilyAttendance?
    private(set) var sessions: [FamilySession]?
    private(set) var failure: APIError?
    private(set) var sessionsFailed = false
    private(set) var weekendDays: [Int] = []

    private let reader: any FamilyReading
    private let membershipId: String
    private let memory: FamilyMemory
    private let onFailure: @MainActor (APIError) -> Void

    private var weekendKnown = false

    /// `weekendDays` are the school's rest days from the verified context; nil asks the school.
    init(
        subject: FamilySubject, reader: any FamilyReading, membershipId: String, today: LocalDate,
        weekendDays: [Int]? = nil, memory: FamilyMemory = .shared,
        onFailure: @escaping @MainActor (APIError) -> Void = { _ in }
    ) {
        self.subject = subject
        self.reader = reader
        self.membershipId = membershipId
        self.today = today
        self.memory = memory
        self.onFailure = onFailure
        if let weekendDays {
            self.weekendDays = weekendDays
            weekendKnown = true
        }
    }

    var week: [LocalDate] { SchoolWeek.days(anchor: today, weekendDays: weekendDays) }

    var entries: [FamilyDayEntry] { FamilyAttendanceLogic.historyOrder(attendance?.entries ?? []) }

    private var entriesByDay: [LocalDate: [FamilyDayEntry]] { FamilyAttendanceLogic.byDay(attendance?.entries ?? []) }

    var todayEntries: [FamilyDayEntry] { entriesByDay[today] ?? [] }

    var todaySessions: [FamilySession]? {
        let day = FamilyWeekLogic.iso(today)
        return sessions?.filter { $0.date == day }
    }

    var todayStatus: FamilyTodayStatus {
        if attendance == nil, failure == nil { return .loading }
        return .of(todayEntries: todayEntries, todaySessions: todaySessions, unavailable: failure != nil || sessionsFailed)
    }

    /// The strip's days: school days, plus a weekend day with a class or a released mark.
    var stripDays: [LocalDate] {
        let classes = (sessions ?? []).filter { $0.status != "cancelled" }.compactMap { LocalDate(iso: $0.date) }
        let marked = Array(entriesByDay.keys)
        return FamilyAttendanceLogic.stripDays(week: week, weekendDays: weekendDays, active: Set(classes + marked))
    }

    /// Days with a class that is not cancelled, so a day of the strip can say "no class" instead of "not yet".
    var classDays: Set<LocalDate> {
        Set((sessions ?? []).filter { $0.status != "cancelled" }.compactMap { LocalDate(iso: $0.date) })
    }

    func marks(on day: LocalDate) -> MbAttendanceMark? { FamilyAttendanceLogic.dayMark(entriesByDay[day] ?? []) }

    func load() async {
        if !weekendKnown {
            if let known = memory.weekendDays(in: membershipId) {
                weekendDays = known
            } else if case .success(let days) = await capture({ () async throws(APIError) in try await reader.weekendDays() }) {
                weekendDays = days
                memory.keep(weekendDays: days, in: membershipId)
            }
        }
        let studentId = subject.id
        let ownRecord = subject.isOwn
        let window = FamilyWeekLogic.window(of: week)
        async let history = capture { () async throws(APIError) in
            try await reader.attendance(studentId: ownRecord ? nil : studentId)
        }
        async let classes = capture { () async throws(APIError) in
            guard let window else { return [FamilySession]() }
            return try await reader.sessions(studentId: studentId, from: window.from, to: window.to)
        }
        let (read, taught) = await (history, classes)
        guard !Task.isCancelled else { return }
        switch read {
        case .success(let value):
            attendance = value
            failure = nil
        case .failure(let error):
            failure = error
            onFailure(error)
        }
        switch taught {
        case .success(let value):
            sessions = value
            sessionsFailed = false
        case .failure:
            sessionsFailed = true
        }
    }
}

/// The child's week: seven days on a time axis, with previous, next and current week.
@Observable @MainActor
final class FamilyWeekModel {
    enum Answer: Equatable { case waiting, received, unavailable }

    let subject: FamilySubject
    let today: LocalDate
    /// A day typed in Spotlight (044 FR-013): its week is shown and the table opens on it.
    let focus: LocalDate?
    private(set) var offset = 0
    private(set) var sessions: [FamilySession] = []
    private(set) var answer = Answer.waiting
    private(set) var failure: APIError?
    private(set) var weekendDays: [Int] = []

    private let reader: any FamilyReading
    private let membershipId: String
    private let memory: FamilyMemory
    private let onFailure: @MainActor (APIError) -> Void
    private var weekendKnown = false

    /// `weekendDays` are the school's rest days from the verified context; nil asks the school.
    init(
        subject: FamilySubject, reader: any FamilyReading, membershipId: String, today: LocalDate,
        focus: LocalDate? = nil, weekendDays: [Int]? = nil, memory: FamilyMemory = .shared,
        onFailure: @escaping @MainActor (APIError) -> Void = { _ in }
    ) {
        self.subject = subject
        self.reader = reader
        self.membershipId = membershipId
        self.today = today
        self.focus = focus
        self.memory = memory
        self.onFailure = onFailure
        if let weekendDays {
            self.weekendDays = weekendDays
            weekendKnown = true
        } else if let known = memory.weekendDays(in: membershipId) {
            self.weekendDays = known
            weekendKnown = true
        }
    }

    var days: [LocalDate] { FamilyWeekLogic.days(today: focus ?? today, weekendDays: weekendDays, offset: offset) }

    func previous() { move(to: offset - 1) }
    func next() { move(to: offset + 1) }
    func current() { move(to: 0) }

    private func move(to week: Int) {
        guard week != offset else { return }
        offset = week
        sessions = []
        answer = .waiting
        failure = nil
    }

    func load() async {
        if !weekendKnown, case .success(let rest) = await capture({ () async throws(APIError) in try await reader.weekendDays() }) {
            weekendDays = rest
            weekendKnown = true
            memory.keep(weekendDays: rest, in: membershipId)
        }
        let shown = offset
        guard let window = FamilyWeekLogic.window(of: days) else { return }
        let read = await capture { () async throws(APIError) in
            try await reader.sessions(studentId: subject.id, from: window.from, to: window.to)
        }
        guard !Task.isCancelled, shown == offset else { return }
        switch read {
        case .success(let value):
            sessions = value
            answer = .received
            failure = nil
        case .failure(let error):
            failure = error
            if sessions.isEmpty { answer = .unavailable }
            onFailure(error)
        }
    }
}

/// A child's profile, or the student's own.
@Observable @MainActor
final class FamilyProfileModel {
    private(set) var profile: FamilyProfile?
    private(set) var failure: APIError?

    private let reader: any FamilyReading
    /// Nil reads the signed-in student's own record.
    private let studentId: String?
    private let onFailure: @MainActor (APIError) -> Void

    init(reader: any FamilyReading, studentId: String?, onFailure: @escaping @MainActor (APIError) -> Void = { _ in }) {
        self.reader = reader
        self.studentId = studentId
        self.onFailure = onFailure
    }

    func load() async {
        failure = nil
        do throws(APIError) {
            if let studentId {
                profile = try await reader.childProfile(studentId: studentId)
            } else {
                profile = try await reader.ownProfile()
            }
        } catch {
            guard !Task.isCancelled else { return }
            failure = error
            onFailure(error)
        }
    }
}

/// The guardian's children, for the records list.
@Observable @MainActor
final class FamilyChildrenModel {
    private(set) var children: [FamilyChild]?
    private(set) var failure: APIError?

    private let reader: any FamilyReading
    private let onFailure: @MainActor (APIError) -> Void

    init(reader: any FamilyReading, onFailure: @escaping @MainActor (APIError) -> Void = { _ in }) {
        self.reader = reader
        self.onFailure = onFailure
    }

    func load() async {
        failure = nil
        do throws(APIError) {
            children = try await reader.children()
        } catch {
            guard !Task.isCancelled else { return }
            failure = error
            onFailure(error)
        }
    }
}
