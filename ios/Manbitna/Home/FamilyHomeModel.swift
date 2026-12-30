import Foundation
import Inbox005
import Observation

// The family home's data and rules (feature 017 T087, parity P10; port of Android
// `home/family/FamilyHomeScreens.kt`, `FamilyWeek.kt` and `FamilyAttendanceTile.kt`). Every read goes through the
// school, which decides from the verified relationship; nothing here shows more than the school sent (015 FR-002).

/// The latest notice on a family home (005), reduced to what the card shows.
struct FamilyHomeNotice: Equatable, Sendable {
    var id: String
    var title: String?
    var summary: String
    var published: Date?
    var unread: Bool
}

/// The latest received notice for the selected child, or for the student themself.
protocol FamilyNoticeReading: Sendable {
    func latestNotice(childId: String?) async throws(APIError) -> FamilyHomeNotice?
    /// The children, or the learner's own record, the school takes a private question about.
    func askable() async throws(APIError) -> Set<String>
}

struct LiveFamilyNoticeReader: FamilyNoticeReading {
    let api: API
    let membershipId: String

    func latestNotice(childId: String?) async throws(APIError) -> FamilyHomeNotice? {
        try await list(childId: childId, view: "received").first
    }

    /// The newest announcements the person has not opened.
    func unread(limit: Int) async throws(APIError) -> [FamilyHomeNotice] {
        Array(try await list(childId: nil, view: "unread").prefix(limit))
    }

    func askable() async throws(APIError) -> Set<String> {
        let page = try await API.run {
            try await api.inbox.listInboxThreads(path: .init(membershipId: membershipId), query: .init(view: .mine)).ok.body.json
        }
        return Set((page.questionChildren ?? []).map(\.id))
    }

    private func list(childId: String?, view: String) async throws(APIError) -> [FamilyHomeNotice] {
        let page = try await API.run {
            try await api.inbox.listInboxNotices(
                path: .init(membershipId: membershipId),
                query: .init(cursor: nil, childId: childId, view: .init(rawValue: view))
            ).ok.body.json
        }
        return page.items.map {
            FamilyHomeNotice(id: $0.id, title: $0.title, summary: $0.summary, published: $0.publishedAt, unread: $0.state.rawValue == "not_opened")
        }
    }
}

enum FamilyHomeLogic {
    /// Before noon in the school's zone the greeting is the morning one (Android `data.now.hour < 12`).
    static func isMorning(now: Date, zone: String?) -> Bool {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone.flatMap(TimeZone.init(identifier:)) ?? .current
        return calendar.component(.hour, from: now) < 12
    }

    /// The first day after `today` that has a class which is not cancelled, with that day's classes by time.
    /// A session without a readable date is left out rather than guessed.
    static func nextSessions(_ sessions: [FamilySession], after today: LocalDate) -> (day: LocalDate, sessions: [FamilySession])? {
        let upcoming = sessions.compactMap { session -> (LocalDate, FamilySession)? in
            guard session.status != "cancelled", let day = LocalDate(iso: session.date), day > today else { return nil }
            return (day, session)
        }
        guard let first = upcoming.map(\.0).min() else { return nil }
        let day = upcoming.filter { $0.0 == first }.map(\.1).sorted { ($0.start, $0.end, $0.id) < ($1.start, $1.end, $1.id) }
        return (first, day)
    }

    /// The window of the child's classes the home reads: the week so far, today and the coming days. The
    /// school's windows are half-open, so the end is the day after the last day wanted.
    static func sessionsWindow(week: [LocalDate], today: LocalDate) -> (from: String, to: String)? {
        guard let first = week.first else { return nil }
        return (FamilyWeekLogic.iso(first), FamilyWeekLogic.iso(SchoolWeek.adding(8, to: today)))
    }
}

/// Result of one read, so independent reads run side by side.
@MainActor private func capture<T: Sendable>(_ read: () async throws(APIError) -> T) async -> Result<T, APIError> {
    do throws(APIError) { return .success(try await read()) } catch { return .failure(error) }
}

/// A guardian's or student's home: who is signed in, today's mark of the selected child, the week, the latest
/// notice and the next classes.
@Observable @MainActor
final class FamilyHomeModel {
    let isGuardian: Bool
    let today: LocalDate
    private(set) var children: [FamilyChild] = []
    private(set) var subject: FamilySubject?
    private(set) var weekendDays: [Int]
    private(set) var attendance: FamilyAttendance?
    private(set) var sessions: [FamilySession]?
    private(set) var notice: FamilyHomeNotice?
    /// nil until the school answers: then writing stays offered, and its page says when it is not possible.
    private var askable: Set<String>?
    private(set) var attendanceFailed = false
    private(set) var sessionsFailed = false
    private(set) var failure: APIError?
    /// True once the school has answered (or refused) about the children, so "no children" is never said while loading.
    private(set) var settled = false

    private let reader: any FamilyReading
    private let notices: any FamilyNoticeReading
    private let membershipId: String
    private let ownName: String
    private let memory: FamilyMemory
    private var weekendKnown: Bool
    private let onFailure: @MainActor (APIError) -> Void

    /// `weekendDays` are the school's rest days from the verified context; nil asks the school.
    init(
        reader: any FamilyReading, notices: any FamilyNoticeReading, membershipId: String, isGuardian: Bool,
        ownName: String, today: LocalDate, weekendDays: [Int]? = nil, memory: FamilyMemory = .shared,
        onFailure: @escaping @MainActor (APIError) -> Void = { _ in }
    ) {
        self.reader = reader
        self.notices = notices
        self.membershipId = membershipId
        self.isGuardian = isGuardian
        self.ownName = ownName
        self.today = today
        self.memory = memory
        self.onFailure = onFailure
        self.weekendDays = weekendDays ?? memory.weekendDays(in: membershipId) ?? []
        weekendKnown = weekendDays != nil || memory.weekendDays(in: membershipId) != nil
        if !isGuardian { subject = FamilySubject(id: Self.ownRecord, name: ownName, isOwn: true) }
    }

    /// Marks the student's own record, which has no identifier until the school answers.
    static let ownRecord = "me"

    // MARK: Derived

    /// The pupil whose progress the home opens (029 FR-031). A learner's own id comes with their attendance: without
    /// it there is no tile, and the profile leads there.
    var progressId: String? { isGuardian ? subject?.id : attendance?.studentId }

    /// Whether the school takes a question about this child, or from this learner.
    var mayAsk: Bool {
        guard let askable else { return true }
        return isGuardian ? subject.map { askable.contains($0.id) } ?? false : !askable.isEmpty
    }

    var week: [LocalDate] { SchoolWeek.days(anchor: today, weekendDays: weekendDays) }

    private var entriesByDay: [LocalDate: [FamilyDayEntry]] { FamilyAttendanceLogic.byDay(attendance?.entries ?? []) }

    var todayEntries: [FamilyDayEntry] { entriesByDay[today] ?? [] }

    var todaySessions: [FamilySession]? {
        let day = FamilyWeekLogic.iso(today)
        return sessions?.filter { $0.date == day }
    }

    var unavailable: Bool { attendanceFailed || sessionsFailed }

    var todayStatus: FamilyTodayStatus {
        if attendance == nil, !attendanceFailed { return .loading }
        return .of(todayEntries: todayEntries, todaySessions: todaySessions, unavailable: unavailable)
    }

    /// Every school day, plus a weekend day with a class or a released mark.
    var stripDays: [LocalDate] {
        let classes = (sessions ?? []).filter { $0.status != "cancelled" }.compactMap { LocalDate(iso: $0.date) }
        return FamilyAttendanceLogic.stripDays(week: week, weekendDays: weekendDays, active: Set(classes + Array(entriesByDay.keys)))
    }

    /// Days with a class that is not cancelled, so a day of the strip can say "no class" instead of "not yet".
    var classDays: Set<LocalDate> {
        Set((sessions ?? []).filter { $0.status != "cancelled" }.compactMap { LocalDate(iso: $0.date) })
    }

    var next: (day: LocalDate, sessions: [FamilySession])? { FamilyHomeLogic.nextSessions(sessions ?? [], after: today) }

    func mark(on day: LocalDate) -> MbAttendanceMark? { FamilyAttendanceLogic.dayMark(entriesByDay[day] ?? []) }

    // MARK: Reads

    /// Who the home is about, then everything about them.
    func reload() async {
        await load()
        await loadSubject()
    }

    /// The school's rest days when the verified copy lacks them, and the guardian's children.
    func load() async {
        failure = nil
        if case .success(let known) = await capture({ () async throws(APIError) in try await notices.askable() }) { askable = known }
        if !weekendKnown, case .success(let days) = await capture({ () async throws(APIError) in try await reader.weekendDays() }) {
            weekendDays = days
            weekendKnown = true
            memory.keep(weekendDays: days, in: membershipId)
        }
        guard isGuardian else {
            settled = true
            return
        }
        do throws(APIError) {
            children = try await reader.children()
            let chosen = FamilyChildChoice.resolve(children: children, route: nil, remembered: memory.chosen(in: membershipId))
            if subject?.id != chosen?.id {
                subject = chosen.map { FamilySubject(id: $0.id, name: $0.trimmedName, isOwn: false) }
                clearChildData()
            }
        } catch {
            guard !Task.isCancelled else { return }
            failure = error
            onFailure(error)
        }
        settled = !Task.isCancelled
    }

    /// Follows a child chosen on «الحضور» or «الأسبوع» since this page loaded (012 FR-023: one selected child).
    func followChoice() async {
        guard let chosen = memory.chosen(in: membershipId), chosen != subject?.id, children.contains(where: { $0.id == chosen }) else { return }
        select(chosen)
        await loadSubject()
    }

    /// The guardian picks another listed child; only a listed child can be picked.
    func select(_ id: String) {
        guard let child = children.first(where: { $0.id == id }), child.id != subject?.id else { return }
        memory.choose(child.id, in: membershipId)
        subject = FamilySubject(id: child.id, name: child.trimmedName, isOwn: false)
        clearChildData()
    }

    private func clearChildData() {
        attendance = nil
        sessions = nil
        notice = nil
        attendanceFailed = false
        sessionsFailed = false
    }

    /// The selected child's attendance, classes and latest notice. The notice card is optional: its
    /// absence is not a failure of the child's day.
    func loadSubject() async {
        guard let shown = subject else { return }
        let ownRecord = shown.isOwn
        let studentId = shown.id
        let window = FamilyHomeLogic.sessionsWindow(week: week, today: today)
        async let attendanceRead = capture { () async throws(APIError) in
            try await reader.attendance(studentId: ownRecord ? nil : studentId)
        }
        async let noticeRead = capture { () async throws(APIError) in
            try await notices.latestNotice(childId: ownRecord ? nil : studentId)
        }
        let attended = await attendanceRead
        var classesOf: String? = ownRecord ? nil : studentId
        if case .success(let read) = attended, ownRecord { classesOf = read.studentId }
        var taught: Result<[FamilySession], APIError>?
        if let classesOf, let window {
            taught = await capture { () async throws(APIError) in
                try await reader.sessions(studentId: classesOf, from: window.from, to: window.to)
            }
        }
        let latest = await noticeRead
        guard !Task.isCancelled, subject?.id == shown.id else { return }
        switch attended {
        case .success(let value):
            attendance = value
            attendanceFailed = false
        case .failure(let error):
            attendanceFailed = true
            onFailure(error)
        }
        switch taught {
        case .success(let value):
            sessions = value
            sessionsFailed = false
        case .failure:
            sessionsFailed = true
        case nil:
            break
        }
        if case .success(let value) = latest { notice = value }
    }
}
