import CryptoKit
import Foundation

/// Port of Android `home/SchoolNavigation.kt` (research R14). Same pages, same access table, same
/// restore validation, so iPhone and Android allow exactly the same navigation by construction.
/// The table only hides navigation; every record is still checked by the server (FR-002, FR-011).
enum SchoolPage: String, CaseIterable, Codable, Sendable {
    case Home, Account, DemoMailbox, Inbox, Enquiry, FamilyThread
    case PeopleAdmin, Settings, Campuses, Grants, Audit, Support, MembershipManage
    case Students, Enrol, StudentRecord, EditStudent, Guardians, GuardianRecord, Duplicates
    case Import, ImportHistory, FamilyProfiles, ChildProfile, OwnStudentProfile
    case Staff, Employees, StaffDetail, OwnStaff, Groups, GroupDetail, Timetables, Timetable, Calendar, Changes, Today
    case ReportMyAbsence, MyAbsences, MyAbsence, OfficeAbsences, OfficeAbsence
    case PickAbsentTeacher, ReportTeacherAbsence, CoverDesk, CoverOptions, CoverHistory
    case AttendanceSettings, Outstanding, PupilAttendance, ReleaseQueue, AbsentPupils, CallGuardian
    case Registers, Register, Correction, FamilyAttendance, FamilyWeek, SubjectWeek
    // 017 FR-034 to FR-039 (UX audit 2026-12-12; parity P42 to P48).
    case Tuition, TuitionCharge, TuitionPayer, RecordPayment, ReversePayment, Statement, Inventory, Search
    // 047: school activities.
    case Activities
    // 047: one activity as its supervisor reads it (id = activity).
    case Supervision
    // 033: the School tab of the Hub roles (replaces 028's More).
    case School
    case Suggestions
    // 028: the office week agenda.
    case Week
    // 028 M05: the card scanner at the entrance.
    case Scan
    case Conversations, ConversationDetail
    // 029 FR-031: one pupil's progress, read only.
    case StudentProgress, Recitation
    // 005 FR-033: a child-specific item (route id = its notice), pushed over Home, never inside الرسائل.
    case ChildItem
    // 039 R13: the extra-session form (add; id = session when editing, relatedId = group to lock, date), the
    // direction's list (id = session whose sheet opens) and the session types.
    case ExtraSessionForm, ExtraSessions, ExtraSessionTypes
    // 038: a presence request (id = its child item's notice): the guardian's detail or the office's tracking.
    case PresenceRequest, PresenceGroup, PresenceCompose
    // 038: a dated session's cancel confirmation; after it, calling the guardians and restoring (id = session).
    case SessionCancellation
    // 040 behaviour notes: the director's feed and a teacher's own notes; with an id, that note's detail.
    case BehaviourNotes, MyBehaviourNotes
    case NotificationCenter
    // 051: «إدارة المدرسة».
    case Admin
    // 061: teachers on paper.
    case Paper
    // 059: a pupil's announced absences, for a verified guardian and the office (id = pupil).
    case PupilAbsences
}

/// Route arguments are identifiers or ISO dates, never profiles, phone numbers or drafts.
struct SchoolRoute: Hashable, Codable, Sendable {
    var page: SchoolPage
    var id: String?
    var relatedId: String?
    var date: String?
    /// 044 stage 2: what a Spotlight row fills in on opening (a pupil to highlight, an amount, an audience). Never
    /// saved with the stack: a restored page opens as it would from its own menu.
    var prefill: [String: String] = [:]

    private enum CodingKeys: String, CodingKey { case page, id, relatedId, date }

    init(_ page: SchoolPage, id: String? = nil, relatedId: String? = nil, date: String? = nil, prefill: [String: String] = [:]) {
        self.page = page
        self.id = id
        self.relatedId = relatedId
        self.date = date
        self.prefill = prefill
    }

    var hasRequiredArguments: Bool {
        switch page {
        case .MembershipManage, .Correction: id != nil && relatedId != nil
        case .CoverOptions: id != nil && relatedId != nil && date != nil
        // 019: id is the subject, relatedId its kind (group, teacher, room or student), date the week shown.
        case .SubjectWeek: id != nil && SubjectKind(rawValue: relatedId ?? "") != nil
        case .ReversePayment: id != nil && relatedId != nil
        case .TuitionCharge, .TuitionPayer, .RecordPayment: id != nil
        case .FamilyThread, .StudentRecord, .EditStudent, .GuardianRecord, .ChildProfile, .StaffDetail,
             .GroupDetail, .Timetable, .MyAbsence, .OfficeAbsence, .ReportTeacherAbsence, .CoverHistory,
             .PupilAttendance, .CallGuardian, .Register, .ConversationDetail, .StudentProgress, .Recitation, .ChildItem, .Supervision: id != nil
        case .PresenceRequest, .PresenceGroup, .PresenceCompose, .SessionCancellation, .PupilAbsences: id != nil
        default: true
        }
    }
}

/// Mirrors the capabilities for the corresponding API reads. Record-level checks stay server-side.
struct SchoolAccess: Sendable, Equatable {
    var role: String
    var permissions: Set<String>
    var verifiedCoverCoordinator = false
    var suggestionBox = false
    /// 061 FR-004: the school has a teacher on paper, as the menu counts say; decides the menu entry only.
    var paperTeachers = false

    var office: Bool { role == "director" || role == "administrator" }
    var canInvite: Bool { office && permissions.contains("manage_roles") }
    var contacts: Bool { permissions.contains("contact_visibility") }
    var coverDesk: Bool { office || role == "teacher" && verifiedCoverCoordinator }
    private var family: Bool { role == "guardian" || role == "student" }
    /// 006 research R8: every finance read and write needs a finance-capable role holding `tuition`.
    private var tuition: Bool {
        (office || role == "finance_officer") && permissions.contains("tuition")
    }
    private var directory: Bool {
        office || role == "teacher" || role == "finance_officer" && permissions.contains("tuition")
    }

    func allows(_ page: SchoolPage) -> Bool {
        switch page {
        case .Home, .Account, .DemoMailbox: true
        case .School, .Admin: office
        case .Inbox: role != "operator"
        // 030 FR-001: the school decides per person; never a student. Keep tab visibility on `suggestionBox`,
        // matching Android, so a cold-launch suggestion push does not fail before `SuggestionAccessCheck` returns.
        case .Suggestions: role != "student" && role != "operator"
        // 027: the school decides who may scan (`/me/scan-capabilities`); a family membership never does.
        case .Scan: office || role == "teacher"
        // 031 FR-004: adults only; students keep 005 private enquiries.
        case .Conversations, .ConversationDetail: role != "student" && role != "operator"
        // 029 FR-031: the school decides which pupil (links and assignments) and answers 403 or 404 otherwise.
        case .StudentProgress: office || role == "teacher" || role == "guardian" || role == "student"
        // Only a teacher assigned to the group; the server checks (029 FR-021).
        case .Recitation: role == "teacher"
        case .PeopleAdmin, .Settings, .Campuses, .Grants, .Audit, .Support, .MembershipManage:
            office && permissions.contains("manage_roles")
        case .Students, .StudentRecord: directory
        case .Enrol, .EditStudent, .Guardians, .GuardianRecord, .Duplicates, .Import, .ImportHistory,
             .Staff, .Employees, .StaffDetail, .Timetables, .Timetable, .Calendar, .Changes, .Today, .PickAbsentTeacher,
             .AttendanceSettings, .Outstanding, .ReleaseQueue, .AbsentPupils, .Paper:
            office
        case .Week: office || role == "teacher"
        case .Groups, .GroupDetail, .Register, .Correction, .PupilAttendance, .SubjectWeek: office || role == "teacher"
        case .OwnStaff: role == "teacher" || role == "finance_officer"
        case .Registers, .ReportMyAbsence, .MyAbsences, .MyAbsence: role == "teacher"
        // 044: the coordinator reports a colleague's absence too, as the server offers it.
        case .OfficeAbsences, .OfficeAbsence, .CoverDesk, .ReportTeacherAbsence, .CoverOptions, .CoverHistory: coverDesk
        case .CallGuardian: office && contacts
        case .FamilyProfiles, .ChildProfile, .ChildItem: role == "guardian"
        // 040 behaviour notes FR-019, FR-026: the feed is the Director role's (never an administrator's); a teacher
        // opens it only with a note id (her own note, from a card or an alert), and the entry stays hidden from her.
        case .NotificationCenter: office
        case .BehaviourNotes: role == "director" || role == "teacher"
        case .MyBehaviourNotes: role == "teacher"
        case .OwnStudentProfile: role == "student"
        case .FamilyAttendance, .FamilyWeek, .Enquiry, .FamilyThread: family
        case .Tuition, .TuitionCharge, .TuitionPayer, .RecordPayment, .ReversePayment: tuition
        // 006 FR-012: a payer's own account; the school answers 404 when the guardian pays nothing.
        case .Statement: role == "guardian"
        // 021 FR-008: the director and administrators only.
        case .Inventory: office
        case .Activities: office
        case .Supervision: role != "student" && role != "operator"
        // 039 FR-001, FR-019, FR-005a: every teacher adds for her own groups; the list and the types are the direction's.
        case .ExtraSessionForm: office || role == "teacher"
        case .ExtraSessions, .ExtraSessionTypes: office
        // 044: everyone searches; the server returns only what the membership may open.
        case .Search: role != "operator"
        // 038 FR-005: only the director and administrators handle requests (tracking); a guardian answers.
        case .PresenceRequest: office || role == "guardian"
        // 059 FR-012: which guardian, the school says on the page.
        case .PupilAbsences: office || role == "guardian"
        case .PresenceGroup, .PresenceCompose: office
        // 038 FR-048, FR-049: which sessions, the school says on the page.
        case .SessionCancellation: office || role == "teacher"
        }
    }

    func awaitsCoordinator(_ page: SchoolPage) -> Bool {
        var verified = self
        verified.verifiedCoverCoordinator = true
        return role == "teacher" && !allows(page) && verified.allows(page)
    }
}

struct SchoolEntry: Hashable, Codable, Sendable {
    var key: Int
    var route: SchoolRoute
}

/// The scope uses the exact session, not just a role: returning to the same school with another
/// account or a new session cannot load the old navigation or its form state. The session token is
/// hashed so a saved stack never contains it.
func navigationScope(session: String, schoolId: String, membershipId: String, role: String) -> String {
    let digest = SHA256.hash(data: Data(session.utf8)).map { String(format: "%02x", $0) }.joined()
    return "\(digest)/\(schoolId)/\(membershipId)/\(role)"
}

/// The back stack, saved in `SceneStorage` (data-model `NavigationSnapshot.scope`,
/// `NavigationSnapshot.stack`). Losing the snapshot only costs the position, never data.
struct SchoolNavigation: Equatable, Sendable {
    let scope: String
    private(set) var entries: [SchoolEntry]
    private var nextKey: Int

    init(scope: String) {
        self.init(scope: scope, entries: [SchoolEntry(key: 0, route: SchoolRoute(.Home))], nextKey: 1)
    }

    private init(scope: String, entries: [SchoolEntry], nextKey: Int) {
        self.scope = scope
        self.entries = entries
        self.nextKey = nextKey
    }

    var current: SchoolEntry { entries[entries.count - 1] }
    var hasPrevious: Bool { entries.count > 1 }

    /// Entries above Home, for a `NavigationStack(path:)` whose root view is Home.
    var path: [SchoolEntry] {
        get { Array(entries.dropFirst()) }
        set {
            let kept = newValue.filter { $0.route.hasRequiredArguments }
            entries = [entries[0]] + kept
            nextKey = max(nextKey, (kept.map(\.key).max() ?? 0) + 1)
        }
    }

    func push(_ route: SchoolRoute) -> SchoolNavigation {
        if current.route == route || !route.hasRequiredArguments { return self }
        return SchoolNavigation(scope: scope, entries: entries + [SchoolEntry(key: nextKey, route: route)], nextKey: nextKey + 1)
    }

    /// A page of the bar, of «المدرسة» or of a tab row: right above Home, or above «المدرسة» when it was opened from
    /// there, so back returns to it (051 US3).
    func isTop(_ entry: SchoolEntry) -> Bool {
        let path = path
        return entry.key == path.first?.key || path.count > 1 && path[0].route.page == .School && entry.key == path[1].key
    }

    /// Opens `route` as such a page. From the bar the stack starts again at Home; `overSchool` keeps the entry of
    /// «المدرسة» under it, with its state.
    func jump(_ route: SchoolRoute, overSchool: Bool) -> SchoolNavigation {
        guard overSchool, path.first?.route.page == .School else { return SchoolNavigation(scope: scope).push(route) }
        return SchoolNavigation(scope: scope, entries: Array(entries.prefix(2)), nextKey: nextKey).push(route)
    }

    func pop() -> SchoolNavigation {
        hasPrevious ? SchoolNavigation(scope: scope, entries: Array(entries.dropLast()), nextKey: nextKey) : self
    }

    private struct Snapshot: Codable {
        var scope: String
        var nextKey: Int
        var entries: [SchoolEntry]
    }

    func save() -> Data {
        (try? JSONEncoder().encode(Snapshot(scope: scope, nextKey: nextKey, entries: entries))) ?? Data()
    }

    /// Restores only a stack saved under the same scope that still validates; otherwise Home.
    static func restore(scope: String, from data: Data) -> SchoolNavigation {
        guard let s = try? JSONDecoder().decode(Snapshot.self, from: data), s.scope == scope,
              let first = s.entries.first, first.route.page == .Home, first.key == 0,
              let last = s.entries.last, last.key < s.nextKey,
              zip(s.entries, s.entries.dropFirst()).allSatisfy({ $0.key < $1.key }),
              s.entries.allSatisfy({ $0.route.hasRequiredArguments })
        else { return SchoolNavigation(scope: scope) }
        return SchoolNavigation(scope: scope, entries: s.entries, nextKey: s.nextKey)
    }
}
