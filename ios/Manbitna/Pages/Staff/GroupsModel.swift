import Foundation
import Observation

/// Port of Android `GroupsViewModel`: groups, one group with its roster by date, teachers and enrolment
/// history (office), adding a student and moving one to another group. A full group is not an error:
/// the school asks for a written reason and the same request is sent again with it.
@Observable @MainActor
final class GroupsModel: Failing {
    var loading = false
    var failure: APIError?
    private(set) var groups: [Sched.Group] = []
    private(set) var answered = false
    private(set) var programmes: [MbOption] = []
    private(set) var years: [MbOption] = []
    private(set) var current: Sched.Group?
    private(set) var assignments: [Sched.Assignment] = []
    private(set) var roster: Sched.Roster?
    private(set) var enrolments: [Sched.Enrolment] = []
    private(set) var rosterDate: String?
    /// The school's own sentence when it said the group is full and the office may exceed it.
    private(set) var capacityWarning: APIProblem?
    private(set) var studentChoices: [Sched.Ref] = []
    /// `nil` while nothing has been asked; false when the search failed (so "no result" is not claimed).
    private(set) var studentSearchWorked: Bool? = nil
    private(set) var searching = false
    private(set) var notice: Notice?
    private(set) var lessons: [DatedLesson] = []

    enum Notice: Equatable {
        case added
        case transferred
    }

    @ObservationIgnored private let service: any GroupsService

    /// The list on the data view (046).
    @ObservationIgnored let data: MbDataList<Sched.Group>

    init(service: any GroupsService) {
        self.service = service
        data = MbDataList { query, cursor in try await service.groupsList(query, cursor: cursor) }
    }

    /// The office's roster list (046), and ending a membership from its row.
    func rosterList(groupId: String) -> MbDataList<Sched.RosterRow> {
        MbDataList { [service] query, _ in try await service.browseRoster(groupId: groupId, query: query) }
    }

    func rosterDocument(groupId: String, _ state: MbDataViewState) async throws(APIError) -> Data {
        try await service.printRoster(groupId: groupId, state: state)
    }

    func endMembership(groupId: String, enrolmentId: String, on: String, reason: String) async -> Bool {
        failure = nil
        await attempt {
            try await service.endEnrolment(id: enrolmentId, effectiveOn: on, reason: reason)
            enrolments = try await service.enrolments(groupId: groupId)
        }
        return failure == nil
    }

    /// What a school without groups lacks first (008 FR-012); nil while it is not known.
    private(set) var needs: Needs?

    func loadFilters() async {
        let found = await service.groupFilters()
        (programmes, years) = (found.programmes ?? [], found.years ?? [])
        needs = if found.programmes == nil || found.years == nil { nil } else { years.isEmpty ? .year : programmes.isEmpty ? .programme : .group }
    }

    func clearProblem() {
        failure = nil
        capacityWarning = nil
    }

    func clearNotice() { notice = nil }

    func document(_ state: MbDataViewState) async throws(APIError) -> Data { try await service.printGroups(state) }

    func loadGroups() async {
        if await attempt({ groups = try await service.listGroups(query: nil) }) { answered = true }
    }

    func loadGroup(id: String, on date: String? = nil, office: Bool = true) async {
        await attempt {
            current = try await service.group(id: id)
            rosterDate = date
            roster = try await service.roster(groupId: id, on: date)
            if office {
                assignments = try await service.teachers(groupId: id)
                enrolments = try await service.enrolments(groupId: id)
            }
        }
    }

    /// The group's lessons from `from` to `to`, a dated meeting each; a failure leaves the list empty (the page still reads).
    func loadLessons(groupId: String, from: String, to: String) async {
        let all = (try? await service.sessions(from: from, to: to)) ?? []
        lessons = all.filter { $0.groupId == groupId && !$0.cancelled }.map {
            DatedLesson(
                id: $0.id, groupId: $0.groupId, group: $0.groupLabel, date: $0.date, start: $0.startTime, end: $0.endTime,
                teacher: $0.teacherName, room: $0.roomName, cancelled: false, extra: $0.extra
            )
        }
    }

    private(set) var classRoster: Sched.ClassRoster?

    func loadClassRoster(groupId: String, view: String, query: String) async {
        await attempt { classRoster = try await service.classRoster(groupId: groupId, view: view, query: query) }
    }

    func loadHeading(groupId: String) async {
        await attempt { current = try await service.group(id: groupId) }
    }

    func printSource(groupId: String?, state: MbDataViewState) -> ClassPrint {
        ClassPrint(service: service, groupId: groupId, state: state)
    }

    func loadRoster(groupId: String, on date: String?) async {
        await attempt {
            rosterDate = date
            roster = try await service.roster(groupId: groupId, on: date)
        }
    }

    /// How the last add ended: how many joined, and how many were in the group already.
    private(set) var placed: Sched.Placement?

    func searchStudents(_ text: String) async {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            studentChoices = []
            studentSearchWorked = nil
            searching = false
            return
        }
        searching = true
        defer { searching = false }
        do {
            let found = try await service.searchStudents(trimmed)
            guard !Task.isCancelled else { return }
            studentChoices = found
            studentSearchWorked = true
        } catch {
            if Task.isCancelled { return }
            studentChoices = []
            studentSearchWorked = false
        }
    }

    @discardableResult
    func addStudents(groupId: String, studentIds: [String], startsOn: String, overrideReason: String?) async -> Bool {
        placed = nil
        let ok = await attemptOverridable {
            placed = try await service.addStudents(
                groupId: groupId, studentIds: studentIds, startsOn: startsOn, capacityOverrideReason: overrideReason
            )
            current = try await service.group(id: groupId)
            enrolments = try await service.enrolments(groupId: groupId)
            roster = try await service.roster(groupId: groupId, on: rosterDate)
        }
        if ok { notice = .added }
        return ok
    }

    @discardableResult
    func transferStudent(
        studentId: String, from: String, to: String, effectiveOn: String, reason: String, overrideReason: String?
    ) async -> Bool {
        let ok = await attemptOverridable {
            try await service.transferStudent(
                studentId: studentId, from: from, to: to, effectiveOn: effectiveOn, reason: reason,
                capacityOverrideReason: overrideReason
            )
            enrolments = try await service.enrolments(groupId: from)
            roster = try await service.roster(groupId: from, on: rosterDate)
        }
        if ok { notice = .transferred }
        return ok
    }

    private func attemptOverridable(_ work: () async throws -> Void) async -> Bool {
        capacityWarning = nil
        notice = nil
        loading = true
        failure = nil
        defer { loading = false }
        do {
            try await work()
            return true
        } catch {
            if Task.isCancelled { return false }
            let error = APIError.from(error)
            if case .problem(let problem) = error, problem.code == "capacity_exceeded", problem.canOverride == true {
                capacityWarning = problem
            } else {
                failure = error
            }
            return false
        }
    }
}
