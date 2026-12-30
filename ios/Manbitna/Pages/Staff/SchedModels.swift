import Foundation

/// What the staff, groups, timetable, calendar and changes pages read and send (feature 003), as plain
/// values: the pages and their models never touch the generated client types, so they are tested with
/// stubs. `LiveSchedulingService` maps these from and to the generated `Scheduling003` types.
enum Sched {
    struct Ref: Identifiable, Equatable, Hashable, Sendable {
        var id: String
        var name: String
    }

    // MARK: Staff

    enum StaffDirectory: String, Sendable {
        case teachers, employees
    }

    struct StaffMember: Identifiable, Equatable, Sendable {
        var id: String
        var name: String
        var kind: String
        var title: String?
        var startsOn: String
        var endsOn: String?
        var groups: [String] = []
        var insured: Bool? = nil
        var personId = ""
        var account: InviteAccount? = nil
    }

    struct Window: Equatable, Hashable, Sendable {
        /// ISO weekday, 1 Monday to 7 Sunday.
        var weekday: Int
        var startTime: String
        var endTime: String
    }

    struct StaffRecord: Equatable, Sendable {
        var id: String
        var name: String
        var kind: String
        var title: String?
        var startsOn: String
        var endsOn: String?
        /// Present only when the school returned the contact (003 FR-005): the page never invents one.
        var phone: String?
        var availability: [Window]
        var photo: String? = nil
        var invitationStatus: String? = nil
        var insured: Bool? = nil
        var personId = ""
        var account: InviteAccount? = nil
        /// The person signs in already.
        var hasAccount = true
        /// Holds the teacher role or was assigned a group.
        var teaches = false
    }

    struct StaffPersonCandidate: Identifiable, Equatable, Sendable {
        var id: String
        var name: String
    }

    struct StaffCreationOptions: Sendable {
        var submissionId: String?
        var personId: String?
        var email: String?
        var sendInvitation = false
        var accessRole: String?
    }

    struct StaffEnd: Equatable, Sendable {
        var staff: StaffRecord
        var futureSessionsNeedingTeacher: Int
    }

    // MARK: Groups

    struct Group: Identifiable, Equatable, Sendable {
        var id: String
        var label: String
        var programmeName: String
        var termLabel: String
        var academicYearLabel: String = ""
        var periodLabel: String { [academicYearLabel, termLabel].filter { !$0.isEmpty }.joined(separator: " · ") }
        var capacity: Int?
        var studentCount: Int
        var archived: Bool
        /// The teachers assigned today, names joined.
        var teachers: String = ""
    }

    /// How an add to a group ended (003 FR-010a).
    struct Placement: Equatable, Sendable {
        var added: Int
        var already: Int
    }

    struct Assignment: Identifiable, Equatable, Sendable {
        var id: String
        var staffId: String = ""
        var staffName: String
        var startsOn: String
        var endsOn: String?
    }

    struct Enrolment: Identifiable, Equatable, Sendable {
        var id: String
        var studentId: String
        var studentName: String
        var startsOn: String
        var endsOn: String?
    }

    struct Roster: Equatable, Sendable {
        var on: String
        var entries: [Ref]
    }

    /// A teacher's class roster as a list (046).
    struct ClassRoster: Equatable, Sendable {
        struct Pupil: Identifiable, Equatable, Sendable {
            var id: String
            var name: String
            var absence: String
            var memorization: String
        }

        var pupils: [Pupil]
        var views: [String: Int]
    }

    /// One row of the office's roster list (046): a pupil and the membership behind the row.
    struct RosterRow: Equatable, Sendable {
        var studentId: String
        var name: String
        var enrolmentId: String?
        var endsOn: String?
        // The pupil as the students list shows them (046 FR-032).
        var dateOfBirth: String?
        var status: String?
        var guardianName: String?
        var relationship: String?
        var guardianId: String?
    }

    // MARK: Timetables

    struct Timetable: Identifiable, Equatable, Sendable {
        var id: String
        var kind: String
        var label: String
        var status: String
        var effectiveFrom: String
        var effectiveTo: String?
        var slotCount: Int
        var publishedAt: String? = nil
    }

    struct Slot: Identifiable, Equatable, Sendable {
        var id: String
        var groupId: String
        var groupLabel: String
        var weekday: Int
        var startTime: String
        var endTime: String
        var teacherId: String?
        var teacherName: String?
        var roomId: String?
        var roomName: String?
        var revision: Int
    }

    struct TimetableDetail: Equatable, Sendable {
        var summary: Timetable
        var slots: [Slot]
        /// The school's week: ISO weekdays from its first teaching day (013 FR-002).
        var weekOrder: [Int]
    }

    struct Clash: Equatable, Sendable {
        var resourceName: String?
        var groupLabel: String?
        var startTime: String
        var endTime: String
    }

    struct Warning: Equatable, Sendable {
        var code: String
        var message: String
        var slotIds: [String] = []
    }

    struct Check: Equatable, Sendable {
        var blocking: [Clash]
        var warnings: [Warning]
    }

    struct SavedSlot: Equatable, Sendable {
        var slot: Slot
        var warnings: [Warning]
    }

    struct Preview: Equatable, Sendable {
        var replacesId: String?
        var studentCount: Int
        var guardianCount: Int
        var orphanedOneOffs: Int
        var blocking: [Clash]
        var warnings: [Warning]
    }

    struct Publication: Equatable, Sendable {
        var id: String
        var done: Bool
        var affectedFrom: String?
        var materialisedUntil: String?
    }

    // MARK: Sessions and changes

    struct Session: Identifiable, Equatable, Sendable {
        var id: String
        var groupId: String
        var groupLabel: String
        var date: String
        var startTime: String
        var endTime: String
        var roomId: String?
        var roomName: String?
        var teacherId: String?
        var teacherName: String?
        var cancelled = false
        /// 039 R13: set for an extra session.
        var extra: ExtraMark? = nil
        /// Its teacher has left the school and nobody took it over (003 FR-027).
        var teacherLeft = false
    }

    struct Change: Identifiable, Equatable, Sendable {
        var id: String
        var kind: String
        var reason: String
    }

    struct Exception: Identifiable, Equatable, Sendable {
        var id: String
        var kind: String
        var label: String
        var startsOn: String
        var endsOn: String
        var status: String
    }

    struct ChangesPreview: Equatable, Sendable {
        var studentCount: Int
        var guardianCount: Int
        var created: Int
        var updated: Int
        var cancelled: Int
        var affectedFrom: String
        var affectedTo: String
    }

    /// A one-off change as sent: a blank id means "no room" or "no teacher" (`null` on the wire).
    struct ChangeDraft: Equatable, Sendable {
        var kind: String
        var sessionId: String?
        var reason: String
        var roomId: String?
        var startTime: String?
        var endTime: String?
        var teacherId: String?
        var groupId: String?
        var sessionDate: String?
    }

    // MARK: Calendar and structure

    struct Term: Identifiable, Equatable, Sendable {
        var id: String
        var label: String
        var startsOn: String
        var endsOn: String
    }

    struct Year: Identifiable, Equatable, Sendable {
        var id: String
        var label: String
        var startsOn: String
        var endsOn: String
        var terms: [Term]
    }

    struct Programme: Identifiable, Equatable, Sendable {
        var id: String
        var name: String
        /// Nil: the school's usual days.
        var teachingDays: [Int]?
        var effectiveTeachingDays: [Int]
        var enabled: Bool
    }

    struct Room: Identifiable, Equatable, Sendable {
        var id: String
        var name: String
        var archived: Bool
        /// Sessions still to come that keep the room when it is archived (003 FR-027).
        var futureSessions = 0
    }
}

/// 003 US2: the staff directory, one record, the teacher's own record and its availability.
protocol StaffService: Sendable {
    func listStaff(query: String?, kind: String?, directory: Sched.StaffDirectory?) async throws -> [Sched.StaffMember]
    /// The staff list of the data view (046): `view`, `q`, `kind`, `on`, `sort`.
    func staffPage(_ query: [String: String], directory: Sched.StaffDirectory?, cursor: String?) async throws -> MbDataPage<Sched.StaffMember>
    func printStaff(_ state: MbDataViewState, directory: Sched.StaffDirectory?) async throws(APIError) -> Data
    func staff(id: String) async throws -> Sched.StaffRecord
    func myStaff() async throws -> Sched.StaffRecord
    func findStaffPersonCandidates(query: String) async throws -> [Sched.StaffPersonCandidate]
    func createStaff(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, teaching: Bool, photo: String?, options: Sched.StaffCreationOptions) async throws -> Sched.StaffRecord
    func endStaff(id: String, effectiveOn: String, reason: String) async throws -> Sched.StaffEnd
    func replaceAvailability(id: String, windows: [Sched.Window]) async throws -> [Sched.Window]
    func updateStaff(id: String, kind: String, title: String, startsOn: String?) async throws -> Sched.StaffRecord
    /// The number as the school now shows it.
    func setStaffContact(id: String, phone: String, reason: String) async throws -> String
}

extension StaffService {
    func findStaffPersonCandidates(query: String) async throws -> [Sched.StaffPersonCandidate] { [] }
    func staffPage(_ query: [String: String], directory: Sched.StaffDirectory?, cursor: String?) async throws -> MbDataPage<Sched.StaffMember> {
        MbDataPage()
    }
    func printStaff(_ state: MbDataViewState, directory: Sched.StaffDirectory?) async throws(APIError) -> Data { Data() }
    func updateStaff(id: String, kind: String, title: String, startsOn: String?) async throws -> Sched.StaffRecord {
        throw APIError.transport(.unrecognized)
    }
    func setStaffContact(id: String, phone: String, reason: String) async throws -> String {
        throw APIError.transport(.unrecognized)
    }
}

/// 003 US3: groups, their teachers, rosters and enrolments, and the students an office may add.
protocol GroupsService: Sendable {
    func listGroups(query: String?) async throws -> [Sched.Group]
    /// The group list of the data view (046): `view`, `q`, `programme`, `year`, `sort`.
    func groupsList(_ query: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<Sched.Group>
    func printGroups(_ state: MbDataViewState) async throws(APIError) -> Data
    /// The filter choices; a role that may not read the calendar gets none.
    /// nil for a list the school did not answer.
    func groupFilters() async -> (programmes: [MbOption]?, years: [MbOption]?)
    func group(id: String) async throws -> Sched.Group
    func teachers(groupId: String) async throws -> [Sched.Assignment]
    func enrolments(groupId: String) async throws -> [Sched.Enrolment]
    func roster(groupId: String, on: String?) async throws -> Sched.Roster
    func classRoster(groupId: String, view: String, query: String) async throws -> Sched.ClassRoster
    /// The PDF of the teacher's classes, or of one class's roster.
    func printClasses(groupId: String?, state: MbDataViewState) async throws(APIError) -> Data
    /// The office's roster list (046): `view`, `q` and the `on` date; the whole view at once.
    func browseRoster(groupId: String, query: [String: String]) async throws(APIError) -> MbDataPage<Sched.RosterRow>
    func printRoster(groupId: String, state: MbDataViewState) async throws(APIError) -> Data
    func endEnrolment(id: String, effectiveOn: String, reason: String) async throws
    /// 003 FR-010a: all or nothing; students already in the group are skipped and counted.
    func addStudents(groupId: String, studentIds: [String], startsOn: String, capacityOverrideReason: String?) async throws -> Sched.Placement
    func transferStudent(
        studentId: String, from: String, to: String, effectiveOn: String, reason: String, capacityOverrideReason: String?
    ) async throws
    func searchStudents(_ query: String) async throws -> [Sched.Ref]
    func sessions(from: String, to: String) async throws -> [Sched.Session]
}

extension GroupsService {
    func browseRoster(groupId: String, query: [String: String]) async throws(APIError) -> MbDataPage<Sched.RosterRow> {
        MbDataPage()
    }
    func printRoster(groupId: String, state: MbDataViewState) async throws(APIError) -> Data { Data() }
    func endEnrolment(id: String, effectiveOn: String, reason: String) async throws {}
    func groupsList(_ query: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<Sched.Group> {
        let groups = try await API.run { try await listGroups(query: query["q"]) }
        return MbDataPage(items: groups, total: groups.count)
    }
    func printGroups(_ state: MbDataViewState) async throws(APIError) -> Data { Data() }
    func groupFilters() async -> (programmes: [MbOption]?, years: [MbOption]?) { (nil, nil) }
}

/// 003 US4: timetable versions, the draft editor, the publish preview and publication.
protocol TimetableService: Sendable {
    func listTimetables() async throws -> [Sched.Timetable]
    func timetable(id: String) async throws -> Sched.TimetableDetail
    func createTimetable(kind: String, label: String, effectiveFrom: String, effectiveTo: String?, cloneFromId: String?) async throws -> Sched.Timetable
    func addSlot(
        timetableId: String, groupId: String, weekday: Int, startTime: String, endTime: String, teacherId: String?, roomId: String?
    ) async throws -> Sched.SavedSlot
    func updateSlot(
        slotId: String, revision: Int, weekday: Int, startTime: String, endTime: String, teacherId: String?, roomId: String?
    ) async throws -> Sched.SavedSlot
    func removeSlot(slotId: String, revision: Int) async throws
    func check(timetableId: String) async throws -> Sched.Check
    func previewPublish(timetableId: String) async throws -> Sched.Preview
    func publish(timetableId: String, replacesId: String?, confirmWithdrawnOneOffs: Bool) async throws -> Sched.Publication
    func publication(id: String) async throws -> Sched.Publication
    func weekendDays() async throws -> [Int]
    func groupChoices() async throws -> [Sched.Ref]
    /// Teachers, the other employees, and the rooms in use.
    func slotChoices() async throws -> SlotChoices
}

/// 003 US5: one-off session changes and publishing them with the drafted holidays.
protocol ChangesService: Sendable {
    func sessions(from: String, to: String) async throws -> [Sched.Session]
    func changes(draftOnly: Bool) async throws -> [Sched.Change]
    func exceptions(draftOnly: Bool) async throws -> [Sched.Exception]
    func draft(_ change: Sched.ChangeDraft) async throws -> Sched.Change
    func discard(changeId: String) async throws
    func previewPublish(changeIds: [String], exceptionIds: [String]) async throws -> Sched.ChangesPreview
    /// The teachers concerned are always told; the groups' guardians when `notifyFamilies` (003 FR-025).
    func publish(changeIds: [String], exceptionIds: [String], notifyFamilies: Bool) async throws
    func groupChoices() async throws -> [Sched.Ref]
    /// Teachers, the other employees, and the rooms in use.
    func slotChoices() async throws -> SlotChoices
}

/// 003 US1: years and terms, holidays and closures, programmes and rooms.
protocol CalendarService: Sendable {
    func years() async throws -> [Sched.Year]
    func exceptions() async throws -> [Sched.Exception]
    func programmes() async throws -> [Sched.Programme]
    func rooms() async throws -> [Sched.Room]
    func createYear(label: String, startsOn: String, endsOn: String) async throws
    func createTerm(yearId: String, label: String, startsOn: String, endsOn: String) async throws
    func draftException(kind: String, label: String, startsOn: String, endsOn: String) async throws
    func createProgramme(name: String, teachingDays: [Int]?) async throws
    func createRoom(name: String, campusId: String?) async throws
    /// The active campuses; none for a role that may not read them.
    func campuses() async -> [Sched.Ref]
    func archiveRoom(id: String) async throws
}
