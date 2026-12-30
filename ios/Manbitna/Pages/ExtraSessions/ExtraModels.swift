import Foundation

/// 039 R13: what a 003 or 004 session carries when it is an extra session. The type comes translated.
struct ExtraMark: Equatable, Hashable, Sendable {
    var type: String
    var note: String?
}

/// What the extra-session pages read and send (039 contract), as plain values: the pages and models never touch
/// the generated client, so they are tested with stubs. `LiveExtraSessionsService` maps them.
enum Extra {
    /// One line of the availability check (FR-011 to FR-013). `text` is the school's, already redacted for the viewer.
    struct Finding: Equatable, Sendable, Decodable {
        var kind: String
        /// `block`, `warn` or `info`.
        var severity: String
        var text: String
        /// `date`, `time`, `room`, `teacher` or `group`.
        var field: String?
        var pupils: [String]?

        var blocks: Bool { severity == "block" }
    }

    struct TeacherChoice: Identifiable, Equatable, Sendable, Decodable {
        var id: String
        var name: String
        var free: Bool
        var whyNot: String?
        /// A teacher (018 FR-002); the other employees come last.
        var teaching = true
        /// Teaches the group on the date: chosen until the person chooses (FR-014).
        var groupTeacher = false

        init(id: String, name: String, free: Bool, whyNot: String? = nil, teaching: Bool = true, groupTeacher: Bool = false) {
            self.id = id
            self.name = name
            self.free = free
            self.whyNot = whyNot
            self.teaching = teaching
            self.groupTeacher = groupTeacher
        }

        init(from decoder: any Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            self.init(
                id: try c.decode(String.self, forKey: .id), name: try c.decode(String.self, forKey: .name),
                free: try c.decode(Bool.self, forKey: .free), whyNot: try c.decodeIfPresent(String.self, forKey: .whyNot),
                teaching: try c.decodeIfPresent(Bool.self, forKey: .teaching) ?? true,
                groupTeacher: try c.decodeIfPresent(Bool.self, forKey: .groupTeacher) ?? false
            )
        }

        private enum CodingKeys: String, CodingKey { case id, name, free, teaching, whyNot = "why_not", groupTeacher = "group_teacher" }
    }

    struct Check: Equatable, Sendable, Decodable {
        var findings: [Finding]
        var freeRooms: [Sched.Ref]
        /// The direction only (FR-014).
        var freeTeachers: [TeacherChoice]?

        var blocked: Bool { findings.contains(where: \.blocks) }

        /// Free teachers first, each part in the school's order (FR-014).
        var teachersFreeFirst: [TeacherChoice] {
            let all = freeTeachers ?? []
            return all.filter(\.free) + all.filter { !$0.free }
        }

        init(findings: [Finding], freeRooms: [Sched.Ref], freeTeachers: [TeacherChoice]? = nil) {
            self.findings = findings
            self.freeRooms = freeRooms
            self.freeTeachers = freeTeachers
        }

        private enum CodingKeys: String, CodingKey { case findings, freeRooms = "free_rooms", freeTeachers = "free_teachers" }
        private struct Room: Decodable { var id: String; var name: String }

        /// Read from a 409 problem body (`CheckProblem.check`), which the middleware decodes with a plain decoder.
        init(from decoder: any Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            findings = try c.decode([Finding].self, forKey: .findings)
            freeRooms = (try c.decodeIfPresent([Room].self, forKey: .freeRooms) ?? []).map { Sched.Ref(id: $0.id, name: $0.name) }
            freeTeachers = try? c.decodeIfPresent([TeacherChoice].self, forKey: .freeTeachers)
        }
    }

    struct SessionType: Identifiable, Equatable, Sendable {
        var id: String
        var label: String
        var defaultKey: String?
        var active: Bool
    }

    struct Session: Identifiable, Equatable, Sendable {
        var id: String
        var group: Sched.Ref
        var date: String
        var start: String
        var end: String
        var room: Sched.Ref?
        var teacher: Sched.Ref
        var type: SessionType
        var note: String?
        /// `scheduled`, `changed`, `cancelled` or `taught`.
        var status: String
        /// `teacher` or `office`.
        var addedByRole: String
        var addedByName: String?
        /// The direction only, for this member.
        var seen: Bool?
        var needsDecision: Bool?
        var editable: Bool

        var cancelled: Bool { status == "cancelled" }
        var from: String { String(start.prefix(5)) }
        var to: String { String(end.prefix(5)) }
        /// The dated session page (028: the register, or its upcoming state).
        var route: SchoolRoute { SchoolRoute(.Register, id: id, relatedId: group.id, date: date) }
    }

    struct Event: Equatable, Sendable {
        var kind: String
        var actor: String?
        var channel: String?
        var at: Date?
        var reason: String?
    }

    struct Detail: Equatable, Sendable {
        var session: Session
        var reason: String?
        var check: Check?
        var history: [Event]
    }

    /// What the form sends to check and add (`ExtraSessionInput`), and the fields of an edit.
    struct Input: Equatable, Sendable {
        var groupId: String
        var date: String
        var start: String
        var end: String
        /// The direction only; a teacher is always herself.
        var teacherId: String?
        var roomId: String?
        var typeId: String
        var note: String?
        var reason: String?
        var draft = false
        /// Check only: the session being edited, so it does not conflict with itself.
        var sessionId: String?
    }

    enum Added: Equatable, Sendable {
        case created(Session)
        /// The direction saved a draft (202): it is published from 003's drafts.
        case draft(changeId: String?)
    }
}

/// The 039 operations (contracts/openapi.yaml). A refusal is thrown as `APIError`; a 409 carries its findings in
/// `APIProblem.check`.
protocol ExtraSessionsService: Sendable {
    func check(_ input: Extra.Input) async throws(APIError) -> Extra.Check
    func add(_ input: Extra.Input) async throws(APIError) -> Extra.Added
    func detail(id: String) async throws(APIError) -> Extra.Detail
    /// `teacherId` is sent only by the direction.
    func edit(id: String, _ input: Extra.Input) async throws(APIError) -> Extra.Session
    func markSeen(id: String) async throws(APIError)
    func markAllSeen() async throws(APIError)
    func types(all: Bool) async throws(APIError) -> [Extra.SessionType]
    func addType(label: String) async throws(APIError) -> Extra.SessionType
    func changeType(id: String, label: String?, active: Bool?) async throws(APIError) -> Extra.SessionType
    /// The groups the person may add for (a teacher's own, 003 FR-021).
    func groups() async throws(APIError) -> [Sched.Ref]
    func rooms() async throws(APIError) -> [Sched.Ref]
}
