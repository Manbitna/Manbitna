import Foundation

// The family screens' data and the rules over it (feature 017 US2, parity P24, P25, P41; port of Android
// `family/ChildProfileScreen.kt`, `family/FamilyAttendanceScreens.kt`, `home/family/FamilyWeek.kt` and
// `schedule/WeekTimetable.kt`). Plain values and pure functions, so they are tested without a network
// and without drawing anything. Nothing here widens what the school returned: every read is checked
// again by the school (015 FR-002, FR-011).

// MARK: - People

/// A child the signed-in guardian is verifiably linked to (001 `ChildSummary`), exactly as the school listed
/// them. The name is kept whole: «عبد الرحمن» and «عبد الله» share a first word (015 FR-035).
struct FamilyChild: Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var isPayer: Bool
    /// The student's status as the school sent it (`enrolled`, `withdrawn`, ...).
    var status: String?

    /// A withdrawn or graduated child: history only.
    var archived: Bool { FamilyStatus.isArchived(status) }

    var trimmedName: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    var statusKey: String { FamilyStatus.key(status, female: false) }
}

enum FamilyStatus {
    static func isArchived(_ status: String?) -> Bool { status == "withdrawn" || status == "graduated" }

    /// The Fluent id of a status chip: gendered in Arabic (002 FR-002); an archived child reads "not enrolled".
    static func key(_ status: String?, female: Bool) -> String {
        if isArchived(status) { return "family-not-enrolled" }
        if status == "applicant" { return "student-status-applicant" }
        return female ? "student-status-enrolled-female" : "student-status-enrolled-male"
    }
}

/// Whom a family page is about: one of the guardian's children, or the student themself.
struct FamilySubject: Equatable, Sendable {
    var id: String
    var name: String
    var isOwn: Bool
}

/// Which child a guardian's page shows (015 FR-035: the selected child stays the same from page to page).
enum FamilyChildChoice {
    /// A child named by the route wins when it is not just the default (the first child, which is what
    /// the tab bar passes); otherwise the child the guardian last chose; otherwise the route's child; otherwise
    /// the first. Only children the school listed can be chosen: a stale or foreign identifier never is.
    static func resolve(children: [FamilyChild], route: String?, remembered: String?) -> FamilyChild? {
        func listed(_ id: String?) -> FamilyChild? { id.flatMap { id in children.first { $0.id == id } } }
        let first = children.first
        if let routed = listed(route), routed.id != first?.id { return routed }
        return listed(remembered) ?? listed(route) ?? first
    }
}

// MARK: - Profile

struct FamilyGroupMembership: Equatable, Sendable {
    var groupLabel: String
    var programmeName: String
    var startsOn: String
    /// Exclusive; nil while the membership is open.
    var endsOn: String?
}

/// What a linked guardian, or the student's own account, may see (002 `ChildProfile`). Never another
/// guardian, a contact number or a link flag.
struct FamilyProfile: Equatable, Sendable {
    var studentId: String
    var nameAr: String?
    var nameLatin: String?
    var schoolNumber: String
    var dateOfBirth: String?
    var sex: String?
    var status: String
    var relationship: String?
    var groups: [FamilyGroupMembership]
    var photo: String? = nil

    /// The Arabic name when there is one, else the Latin name.
    var displayName: String {
        if let ar = nameAr?.trimmingCharacters(in: .whitespacesAndNewlines), !ar.isEmpty { return ar }
        return nameLatin?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    }

    var archived: Bool { FamilyStatus.isArchived(status) }

    private var female: Bool { sex == "female" }

    var statusKey: String { FamilyStatus.key(status, female: female) }

    var relationshipKey: String? {
        switch relationship {
        case "mother": "relationship-mother"
        case "father": "relationship-father"
        case "grandmother": "relationship-grandmother"
        case "grandfather": "relationship-grandfather"
        case "aunt": "relationship-aunt"
        case "uncle": "relationship-uncle"
        case "sibling": "relationship-sibling"
        case "legal_guardian": "relationship-legal-guardian"
        case "other": "relationship-other"
        case "self": female ? "relationship-self-female" : "relationship-self-male"
        default: nil
        }
    }

    var sexKey: String? {
        switch sex {
        case "male": "sex-male"
        case "female": "sex-female"
        default: nil
        }
    }
}

// MARK: - Attendance

/// One released attendance entry (004 `FamilyEntry`).
struct FamilyDayEntry: Equatable, Sendable {
    var date: String
    var group: String
    var start: String?
    var end: String?
    var mark: MbAttendanceMark
    var corrected: Bool
}

/// A child's released attendance with the words the school uses for the marks.
struct FamilyAttendance: Equatable, Sendable {
    var studentId: String
    var studentName: String
    /// The school's own wording per mark, in the request language; empty strings fall back to the catalog.
    var labels: [MbAttendanceMark: String]
    var entries: [FamilyDayEntry]

    /// The school's words for the marks; the catalog's where the school sent none.
    func words(fallback: MbAttendanceWords) -> MbAttendanceWords {
        func pick(_ mark: MbAttendanceMark) -> String {
            let word = labels[mark]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            return word.isEmpty ? fallback.label(of: mark) : word
        }
        return MbAttendanceWords(
            present: pick(.present), absent: pick(.absent), late: pick(.late), excused: pick(.excused),
            unmarked: fallback.unmarked
        )
    }

    /// The words of the narrow week-strip cells. Where the school kept the catalog's full word (its unrenamed
    /// default, `full`), the cell shows the catalog's short word as Android's strip does ("بعذر", not
    /// "غائب بعذر" cut to "غائب ب…"); a word the school renamed is kept (004 FR-013).
    func stripWords(fallback: MbAttendanceWords, full: MbAttendanceWords) -> MbAttendanceWords {
        let school = words(fallback: fallback)
        func pick(_ mark: MbAttendanceMark) -> String {
            let word = school.label(of: mark)
            return word == full.label(of: mark) ? fallback.label(of: mark) : word
        }
        return MbAttendanceWords(
            present: pick(.present), absent: pick(.absent), late: pick(.late), excused: pick(.excused),
            unmarked: fallback.unmarked
        )
    }
}

extension MbAttendanceWords {
    /// The catalog's full words (`mark-excused`, not `mark-excused-short`): what the school sends while it has
    /// not renamed a mark.
    static func full(_ l10n: L10n) -> MbAttendanceWords {
        MbAttendanceWords(
            present: l10n.t("mark-present"), absent: l10n.t("mark-absent"), late: l10n.t("mark-late"),
            excused: l10n.t("mark-excused"), unmarked: l10n.t("mark-unmarked")
        )
    }
}

enum FamilyAttendanceLogic {
    /// Released entries, newest first: the day, then the later session first.
    static func historyOrder(_ entries: [FamilyDayEntry]) -> [FamilyDayEntry] {
        entries.sorted { a, b in
            a.date != b.date ? a.date > b.date : (a.start ?? "") > (b.start ?? "")
        }
    }

    /// One mark for a school day from its released entries: absent, then late, then excused, then present.
    /// Nil when nothing is released for that day, which means "not published", never absent.
    static func dayMark(_ entries: [FamilyDayEntry]) -> MbAttendanceMark? {
        let marks = Set(entries.map(\.mark))
        return [MbAttendanceMark.absent, .late, .excused, .present].first { marks.contains($0) }
    }

    static func byDay(_ entries: [FamilyDayEntry]) -> [LocalDate: [FamilyDayEntry]] {
        Dictionary(grouping: entries.compactMap { entry in LocalDate(iso: entry.date).map { ($0, entry) } }, by: \.0)
            .mapValues { $0.map(\.1) }
    }

    /// The released entry for the day's first session, where the child arrived (015 FR-023).
    static func arrival(_ entries: [FamilyDayEntry]) -> FamilyDayEntry? {
        entries.min { ($0.start ?? "99:99") < ($1.start ?? "99:99") }
    }

    /// "Session X · 08:00"; without a start time just "Session X", never a dangling separator and an empty
    /// isolate (017 FR-040).
    static func arrivalLine(_ entry: FamilyDayEntry, l10n: L10n, digits: SchoolDigits) -> String {
        guard let start = entry.start, !start.isEmpty else { return l10n.t("family-today-group", entry.group) }
        return l10n.t("family-today-detail", entry.group, isolate(digits.format(start)))
    }

    /// The days the week strip shows: every school day, plus a weekend day only when the child has a class or
    /// a released mark that day (a weekend programme), so it is never silently left out.
    static func stripDays(week: [LocalDate], weekendDays: [Int], active: Set<LocalDate>) -> [LocalDate] {
        week.filter { !weekendDays.contains(SchoolWeek.isoWeekday($0)) || active.contains($0) }
    }
}

/// What "today" means for a child's attendance (015 FR-004).
enum FamilyTodayStatus: Equatable, Sendable {
    /// Today's classes have not been read yet; nothing may be said about marks.
    case loading
    /// A released mark exists.
    case marked
    /// A class is scheduled today but no mark is released yet. Never read as absent or present.
    case notPublished
    /// No class is scheduled today: a closure, a rest day, a cancelled class. Nothing is missing.
    case noClass
    /// The day could not be read, and it cannot be said whether anything was scheduled.
    case unavailable

    /// A released mark always wins; a day known to have no non-cancelled class is `noClass` even when attendance
    /// could not be read; otherwise a failed read is `unavailable`, an unread day is `loading`, and a scheduled
    /// class with nothing released is `notPublished`.
    static func of(todayEntries: [FamilyDayEntry], todaySessions: [FamilySession]?, unavailable: Bool) -> Self {
        if !todayEntries.isEmpty { return .marked }
        if let todaySessions, todaySessions.allSatisfy({ $0.status == "cancelled" }) { return .noClass }
        if unavailable { return .unavailable }
        if todaySessions == nil { return .loading }
        return .notPublished
    }
}

// MARK: - Week

struct FamilySessionChange: Equatable, Sendable {
    /// `room`, `time` or `teacher`.
    var field: String
    var usualRoom: String?
    var usualStart: String?
    var usualEnd: String?
    var usualTeacher: String?
}

/// A published class of a child (003 `SessionView`), reduced to what the week shows.
struct FamilySession: Identifiable, Equatable, Sendable {
    var id: String
    var group: String
    var date: String
    var start: String
    var end: String
    /// `scheduled`, `changed`, `cancelled` or `taught`.
    var status: String
    var cancelNote: String?
    var room: String?
    var teacher: String?
    var extra: Bool
    var changes: [FamilySessionChange]
    /// The teacher shown is a substitute (004 cover; 019 shows the cover word).
    var cover = false
    /// The teacher shown has left the school (003 FR-027).
    var teacherLeft = false
    /// 039 R13: the type and the note of an extra session.
    var extraSession: ExtraMark? = nil
    /// 066 FR-032c: the day a moved lesson was on.
    var movedFrom: String? = nil
}

enum FamilyWeekLogic {
    /// The seven days of the school week that holds `today`, moved by `offset` weeks, weekend days included.
    static func days(today: LocalDate, weekendDays: [Int], offset: Int) -> [LocalDate] {
        SchoolWeek.days(anchor: SchoolWeek.adding(7 * offset, to: today), weekendDays: weekendDays)
    }

    /// The window the school is asked for: its windows are half-open, so the day after the last day closes it.
    static func window(of days: [LocalDate]) -> (from: String, to: String)? {
        guard let first = days.first, let last = days.last else { return nil }
        return (iso(first), iso(SchoolWeek.adding(1, to: last)))
    }

    static func iso(_ date: LocalDate) -> String {
        String(format: "%04d-%02d-%02d", date.year, date.month, date.day)
    }

    /// The sessions as lessons of a week table. A session outside `days`, or without a readable date or
    /// time, is left out rather than guessed. A cancelled, changed or extra class carries that word.
    static func lessons(
        sessions: [FamilySession], days: [LocalDate], l10n: L10n, digits: SchoolDigits, overlapping: Set<String> = [], marksDeparted: Bool = false,
        monthNames: String? = nil
    ) -> [MbLesson] {
        sessions.compactMap { session in
            guard let date = LocalDate(iso: session.date), let index = days.firstIndex(of: date),
                  let start = minutesOf(session.start), let end = minutesOf(session.end)
            else { return nil }
            let cancelled = session.status == "cancelled"
            var notes: [String] = []
            if cancelled, let note = session.cancelNote?.trimmingCharacters(in: .whitespacesAndNewlines), !note.isEmpty {
                notes.append(l10n.t("schedule-cancel-note", note))
            }
            notes += session.changes.map { describe($0, of: session, l10n: l10n, digits: digits) }
            // 066 FR-032c: moved to another day.
            if let from = session.movedFrom.flatMap({ LocalDate(iso: $0) }) {
                notes.append(l10n.t("schedule-mark-moved", formatDayDate(from, language: l10n.language.rawValue, monthNames: monthNames, digits: digits)))
            }
            let overlaps = overlapping.contains(session.id)
            let extra = session.extra || session.extraSession != nil
            // 039 FR-017, FR-018: the type as a sub-line, the note where the week shows notes.
            if let mark = session.extraSession {
                if let note = mark.note?.trimmingCharacters(in: .whitespacesAndNewlines), !note.isEmpty {
                    notes.append(l10n.t("extra-notice-note", note))
                }
            }
            let word: String? =
                if cancelled { l10n.t("schedule-chip-cancelled") }
                // The office alone reads that a lesson's teacher has left the school (003 FR-027).
                else if marksDeparted && session.teacherLeft { l10n.t("schedule-needs-teacher-ended") }
                else if extra { l10n.t("extra-mark") }
                else if !session.changes.isEmpty || session.movedFrom != nil || session.status == "changed" { l10n.t("schedule-chip-changed") }
                else if session.cover { l10n.t("cover-badge") }
                else if overlaps { l10n.t("subject-week-overlap") }
                else { nil }
            if session.cover && word != l10n.t("cover-badge") { notes.append(l10n.t("cover-badge")) }
            // The status word says overlap only when nothing else claims it; otherwise it is a note (019).
            if overlaps && word != l10n.t("subject-week-overlap") { notes.append(l10n.t("subject-week-overlap")) }
            return MbLesson(
                id: session.id, dayIndex: index, startMinute: start, endMinute: end, group: session.group,
                timeLabel: timeRange(session.start, session.end, digits), room: session.room,
                teacher: session.teacher, cancelled: cancelled, statusWord: word, notes: notes, extra: extra,
                extraType: session.extraSession?.type
            )
        }
    }

    /// What differs from the usual timetable, in words (Android `formatMark`).
    static func describe(
        _ change: FamilySessionChange, of session: FamilySession, l10n: L10n, digits: SchoolDigits
    ) -> String {
        switch change.field {
        case "room":
            switch (session.room, change.usualRoom) {
            case (let now?, let usual?): return l10n.t("schedule-mark-room", now, usual)
            case (let now?, nil): return l10n.t("schedule-mark-room-new", now)
            case (nil, let usual?): return l10n.t("schedule-mark-room-removed", usual)
            case (nil, nil): return l10n.t("schedule-no-room")
            }
        case "time":
            return l10n.t(
                "schedule-mark-time", timeRange(session.start, session.end, digits),
                timeRange(change.usualStart ?? "", change.usualEnd ?? "", digits)
            )
        default:
            switch (session.teacher, change.usualTeacher) {
            case (let now?, let usual?): return l10n.t("schedule-mark-teacher", now, usual)
            case (let now?, nil): return l10n.t("schedule-mark-teacher-new", now)
            case (nil, let usual?): return l10n.t("schedule-mark-teacher-removed", usual)
            case (nil, nil): return l10n.t("schedule-no-teacher")
            }
        }
    }
}

enum FamilyClock {
    /// Today in the school's zone, as a calendar day; the phone's zone when the school's is unknown.
    static func today(zone: String?, now: Date = Date()) -> LocalDate {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone.flatMap(TimeZone.init(identifier:)) ?? .current
        let parts = calendar.dateComponents([.year, .month, .day], from: now)
        return LocalDate(year: parts.year ?? 1970, month: parts.month ?? 1, day: parts.day ?? 1)
            ?? LocalDate(year: 1970, month: 1, day: 1)!
    }
}
