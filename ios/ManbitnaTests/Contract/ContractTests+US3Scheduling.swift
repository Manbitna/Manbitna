import Foundation
import OpenAPIRuntime
import Testing
import Scheduling003
@testable import Manbitna

private typealias Wire = Scheduling003.Components.Schemas

/// US3 (T071), scheduling: every 003 operation the staff, groups, timetable, calendar, changes and Today
/// pages call (`Pages/Staff`, `Pages/OfficeAttendance` for Today; parity P26 to P31). The reads use what
/// the demo school seeds; the writes create their own year, room, staff member, timetable or change in
/// the director's demo copy and leave the seeded records alone, so no other test depends on them.
extension ContractTests {
    // MARK: US3 staff and groups (003)

    @Test func staffAndGroupsAreRead() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let staff = try await read("listStaff") {
            try await director.api.scheduling.listStaff(
                path: .init(membershipId: membershipId), query: .init(kind: .regular)
            ).ok.body.json
        }
        let member = try #require(staff.items.first)
        let record = try await read("getStaff") {
            try await director.api.scheduling.getStaff(path: .init(membershipId: membershipId, staffId: member.id)).ok.body.json
        }
        #expect(record.id == member.id)

        let groups = try await read("listGroups(search)") {
            try await director.api.scheduling.listGroups(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        let group = try #require(groups.items.first)
        let detail = try await read("getGroup") {
            try await director.api.scheduling.getGroup(path: .init(membershipId: membershipId, groupId: group.id)).ok.body.json
        }
        #expect(detail.id == group.id)
        _ = try await read("listGroupTeachers") {
            try await director.api.scheduling.listGroupTeachers(path: .init(membershipId: membershipId, groupId: group.id)).ok.body.json
        }
        _ = try await read("listGroupEnrolments") {
            try await director.api.scheduling.listGroupEnrolments(
                path: .init(membershipId: membershipId, groupId: group.id), query: .init(includeEnded: true)
            ).ok.body.json
        }
        let roster = try await read("getGroupRoster") {
            try await director.api.scheduling.getGroupRoster(
                path: .init(membershipId: membershipId, groupId: group.id), query: .init(on: Self.isoDay())
            ).ok.body.json
        }
        #expect(roster.entries.count <= (group.capacity ?? .max))
    }

    @Test func teacherReadsTheirOwnStaffRecord() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let mine = try await read("getMyStaff") {
            try await teacher.api.scheduling.getMyStaff(path: .init(membershipId: teacher.membershipId)).ok.body.json
        }
        #expect(!mine.name.isEmpty)
    }

    @Test func directorAddsAndEndsAStaffMember() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let created = try await read("createStaff") {
            try await director.api.scheduling.createStaff(
                path: .init(membershipId: membershipId),
                body: .json(.init(person: .init(nameAr: "معلم العقد"), kind: .regular, title: "contract test", startsOn: Self.isoDay()))
            ).created.body.json
        }
        let windows = try await read("replaceStaffAvailability") {
            try await director.api.scheduling.replaceStaffAvailability(
                path: .init(membershipId: membershipId, staffId: created.id),
                body: .json(.init(windows: [.init(weekday: 1, startTime: "08:00", endTime: "12:00")]))
            ).ok.body.json
        }
        #expect(windows.count == 1)
        let ended = try await read("endStaff") {
            try await director.api.scheduling.endStaff(
                path: .init(membershipId: membershipId, staffId: created.id),
                body: .json(.init(effectiveOn: .init(value1: Self.isoDay(offset: 4)), reason: "contract test"))
            ).ok.body.json
        }
        #expect(ended.staff.id == created.id)
    }

    @Test func directorEnrolsThenTransfersAPupil() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let groups = try await read("listGroups(transfer)") {
            try await director.api.scheduling.listGroups(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        let from = try #require(groups.items.first { $0.label == "الأولى أ" } ?? groups.items.first)
        let to = try #require(groups.items.first { $0.id != from.id })
        let pupil = try await read("createStudent(group)") {
            try await director.api.students.createStudent(
                path: .init(membershipId: membershipId),
                body: .json(.init(nameAr: "تلميذ المجموعة", sex: .male, dateOfBirth: "2015-01-02", status: .applicant))
            ).created.body.json
        }
        let studentId = pupil.value1.studentId
        _ = try await read("addStudentToGroup") {
            try await director.api.scheduling.addStudentToGroup(
                path: .init(membershipId: membershipId, groupId: from.id),
                body: .json(.init(studentId: studentId, startsOn: Self.isoDay()))
            ).created.body.json
        }
        _ = try await read("transferStudent") {
            try await director.api.scheduling.transferStudent(
                path: .init(membershipId: membershipId),
                body: .json(.init(
                    studentId: studentId, fromGroupId: from.id, toGroupId: to.id, effectiveOn: Self.isoDay(offset: 1),
                    reason: "contract test"
                ))
            ).created.body.json
        }
        let enrolments = try await read("listGroupEnrolments(after)") {
            try await director.api.scheduling.listGroupEnrolments(
                path: .init(membershipId: membershipId, groupId: to.id), query: .init(includeEnded: true)
            ).ok.body.json
        }
        #expect(enrolments.contains { $0.studentId == studentId })
    }

    // MARK: US3 calendar (003)

    @Test func calendarIsReadAndExtended() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let years = try await read("listAcademicYears") {
            try await director.api.scheduling.listAcademicYears(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(!years.isEmpty)
        _ = try await read("listCalendarExceptions") {
            try await director.api.scheduling.listCalendarExceptions(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        let programmes = try await read("listProgrammes") {
            try await director.api.scheduling.listProgrammes(
                path: .init(membershipId: membershipId), query: .init(includeDisabled: true)
            ).ok.body.json
        }
        #expect(!programmes.isEmpty)
        _ = try await read("listRooms") {
            try await director.api.scheduling.listRooms(path: .init(membershipId: membershipId), query: .init(includeArchived: true)).ok.body.json
        }

        let tag = Int.random(in: 3000...9000)
        let year = try await read("createAcademicYear") {
            try await director.api.scheduling.createAcademicYear(
                path: .init(membershipId: membershipId),
                body: .json(.init(label: "\(tag)/\(tag + 1)", startsOn: "\(tag)-09-10", endsOn: "\(tag + 1)-07-10"))
            ).created.body.json
        }
        _ = try await read("createTerm") {
            try await director.api.scheduling.createTerm(
                path: .init(membershipId: membershipId, yearId: year.id),
                body: .json(.init(label: "فصل العقد", startsOn: "\(tag)-09-10", endsOn: "\(tag)-12-20"))
            ).created.body.json
        }
        _ = try await read("createProgramme") {
            try await director.api.scheduling.createProgramme(
                path: .init(membershipId: membershipId), body: .json(.init(name: "برنامج العقد \(tag)", teachingDays: [1, 2]))
            ).created.body.json
        }
        _ = try await read("draftCalendarException") {
            try await director.api.scheduling.draftCalendarException(
                path: .init(membershipId: membershipId),
                body: .json(.init(kind: .holiday, label: "عطلة العقد", startsOn: "\(tag)-10-01", endsOn: "\(tag)-10-02"))
            ).created.body.json
        }
        // A school with campuses says where the room is (003 FR-026 to FR-028).
        let campuses = try await read("listCampuses") {
            try await director.api.workspace.listCampuses(path: .init(membershipId: membershipId)).ok.body.json
        }
        let campus = try #require(campuses.first { $0.archivedAt == nil })
        let room = try await read("createRoom") {
            try await director.api.scheduling.createRoom(
                path: .init(membershipId: membershipId), body: .json(.init(name: "قاعة العقد \(tag)", campusId: campus.campusId))
            ).created.body.json
        }
        let archived = try await read("archiveRoom") {
            try await director.api.scheduling.archiveRoom(path: .init(membershipId: membershipId, roomId: room.id)).ok.body.json
        }
        #expect(archived.archived)
    }

    // MARK: US3 changes (003)

    @Test func directorDraftsPreviewsAndPublishesAChange() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let sessions = try await read("listSessions") {
            try await director.api.scheduling.listSessions(
                path: .init(membershipId: membershipId), query: .init(from: Self.isoDay(offset: 8), to: Self.isoDay(offset: 12))
            ).ok.body.json
        }
        _ = try await read("listSessionChanges") {
            try await director.api.scheduling.listSessionChanges(path: .init(membershipId: membershipId), query: .init(status: .draft)).ok.body.json
        }
        // A session a week and more ahead, on a day the school teaches.
        let target = try #require(sessions.first, "a session next week")
        let discarded = try await read("draftSessionChange(discard)") {
            try await director.api.scheduling.draftSessionChange(
                path: .init(membershipId: membershipId),
                body: .json(.init(kind: .cancel, reason: "contract test", sessionId: target.id))
            ).created.body.json
        }
        _ = try await read("discardSessionChange") {
            try await director.api.scheduling.discardSessionChange(
                path: .init(membershipId: membershipId, changeId: discarded.id)
            ).ok.body.json
        }
        let draft = try await read("draftSessionChange") {
            try await director.api.scheduling.draftSessionChange(
                path: .init(membershipId: membershipId),
                body: .json(.init(kind: .cancel, reason: "contract test", sessionId: target.id))
            ).created.body.json
        }
        let preview = try await read("previewChangesPublish") {
            try await director.api.scheduling.previewChangesPublish(
                path: .init(membershipId: membershipId), body: .json(.init(sessionChangeIds: [draft.id], calendarExceptionIds: []))
            ).ok.body.json
        }
        #expect(preview.sessions.toCancel >= 1)
        _ = try await read("publishChanges") {
            try await director.api.scheduling.publishChanges(
                path: .init(membershipId: membershipId), body: .json(.init(sessionChangeIds: [draft.id], calendarExceptionIds: []))
            ).ok.body.json
        }
    }

    // MARK: US3 timetables (003)

    @Test func timetablesAreReadAndToday() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let timetables = try await read("listTimetables") {
            try await director.api.scheduling.listTimetables(path: .init(membershipId: membershipId)).ok.body.json
        }
        let live = try #require(timetables.first { $0.status == .published })
        let detail = try await read("getTimetable") {
            try await director.api.scheduling.getTimetable(path: .init(membershipId: membershipId, timetableId: live.id)).ok.body.json
        }
        #expect(detail.value2.slots.count == live.slotCount)
        let today = try await read("getToday") {
            try await director.api.scheduling.getToday(path: .init(membershipId: membershipId), query: .init(date: Self.isoDay())).ok.body.json
        }
        #expect(today.date == Self.isoDay())
    }

    /// The editor's whole path: a draft cloned from the live timetable, a slot added, moved and removed,
    /// the checks, the preview and the publication.
    @Test func directorEditsAndPublishesATimetable() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let timetables = try await read("listTimetables(edit)") {
            try await director.api.scheduling.listTimetables(path: .init(membershipId: membershipId)).ok.body.json
        }
        let live = try #require(timetables.first { $0.status == .published })
        let groups = try await read("listGroups(edit)") {
            try await director.api.scheduling.listGroups(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        let group = try #require(groups.items.first)
        // The slot goes on a day the group's programme teaches and the school is open, never on a day
        // taken from the clock.
        let programmes = try await read("listProgrammes(edit)") {
            try await director.api.scheduling.listProgrammes(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        let weekend = try await read("getContext(edit)") {
            try await director.api.workspace.getContext(path: .init(membershipId: membershipId)).ok.body.json.settings.weekendDays
        }
        let programme = try #require(programmes.first { $0.name == group.programmeName }, "the group's programme")
        let weekday = try #require(programme.effectiveTeachingDays.first { !weekend.contains($0) }, "a teaching day")

        // A term in force when the timetable starts, so the group's term still meets it.
        let draft = try await read("createTimetable") {
            try await director.api.scheduling.createTimetable(
                path: .init(membershipId: membershipId),
                body: .json(.init(kind: .regular, label: "جدول العقد", effectiveFrom: Self.isoDay(offset: 14), cloneFromId: live.id))
            ).created.body.json
        }
        #expect(draft.status == .draft)
        let added = try await read("addTimetableSlot") {
            try await director.api.scheduling.addTimetableSlot(
                path: .init(membershipId: membershipId, timetableId: draft.id),
                body: .json(.init(groupId: group.id, weekday: weekday, startTime: "17:00", endTime: "18:00"))
            ).created.body.json
        }
        let moved = try await read("updateTimetableSlot") {
            try await director.api.scheduling.updateTimetableSlot(
                path: .init(membershipId: membershipId, slotId: added.slot.id),
                body: .json(.init(
                    revision: added.slot.revision, startTime: "17:30", endTime: "18:30",
                    teacherId: try OpenAPIValueContainer(unvalidatedValue: nil)
                ))
            ).ok.body.json
        }
        #expect(moved.slot.revision > added.slot.revision)
        _ = try await read("removeTimetableSlot") {
            try await director.api.scheduling.removeTimetableSlot(
                path: .init(membershipId: membershipId, slotId: added.slot.id), body: .json(.init(revision: moved.slot.revision))
            ).noContent
        }
        let check = try await read("checkTimetable") {
            try await director.api.scheduling.checkTimetable(path: .init(membershipId: membershipId, timetableId: draft.id)).ok.body.json
        }
        #expect(check.blocking.isEmpty)
        let preview = try await read("previewTimetablePublish") {
            try await director.api.scheduling.previewTimetablePublish(
                path: .init(membershipId: membershipId, timetableId: draft.id), body: .json(.init())
            ).ok.body.json
        }
        #expect(preview.replacesId == live.id)
        let publication = try await read("publishTimetable") {
            try await director.api.scheduling.publishTimetable(
                path: .init(membershipId: membershipId, timetableId: draft.id),
                body: .json(.init(replacesId: preview.replacesId, confirmWithdrawnOneOffs: false))
            ).ok.body.json
        }
        let found = try await read("getPublication") {
            try await director.api.scheduling.getPublication(
                path: .init(membershipId: membershipId, publicationId: publication.id)
            ).ok.body.json
        }
        #expect(found.id == publication.id)
    }
}

extension ContractFixturesTests {
    // MARK: US3 each school reads its own timetable (003, constitution II)

    @Test func eachDirectorReadsTheirOwnTimetableAndToday() async throws {
        var timetableIds: [Set<String>] = []
        for person in [FixturePerson.sidrDirector, .nourDirector] {
            let director = try await ContractHarness.shared.fixture(person)
            let membershipId = director.membershipId
            let timetables = try await read("listTimetables(\(person.email))") {
                try await director.api.scheduling.listTimetables(path: .init(membershipId: membershipId)).ok.body.json
            }
            timetableIds.append(Set(timetables.map(\.id)))
            if let live = timetables.first(where: { $0.status == .published }) {
                _ = try await read("getTimetable(\(person.email))") {
                    try await director.api.scheduling.getTimetable(
                        path: .init(membershipId: membershipId, timetableId: live.id)
                    ).ok.body.json
                }
            }
            _ = try await read("getToday(\(person.email))") {
                try await director.api.scheduling.getToday(path: .init(membershipId: membershipId), query: .init()).ok.body.json
            }
            _ = try await read("listStaff(\(person.email))") {
                try await director.api.scheduling.listStaff(path: .init(membershipId: membershipId), query: .init()).ok.body.json
            }
        }
        #expect(timetableIds[0].isDisjoint(with: timetableIds[1]), "no timetable is in both schools")
    }
}
