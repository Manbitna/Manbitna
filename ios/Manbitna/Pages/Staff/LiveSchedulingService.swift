import Changes066
import Directories018
import Foundation
import OpenAPIRuntime
import Scheduling003
import Students002
import Workspace001

/// The school's scheduling API (003) and the student search of 002, for one membership. The only place
/// the staff, groups, timetable, calendar and changes pages meet the generated clients. Failures are
/// thrown as they come (`APIProblem`, transport errors) and become `APIError` in the models.
private typealias SC = Scheduling003.Components.Schemas

struct LiveSchedulingService: StaffService, GroupsService, TimetableService, ChangesService, CalendarService {
    let api: API
    let membershipId: String
    let scheduling: Scheduling003.Client
    let lessonChanges: Changes066.Client
    let students: Students002.Client
    let workspace: Workspace001.Client
    let directories: Directories018.Client

    init(api: API, membershipId: String) {
        self.api = api
        self.membershipId = membershipId
        scheduling = api.scheduling
        lessonChanges = api.lessonChanges
        students = api.students
        workspace = api.workspace
        directories = api.directories
    }

    /// A JSON `null` (nil) or string for a field that must be able to clear: no room, no teacher.
    private func nullable(_ id: String?) throws -> OpenAPIValueContainer {
        try OpenAPIValueContainer(unvalidatedValue: (id?.isEmpty ?? true) ? nil : id)
    }

    // MARK: Staff

    func listStaff(query: String?, kind: String?, directory: Sched.StaffDirectory?) async throws -> [Sched.StaffMember] {
        let page = try await scheduling.listStaff(
            path: .init(membershipId: membershipId),
            query: .init(q: query, kind: kind.flatMap(SC.StaffKind.init(rawValue:)), directory: directory.flatMap { SC.StaffDirectory(rawValue: $0.rawValue) })
        ).ok.body.json
        return page.items.map {
            .init(id: $0.id, name: $0.name, kind: $0.kind.rawValue, title: $0.title, startsOn: $0.startsOn, endsOn: $0.endsOn)
        }
    }

    func staffPage(_ q: [String: String], directory: Sched.StaffDirectory?, cursor: String?) async throws -> MbDataPage<Sched.StaffMember> {
        let page = try await scheduling.listStaff(
            path: .init(membershipId: membershipId),
            query: .init(
                q: q["q"], kind: q["kind"].flatMap(SC.StaffKind.init(rawValue:)),
                directory: directory.flatMap { SC.StaffDirectory(rawValue: $0.rawValue) }, activeOn: q["on"],
                insurance: q["insurance"].flatMap { .init(rawValue: $0) }, cursor: cursor,
                view: q["view"].flatMap { .init(rawValue: $0) }, sort: q["sort"].flatMap { .init(rawValue: $0) }
            )
        ).ok.body.json
        return MbDataPage(
            items: page.items.map {
                .init(
                    id: $0.id, name: $0.name, kind: $0.kind.rawValue, title: $0.title, startsOn: $0.startsOn, endsOn: $0.endsOn,
                    groups: ($0.currentGroups ?? []).map(\.label), insured: $0.insured, personId: $0.personId,
                    account: $0.account.flatMap { InviteAccount(state: $0.state, invitationId: $0.invitationId, role: $0.role) }
                )
            },
            nextCursor: page.nextCursor, views: (page.views ?? []).map { ($0.key, $0.count) }, total: page.total ?? page.items.count
        )
    }

    func printStaff(_ state: MbDataViewState, directory: Sched.StaffDirectory?) async throws(APIError) -> Data {
        let id = membershipId
        let body = Directories018.Components.Schemas.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            columns: state.columns.isEmpty ? nil : state.columns,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run { [directories] in
            let pdf = try await directories.printStaffSelection(
                path: .init(membershipId: id), query: .init(directory: directory.flatMap { .init(rawValue: $0.rawValue) }),
                body: .json(body)
            ).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func staff(id: String) async throws -> Sched.StaffRecord {
        try Self.mapRecord(await scheduling.getStaff(path: .init(membershipId: membershipId, staffId: id)).ok.body.json)
    }

    func myStaff() async throws -> Sched.StaffRecord {
        try Self.mapRecord(await scheduling.getMyStaff(path: .init(membershipId: membershipId)).ok.body.json)
    }

    func findStaffPersonCandidates(query: String) async throws -> [Sched.StaffPersonCandidate] {
        try await scheduling.findStaffPersonCandidates(path: .init(membershipId: membershipId), query: .init(q: query))
            .ok.body.json.items.map { .init(id: $0.personId, name: $0.name) }
    }

    func createStaff(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, teaching: Bool, photo: String?, options: Sched.StaffCreationOptions) async throws -> Sched.StaffRecord {
        guard let kind = SC.StaffKind(rawValue: kind) else { throw APIError.transport(.unrecognized) }
        let body = SC.StaffCreate(
            sendInvitation: options.sendInvitation,
            accessRole: options.accessRole.flatMap { SC.StaffCreate.AccessRolePayload(rawValue: $0) },
            submissionId: options.submissionId, teaching: teaching, personId: options.personId,
            person: options.personId == nil ? .init(nameAr: nameAr, email: options.email) : nil,
            kind: kind, title: title, startsOn: startsOn, endsOn: endsOn, photo: photo
        )
        return try Self.mapRecord(
            await scheduling.createStaff(path: .init(membershipId: membershipId), body: .json(body)).created.body.json
        )
    }

    func endStaff(id: String, effectiveOn: String, reason: String) async throws -> Sched.StaffEnd {
        let result = try await scheduling.endStaff(
            path: .init(membershipId: membershipId, staffId: id),
            body: .json(.init(effectiveOn: .init(value1: effectiveOn), reason: reason))
        ).ok.body.json
        return .init(staff: Self.mapRecord(result.staff), futureSessionsNeedingTeacher: result.futureSessionsNeedingTeacher)
    }

    func updateStaff(id: String, kind: String, title: String, startsOn: String?) async throws -> Sched.StaffRecord {
        guard let kind = SC.StaffKind(rawValue: kind) else { throw APIError.transport(.unrecognized) }
        return try Self.mapRecord(await scheduling.updateStaff(
            path: .init(membershipId: membershipId, staffId: id),
            body: .json(.init(title: title, kind: kind, startsOn: startsOn))
        ).ok.body.json)
    }

    func setStaffContact(id: String, phone: String, reason: String) async throws -> String {
        let contact = try await scheduling.setStaffContact(
            path: .init(membershipId: membershipId, staffId: id),
            body: .json(.init(phone: phone, reason: reason.isEmpty ? nil : reason))
        ).ok.body.json
        return contact.phoneDisplay ?? contact.phoneE164
    }

    func replaceAvailability(id: String, windows: [Sched.Window]) async throws -> [Sched.Window] {
        let body = SC.AvailabilityUpdate(
            windows: windows.map { .init(weekday: $0.weekday, startTime: $0.startTime, endTime: $0.endTime) }
        )
        return try await scheduling.replaceStaffAvailability(
            path: .init(membershipId: membershipId, staffId: id), body: .json(body)
        ).ok.body.json.map { .init(weekday: $0.weekday, startTime: $0.startTime, endTime: $0.endTime) }
    }

    private static func mapRecord(_ detail: SC.StaffDetail) -> Sched.StaffRecord {
        .init(
            id: detail.id, name: detail.name, kind: detail.kind.rawValue, title: detail.title,
            startsOn: detail.startsOn, endsOn: detail.endsOn,
            phone: detail.contact.map { $0.phoneDisplay ?? $0.phoneE164 },
            availability: detail.availability.map { .init(weekday: $0.weekday, startTime: $0.startTime, endTime: $0.endTime) },
            photo: detail.photo, invitationStatus: detail.invitationStatus?.rawValue, insured: detail.insured, personId: detail.personId,
            account: detail.account.flatMap { InviteAccount(state: $0.state, invitationId: $0.invitationId, role: $0.role) },
            hasAccount: detail.hasAccount ?? true,
            teaches: detail.roles?.contains("teacher") == true || !detail.assignments.isEmpty
        )
    }

    // MARK: Groups

    func listGroups(query: String?) async throws -> [Sched.Group] {
        try await scheduling.listGroups(path: .init(membershipId: membershipId), query: .init(q: query))
            .ok.body.json.items.map(Self.mapGroup)
    }

    func groupsList(_ q: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<Sched.Group> {
        try await API.run {
            let page = try await scheduling.listGroups(
                path: .init(membershipId: membershipId),
                query: .init(
                    academicYearId: q["year"], programmeId: q["programme"], q: q["q"], cursor: cursor,
                    view: q["view"].flatMap { .init(rawValue: $0) }, sort: q["sort"]
                )
            ).ok.body.json
            return MbDataPage(
                items: page.items.map(Self.mapGroup), nextCursor: page.nextCursor,
                views: (page.views ?? []).map { ($0.key, $0.count) }, total: page.total ?? page.items.count
            )
        }
    }

    func printGroups(_ state: MbDataViewState) async throws(APIError) -> Data {
        let body = SC.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = try await scheduling.printGroups(path: .init(membershipId: membershipId), body: .json(body)).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func groupFilters() async -> (programmes: [MbOption]?, years: [MbOption]?) {
        let programmes = try? await self.programmes()
        let years = try? await self.years()
        return (
            programmes?.filter(\.enabled).map { MbOption(id: $0.id, label: $0.name) },
            years?.map { MbOption(id: $0.id, label: $0.label) }
        )
    }

    func group(id: String) async throws -> Sched.Group {
        try Self.mapGroup(await scheduling.getGroup(path: .init(membershipId: membershipId, groupId: id)).ok.body.json)
    }

    func teachers(groupId: String) async throws -> [Sched.Assignment] {
        try await scheduling.listGroupTeachers(path: .init(membershipId: membershipId, groupId: groupId))
            .ok.body.json.map { .init(id: $0.id, staffId: $0.staffId, staffName: $0.staffName, startsOn: $0.startsOn, endsOn: $0.endsOn) }
    }

    func enrolments(groupId: String) async throws -> [Sched.Enrolment] {
        try await scheduling.listGroupEnrolments(
            path: .init(membershipId: membershipId, groupId: groupId), query: .init(includeEnded: true)
        ).ok.body.json.map {
            .init(id: $0.id, studentId: $0.studentId, studentName: $0.studentName, startsOn: $0.startsOn, endsOn: $0.endsOn)
        }
    }

    func roster(groupId: String, on: String?) async throws -> Sched.Roster {
        let roster = try await scheduling.getGroupRoster(
            path: .init(membershipId: membershipId, groupId: groupId), query: .init(on: on)
        ).ok.body.json
        return .init(on: roster.on, entries: roster.entries.map { .init(id: $0.studentId, name: $0.name) })
    }

    func classRoster(groupId: String, view: String, query: String) async throws -> Sched.ClassRoster {
        let roster = try await scheduling.getGroupRoster(
            path: .init(membershipId: membershipId, groupId: groupId), query: .init(view: view, q: query.isEmpty ? nil : query)
        ).ok.body.json
        return .init(
            pupils: roster.entries.map {
                .init(id: $0.studentId, name: $0.name, absence: $0.absence ?? "", memorization: $0.memorization ?? "")
            },
            views: Dictionary(uniqueKeysWithValues: (roster.views ?? []).map { ($0.key, $0.count) })
        )
    }

    func printClasses(groupId: String?, state: MbDataViewState) async throws(APIError) -> Data {
        let body = SC.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = if let groupId {
                try await scheduling.printGroupRoster(path: .init(membershipId: membershipId, groupId: groupId), body: .json(body)).ok.body.pdf
            } else {
                try await scheduling.printGroups(path: .init(membershipId: membershipId), body: .json(body)).ok.body.pdf
            }
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func browseRoster(groupId: String, query q: [String: String]) async throws(APIError) -> MbDataPage<Sched.RosterRow> {
        try await API.run {
            let roster = try await scheduling.getGroupRoster(
                path: .init(membershipId: membershipId, groupId: groupId),
                query: .init(view: q["view"] ?? "current", q: q["q"], on: q["on"])
            ).ok.body.json
            let rows = roster.entries.map {
                Sched.RosterRow(
                    studentId: $0.studentId, name: $0.name, enrolmentId: $0.enrolmentId, endsOn: $0.endsOn,
                    dateOfBirth: $0.dateOfBirth, status: $0.status?.rawValue,
                    guardianName: $0.primaryGuardian?.name, relationship: $0.primaryGuardian?.relationship,
                    guardianId: $0.primaryGuardian?.guardianId
                )
            }
            return MbDataPage(items: rows, views: (roster.views ?? []).map { ($0.key, $0.count) }, total: roster.total ?? rows.count)
        }
    }

    func printRoster(groupId: String, state: MbDataViewState) async throws(APIError) -> Data {
        let body = SC.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, filters: .init(additionalProperties: state.filters),
            ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = try await scheduling.printGroupRoster(
                path: .init(membershipId: membershipId, groupId: groupId), body: .json(body)
            ).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func endEnrolment(id: String, effectiveOn: String, reason: String) async throws {
        _ = try await scheduling.endGroupEnrolment(
            path: .init(membershipId: membershipId, enrolmentId: id), body: .json(.init(effectiveOn: .init(value1: effectiveOn), reason: reason))
        ).ok
    }

    func addStudents(groupId: String, studentIds: [String], startsOn: String, capacityOverrideReason: String?) async throws -> Sched.Placement {
        let placed = try await scheduling.addStudentsToGroup(
            path: .init(membershipId: membershipId),
            body: .json(.init(groupId: groupId, studentIds: studentIds, startsOn: startsOn, capacityOverrideReason: capacityOverrideReason))
        ).created.body.json
        return .init(added: placed.added, already: placed.already)
    }

    func transferStudent(
        studentId: String, from: String, to: String, effectiveOn: String, reason: String, capacityOverrideReason: String?
    ) async throws {
        _ = try await scheduling.transferStudent(
            path: .init(membershipId: membershipId),
            body: .json(.init(
                studentId: studentId, fromGroupId: from, toGroupId: to, effectiveOn: effectiveOn, reason: reason,
                capacityOverrideReason: capacityOverrideReason
            ))
        ).created
    }

    /// Enrolled students matching the text, as `name · school number` (002 `listStudents`).
    func searchStudents(_ query: String) async throws -> [Sched.Ref] {
        let page = try await students.listStudents(
            path: .init(membershipId: membershipId), query: .init(q: query, status: [.enrolled], limit: 25)
        ).ok.body.json
        return page.items.map {
            let name = $0.nameAr ?? $0.nameLatin ?? $0.schoolNumber
            return .init(id: $0.studentId, name: "\(name) · \(isolate($0.schoolNumber))")
        }
    }

    private static func mapGroup(_ group: SC.Group) -> Sched.Group {
        .init(
            id: group.id, label: group.label, programmeName: group.programmeName ?? "", termLabel: group.termLabel ?? "",
            academicYearLabel: group.academicYearLabel ?? "",
            capacity: group.capacity, studentCount: group.studentCount, archived: group.archived,
            teachers: (group.teachers ?? []).map(\.name).joined(separator: "، ")
        )
    }

    // MARK: Timetables

    func listTimetables() async throws -> [Sched.Timetable] {
        try await scheduling.listTimetables(path: .init(membershipId: membershipId)).ok.body.json.map(Self.mapTimetable)
    }

    func timetable(id: String) async throws -> Sched.TimetableDetail {
        let detail = try await scheduling.getTimetable(path: .init(membershipId: membershipId, timetableId: id)).ok.body.json
        return .init(
            summary: Self.mapTimetable(detail.value1), slots: detail.value2.slots.map(Self.mapSlot),
            weekOrder: detail.value2.weekOrder
        )
    }

    func createTimetable(kind: String, label: String, effectiveFrom: String, effectiveTo: String?, cloneFromId: String?) async throws -> Sched.Timetable {
        guard let kind = SC.TimetableKind(rawValue: kind) else { throw APIError.transport(.unrecognized) }
        let body = SC.TimetableCreate(
            kind: kind, label: label, effectiveFrom: effectiveFrom, effectiveTo: effectiveTo, cloneFromId: cloneFromId
        )
        return try Self.mapTimetable(
            await scheduling.createTimetable(path: .init(membershipId: membershipId), body: .json(body)).created.body.json
        )
    }

    func addSlot(
        timetableId: String, groupId: String, weekday: Int, startTime: String, endTime: String, teacherId: String?, roomId: String?
    ) async throws -> Sched.SavedSlot {
        let body = SC.SlotInput(
            groupId: groupId, weekday: weekday, startTime: startTime, endTime: endTime,
            teacherId: teacherId.flatMap { $0.isEmpty ? nil : $0 }, roomId: roomId.flatMap { $0.isEmpty ? nil : $0 }
        )
        let result = try await scheduling.addTimetableSlot(
            path: .init(membershipId: membershipId, timetableId: timetableId), body: .json(body)
        ).created.body.json
        return .init(slot: Self.mapSlot(result.slot), warnings: result.warnings.map(Self.mapWarning))
    }

    func updateSlot(
        slotId: String, revision: Int, weekday: Int, startTime: String, endTime: String, teacherId: String?, roomId: String?
    ) async throws -> Sched.SavedSlot {
        let body = SC.SlotUpdate(
            revision: revision, weekday: weekday, startTime: startTime, endTime: endTime,
            teacherId: try nullable(teacherId), roomId: try nullable(roomId)
        )
        let result = try await scheduling.updateTimetableSlot(
            path: .init(membershipId: membershipId, slotId: slotId), body: .json(body)
        ).ok.body.json
        return .init(slot: Self.mapSlot(result.slot), warnings: result.warnings.map(Self.mapWarning))
    }

    func removeSlot(slotId: String, revision: Int) async throws {
        _ = try await scheduling.removeTimetableSlot(
            path: .init(membershipId: membershipId, slotId: slotId), body: .json(.init(revision: revision))
        ).noContent
    }

    func check(timetableId: String) async throws -> Sched.Check {
        let result = try await scheduling.checkTimetable(path: .init(membershipId: membershipId, timetableId: timetableId)).ok.body.json
        return .init(blocking: result.blocking.map(Self.mapClash), warnings: result.warnings.map(Self.mapWarning))
    }

    func previewPublish(timetableId: String) async throws -> Sched.Preview {
        let preview = try await scheduling.previewTimetablePublish(
            path: .init(membershipId: membershipId, timetableId: timetableId), body: .json(.init())
        ).ok.body.json
        return .init(
            replacesId: preview.replacesId, studentCount: preview.studentCount, guardianCount: preview.guardianCount,
            orphanedOneOffs: preview.sessions.orphanedOneOffs, blocking: preview.blocking.map(Self.mapClash),
            warnings: preview.warnings.map(Self.mapWarning)
        )
    }

    func publish(timetableId: String, replacesId: String?, confirmWithdrawnOneOffs: Bool) async throws -> Sched.Publication {
        Self.mapPublication(try await scheduling.publishTimetable(
            path: .init(membershipId: membershipId, timetableId: timetableId),
            body: .json(.init(replacesId: replacesId, confirmWithdrawnOneOffs: confirmWithdrawnOneOffs))
        ).ok.body.json)
    }

    func publication(id: String) async throws -> Sched.Publication {
        Self.mapPublication(try await scheduling.getPublication(path: .init(membershipId: membershipId, publicationId: id)).ok.body.json)
    }

    /// The school's weekly rest days (001 display settings), to shade them in a week table.
    func weekendDays() async throws -> [Int] {
        try await workspace.getContext(path: .init(membershipId: membershipId)).ok.body.json.settings.weekendDays
    }

    func groupChoices() async throws -> [Sched.Ref] {
        try await scheduling.listGroups(path: .init(membershipId: membershipId)).ok.body.json.items.map { .init(id: $0.id, name: $0.label) }
    }

    func slotChoices() async throws -> SlotChoices {
        // The two directories of 018 FR-002 are complementary.
        func staff(_ directory: SC.StaffDirectory) async throws -> [Sched.Ref] {
            try await scheduling.listStaff(path: .init(membershipId: membershipId), query: .init(directory: directory))
                .ok.body.json.items.map { .init(id: $0.id, name: $0.name) }
        }
        let rooms = try await scheduling.listRooms(path: .init(membershipId: membershipId)).ok.body.json
        return SlotChoices(
            teachers: try await staff(.teachers), others: try await staff(.employees), rooms: rooms.map { .init(id: $0.id, name: $0.name) }
        )
    }

    private static func mapTimetable(_ item: SC.Timetable) -> Sched.Timetable {
        .init(
            id: item.id, kind: item.kind.rawValue, label: item.label, status: item.status.rawValue,
            effectiveFrom: item.effectiveFrom, effectiveTo: item.effectiveTo, slotCount: item.slotCount, publishedAt: item.publishedAt.map { "\($0)" }
        )
    }

    private static func mapSlot(_ slot: SC.Slot) -> Sched.Slot {
        .init(
            id: slot.id, groupId: slot.groupId, groupLabel: slot.groupLabel ?? "", weekday: slot.weekday,
            startTime: slot.startTime, endTime: slot.endTime, teacherId: slot.teacherId, teacherName: slot.teacherName,
            roomId: slot.roomId, roomName: slot.roomName, revision: slot.revision
        )
    }

    private static func mapClash(_ clash: SC.Clash) -> Sched.Clash {
        .init(resourceName: clash.resourceName, groupLabel: clash.groupLabel, startTime: clash.startTime, endTime: clash.endTime)
    }

    private static func mapWarning(_ warning: SC.Warning) -> Sched.Warning {
        .init(code: warning.code.rawValue, message: warning.message, slotIds: warning.slotIds ?? [])
    }

    private static func mapPublication(_ publication: SC.Publication) -> Sched.Publication {
        .init(
            id: publication.id, done: publication.materialisation.state == .done, affectedFrom: publication.affectedFrom,
            materialisedUntil: publication.materialisation.until
        )
    }

    // MARK: Changes

    func sessions(from: String, to: String) async throws -> [Sched.Session] {
        try await scheduling.listSessions(path: .init(membershipId: membershipId), query: .init(from: from, to: to))
            .ok.body.json.map {
                .init(
                    id: $0.id, groupId: $0.group.id, groupLabel: $0.group.label, date: $0.sessionDate,
                    startTime: $0.startTime, endTime: $0.endTime, roomId: $0.room?.id, roomName: $0.room?.name,
                    teacherId: $0.teacher?.id, teacherName: $0.cover?.name ?? $0.teacher?.name,
                    cancelled: $0.status == .cancelled, extra: $0.extraSession.map { ExtraMark(type: $0._type, note: $0.note) },
                    teacherLeft: $0.needsTeacher == .teacherEnded
                )
            }
    }

    func changes(draftOnly: Bool) async throws -> [Sched.Change] {
        try await scheduling.listSessionChanges(path: .init(membershipId: membershipId), query: .init(status: draftOnly ? .draft : nil))
            .ok.body.json.items.map { .init(id: $0.id, kind: $0.kind.rawValue, reason: $0.reason) }
    }

    func exceptions(draftOnly: Bool) async throws -> [Sched.Exception] {
        try await scheduling.listCalendarExceptions(path: .init(membershipId: membershipId), query: .init(status: draftOnly ? .draft : nil))
            .ok.body.json.map(Self.mapException)
    }

    func draft(_ change: Sched.ChangeDraft) async throws -> Sched.Change {
        guard let kind = SC.ChangeKind(rawValue: change.kind) else { throw APIError.transport(.unrecognized) }
        let body = SC.SessionChangeCreate(
            kind: kind, reason: change.reason, sessionId: change.sessionId.flatMap { $0.isEmpty ? nil : $0 },
            roomId: try change.roomId.map(nullable), startTime: change.startTime.flatMap { $0.isEmpty ? nil : $0 },
            endTime: change.endTime.flatMap { $0.isEmpty ? nil : $0 }, teacherId: try change.teacherId.map(nullable),
            groupId: change.groupId.flatMap { $0.isEmpty ? nil : $0 }, sessionDate: change.sessionDate.flatMap { $0.isEmpty ? nil : $0 }
        )
        let created = try await scheduling.draftSessionChange(path: .init(membershipId: membershipId), body: .json(body)).created.body.json
        return .init(id: created.id, kind: created.kind.rawValue, reason: created.reason)
    }

    func discard(changeId: String) async throws {
        _ = try await scheduling.discardSessionChange(path: .init(membershipId: membershipId, changeId: changeId)).ok
    }

    func previewPublish(changeIds: [String], exceptionIds: [String]) async throws -> Sched.ChangesPreview {
        let preview = try await scheduling.previewChangesPublish(
            path: .init(membershipId: membershipId),
            body: .json(.init(sessionChangeIds: changeIds, calendarExceptionIds: exceptionIds))
        ).ok.body.json
        return .init(
            studentCount: preview.studentCount, guardianCount: preview.guardianCount, created: preview.sessions.toCreate,
            updated: preview.sessions.toUpdate, cancelled: preview.sessions.toCancel,
            affectedFrom: preview.affectedFrom, affectedTo: preview.affectedTo
        )
    }

    func publish(changeIds: [String], exceptionIds: [String], notifyFamilies: Bool) async throws {
        _ = try await scheduling.publishChanges(
            path: .init(membershipId: membershipId),
            body: .json(.init(sessionChangeIds: changeIds, calendarExceptionIds: exceptionIds, notifyFamilies: notifyFamilies))
        ).ok
    }

    private static func mapException(_ item: SC.CalendarException) -> Sched.Exception {
        .init(id: item.id, kind: item.kind.rawValue, label: item.label, startsOn: item.startsOn, endsOn: item.endsOn, status: item.status.rawValue)
    }

    // MARK: Calendar

    func years() async throws -> [Sched.Year] {
        try await scheduling.listAcademicYears(path: .init(membershipId: membershipId)).ok.body.json.map { year in
            .init(
                id: year.id, label: year.label, startsOn: year.startsOn, endsOn: year.endsOn,
                terms: year.terms.map { .init(id: $0.id, label: $0.label, startsOn: $0.startsOn, endsOn: $0.endsOn) }
            )
        }
    }

    func exceptions() async throws -> [Sched.Exception] {
        try await exceptions(draftOnly: false)
    }

    func programmes() async throws -> [Sched.Programme] {
        try await scheduling.listProgrammes(path: .init(membershipId: membershipId), query: .init(includeDisabled: true))
            .ok.body.json.map {
                .init(id: $0.id, name: $0.name, teachingDays: $0.teachingDays, effectiveTeachingDays: $0.effectiveTeachingDays, enabled: $0.enabled)
            }
    }

    func rooms() async throws -> [Sched.Room] {
        try await scheduling.listRooms(path: .init(membershipId: membershipId), query: .init(includeArchived: true))
            .ok.body.json.map { .init(id: $0.id, name: $0.name, archived: $0.archived, futureSessions: $0.futureSessions ?? 0) }
    }

    func createYear(label: String, startsOn: String, endsOn: String) async throws {
        _ = try await scheduling.createAcademicYear(
            path: .init(membershipId: membershipId), body: .json(.init(label: label, startsOn: startsOn, endsOn: endsOn))
        ).created
    }

    func createTerm(yearId: String, label: String, startsOn: String, endsOn: String) async throws {
        _ = try await scheduling.createTerm(
            path: .init(membershipId: membershipId, yearId: yearId), body: .json(.init(label: label, startsOn: startsOn, endsOn: endsOn))
        ).created
    }

    func draftException(kind: String, label: String, startsOn: String, endsOn: String) async throws {
        guard let kind = SC.CalendarExceptionInput.KindPayload(rawValue: kind) else { throw APIError.transport(.unrecognized) }
        _ = try await scheduling.draftCalendarException(
            path: .init(membershipId: membershipId), body: .json(.init(kind: kind, label: label, startsOn: startsOn, endsOn: endsOn))
        ).created
    }

    func createProgramme(name: String, teachingDays: [Int]?) async throws {
        _ = try await scheduling.createProgramme(
            path: .init(membershipId: membershipId), body: .json(.init(name: name, teachingDays: teachingDays))
        ).created
    }

    func campuses() async -> [Sched.Ref] {
        let read = try? await workspace.listCampuses(path: .init(membershipId: membershipId)).ok.body.json
        return (read ?? []).filter { $0.archivedAt == nil }.map { .init(id: $0.campusId, name: $0.name) }
    }

    func createRoom(name: String, campusId: String?) async throws {
        _ = try await scheduling.createRoom(path: .init(membershipId: membershipId), body: .json(.init(name: name, campusId: campusId))).created
    }

    func archiveRoom(id: String) async throws {
        _ = try await scheduling.archiveRoom(path: .init(membershipId: membershipId, roomId: id)).ok
    }
}
