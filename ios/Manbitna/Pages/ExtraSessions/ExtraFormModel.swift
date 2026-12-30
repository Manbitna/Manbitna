import Foundation
import Observation

/// The add and edit form of an extra session (039 FR-001 to FR-015, FR-025), in two steps: when and where, then
/// why. The check runs while the person types (the page debounces it); the school re-checks on save, and a 409
/// brings its findings back to the first step. A teacher is always the session's teacher; the direction picks one.
@MainActor @Observable
final class ExtraFormModel {
    enum Step: Equatable { case when, why }

    enum Outcome: Equatable {
        case added(Extra.Session)
        case draft
        case updated(Extra.Session)
    }

    static let noteLimit = 300
    static let reasonLimit = 500

    let office: Bool
    let editingId: String?
    /// Started from a group page (or editing): the group is set and cannot change.
    let groupLocked: Bool

    var step = Step.when
    var groupId: String
    var date: LocalDate?
    var start = ""
    var end = ""
    /// Empty: no room («بلا غرفة»).
    var roomId = ""
    var teacherId: String?
    /// The person chose the teacher: another group or date no longer replaces her (FR-014).
    private var teacherPicked = false
    /// The person chose the end: another start no longer moves it.
    private var endPicked = false
    var typeId = ""
    var note = ""
    var reason = ""

    private(set) var groups: [Sched.Ref] = []
    private(set) var rooms: [Sched.Ref] = []
    private(set) var types: [Extra.SessionType] = []
    private(set) var check: Extra.Check?
    /// The teacher picked in the picker, kept for its name once the check no longer lists her.
    private(set) var teacherName: String?
    private(set) var editable = true
    private(set) var loaded = false
    private(set) var submitting = false
    private(set) var failure: APIError?
    private(set) var outcome: Outcome?

    private let service: any ExtraSessionsService

    init(service: any ExtraSessionsService, office: Bool, editingId: String? = nil, groupId: String? = nil, date: LocalDate? = nil) {
        self.service = service
        self.office = office
        self.editingId = editingId
        groupLocked = editingId != nil || groupId != nil
        self.groupId = groupId ?? ""
        self.date = date
    }

    // MARK: Validation

    var timesValid: Bool {
        guard let a = minutesOf(start), let b = minutesOf(end) else { return false }
        return a < b
    }

    /// Group, date, a valid time, a type and (for the direction) a teacher: enough to check and to save.
    var input: Extra.Input? {
        guard !groupId.isEmpty, let date, timesValid, !typeId.isEmpty else { return nil }
        if office && (teacherId ?? "").isEmpty && editingId == nil { return nil }
        return Extra.Input(
            groupId: groupId, date: SchedDates.iso(date), start: Self.clock(start), end: Self.clock(end),
            teacherId: office ? teacherId : nil, roomId: roomId.isEmpty ? nil : roomId, typeId: typeId,
            note: note.schedTrimmed.isEmpty ? nil : note.schedTrimmed, reason: reason.schedTrimmed.isEmpty ? nil : reason.schedTrimmed
        )
    }

    /// What the check is asked with: everything but the teacher's own choice is enough, so the direction's
    /// check lists the free teachers before one is picked (FR-014).
    var checkInput: Extra.Input? {
        guard !groupId.isEmpty, let date, timesValid, !typeId.isEmpty else { return nil }
        return Extra.Input(
            groupId: groupId, date: SchedDates.iso(date), start: Self.clock(start), end: Self.clock(end),
            teacherId: office ? teacherId : nil, roomId: roomId.isEmpty ? nil : roomId, typeId: typeId, sessionId: editingId
        )
    }

    /// Changes whenever the check must run again.
    var checkKey: String {
        guard let i = checkInput else { return "" }
        return [i.groupId, i.date, i.start, i.end, i.teacherId ?? "", i.roomId ?? "", i.typeId].joined(separator: "|")
    }

    var noteTooLong: Bool { note.schedTrimmed.count > Self.noteLimit }
    var reasonTooLong: Bool { reason.schedTrimmed.count > Self.reasonLimit }
    var blocked: Bool { check?.blocked ?? false }
    var canContinue: Bool { editable && checkInput != nil && (!office || !(teacherId ?? "").isEmpty || editingId != nil) && !blocked }
    var canSubmit: Bool { canContinue && input != nil && !noteTooLong && !reasonTooLong && !submitting }

    /// The findings that belong under one field (`field`), and those of no field (shown under the room, FR-011).
    func findings(field: String?) -> [Extra.Finding] {
        (check?.findings ?? []).filter { $0.field == field }
    }

    /// `8:05` and `08:05` both reach the school as `08:05`.
    static func clock(_ text: String) -> String {
        guard let m = minutesOf(text) else { return text }
        return String(format: "%02d:%02d", m / 60, m % 60)
    }

    // MARK: Actions

    func load() async {
        failure = nil
        do throws(APIError) {
            groups = try await service.groups()
            rooms = try await service.rooms()
            types = try await service.types(all: false)
            if let editingId {
                let detail = try await service.detail(id: editingId)
                prefill(detail)
            }
            if typeId.isEmpty { typeId = types.first?.id ?? "" }
            if groupId.isEmpty, groups.count == 1 { groupId = groups[0].id }
            loaded = true
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }

    private func prefill(_ detail: Extra.Detail) {
        let s = detail.session
        groupId = s.group.id
        if !groups.contains(where: { $0.id == s.group.id }) { groups.append(s.group) }
        date = LocalDate(iso: s.date)
        start = s.from
        end = s.to
        roomId = s.room?.id ?? ""
        if let room = s.room, !rooms.contains(where: { $0.id == room.id }) { rooms.append(room) }
        teacherId = s.teacher.id
        teacherPicked = true
        endPicked = true
        teacherName = s.teacher.name
        typeId = s.type.id
        if !types.contains(where: { $0.id == s.type.id }) { types.append(s.type) }
        note = s.note ?? ""
        // The reason of an edit is its own (each change is a new record); the add's reason is not resent.
        editable = s.editable && !s.cancelled
    }

    /// Asks the school about the current slot; an empty or incomplete form clears the check.
    func runCheck() async {
        guard let input = checkInput else {
            check = nil
            return
        }
        do throws(APIError) {
            let result = try await service.check(input)
            guard !Task.isCancelled, checkInput == input else { return }
            check = result
            // The group's teacher of that date is proposed until the person picks one.
            if office, !teacherPicked {
                let teacher = result.freeTeachers?.first(where: \.groupTeacher)
                teacherId = teacher?.id
                teacherName = teacher?.name
            }
        } catch {
            // A failed check leaves the last one; the save re-checks anyway.
        }
    }

    func pickTeacher(_ choice: Extra.TeacherChoice) {
        teacherPicked = true
        teacherId = choice.id
        teacherName = choice.name
    }

    /// A start proposes an end one hour later, until the person picks the end.
    func pickStart(_ clock: String) {
        start = clock
        guard !endPicked, let from = minutesOf(clock) else { return }
        end = from + 60 < 24 * 60 ? MbTimeLogic.text((from + 60) / 60, from % 60) : ""
    }

    func pickEnd(_ clock: String) {
        end = clock
        endPicked = true
    }

    func pickRoom(_ id: String) {
        roomId = id
    }

    func next() {
        if canContinue { step = .why }
    }

    func clearFailure() { failure = nil }

    func submit(draft: Bool = false) async {
        guard canSubmit, var input else { return }
        input.draft = draft
        submitting = true
        failure = nil
        defer { submitting = false }
        do throws(APIError) {
            if let editingId {
                outcome = .updated(try await service.edit(id: editingId, input))
            } else {
                switch try await service.add(input) {
                case .created(let session): outcome = .added(session)
                case .draft: outcome = .draft
                }
            }
        } catch {
            failure = error
            if case .problem(let problem) = error, let refused = problem.check {
                check = refused
                if refused.blocked { step = .when }
            }
        }
    }
}
