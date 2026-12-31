import Foundation
import OpenAPIRuntime
import Testing
import Attendance004
@testable import Manbitna

private typealias Wire = Attendance004.Components.Schemas

/// US3 (T071), absences, cover and office attendance: every 004 operation the absence, cover, settings,
/// outstanding, release and follow-up pages call (`Pages/AbsenceCover`, `Pages/OfficeAttendance`,
/// `Pages/Student/StudentCallSheet.swift`; parity P32 to P36, P40). The teacher reports in the teacher's
/// copy; the office confirms, covers and releases in the director's, on the absence and registers the demo
/// school seeds or ones this suite makes, so no other test depends on them.
extension ContractTests {
    // MARK: US3 absences (004)

    @Test func teacherReportsAndWithdrawsAnAbsence() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let membershipId = teacher.membershipId
        let start = Date().addingTimeInterval(30 * 86_400)
        let reported = try await read("reportAbsence") {
            try await teacher.api.attendance.reportAbsence(
                path: .init(membershipId: membershipId),
                body: .json(.init(startsAt: start, endsAt: start.addingTimeInterval(8 * 3600), reason: "contract test"))
            ).created.body.json
        }
        let listed = try await read("listAbsences(own)") {
            try await teacher.api.attendance.listAbsences(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        #expect(listed.items.contains { $0.id == reported.id })
        let detail = try await read("getAbsence") {
            try await teacher.api.attendance.getAbsence(path: .init(membershipId: membershipId, absenceId: reported.id)).ok.body.json
        }
        #expect(detail.id == reported.id)
        let withdrawn = try await read("withdrawAbsence") {
            try await teacher.api.attendance.withdrawAbsence(
                path: .init(membershipId: membershipId, absenceId: reported.id), body: .json(.init(reason: "contract test"))
            ).ok.body.json
        }
        #expect(withdrawn.status == .withdrawn)
    }

    @Test func officeReportsAnAbsenceOnBehalfOfATeacher() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let staff = try await read("listStaff(absence)") {
            try await director.api.scheduling.listStaff(path: .init(membershipId: membershipId), query: .init(q: nil)).ok.body.json
        }
        let teacher = try #require(staff.items.first)
        let start = Date().addingTimeInterval(45 * 86_400)
        let reported = try await read("reportAbsence(on behalf)") {
            try await director.api.attendance.reportAbsence(
                path: .init(membershipId: membershipId),
                body: .json(.init(staffId: teacher.id, startsAt: start, endsAt: start.addingTimeInterval(8 * 3600), reason: "contract test"))
            ).created.body.json
        }
        #expect(reported.onBehalf)
        let own = try await read("listAbsences(staff)") {
            try await director.api.attendance.listAbsences(
                path: .init(membershipId: membershipId), query: .init(staffId: teacher.id)
            ).ok.body.json
        }
        #expect(own.items.contains { $0.id == reported.id })
        // Entered by someone who may confirm it, it is confirmed on saving (004 FR-041).
        #expect(own.items.first { $0.id == reported.id }?.status == .confirmed)
    }

    // MARK: US3 cover (004)

    /// Confirms the reported absence the demo school seeds, then covers its first session, then changes the
    /// decision (the second decision names the first, as the desk does).
    @Test func officeConfirmsAnAbsenceAndCoversItsSession() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let absences = try await read("listAbsences") {
            try await director.api.attendance.listAbsences(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        let seeded = try #require(absences.items.first { $0.status == .reported }, "a reported absence")
        let confirmed = try await read("confirmAbsence") {
            try await director.api.attendance.confirmAbsence(path: .init(membershipId: membershipId, absenceId: seeded.id)).ok.body.json
        }
        let session = try #require(confirmed.affectedSessions?.first, "a session without its teacher")
        let desk = try await read("getCoverDesk") {
            try await director.api.attendance.getCoverDesk(
                path: .init(membershipId: membershipId), query: .init(date: session.session.sessionDate)
            ).ok.body.json
        }
        #expect(desk.items.contains { $0.session.id == session.session.id })

        let options = try await read("getCoverOptions") {
            try await director.api.attendance.getCoverOptions(
                path: .init(membershipId: membershipId, sessionId: session.session.id)
            ).ok.body.json
        }
        let substitute = try #require(options.free.first, "a free substitute")
        // The seeded absence is on Wednesday of the visit's week: from Thursday its session has started, and a late
        // decision needs a reason (004 FR-011). A reason on time is accepted too, so the test holds every day.
        let assigned = try await read("decideCover(assigned)") {
            try await director.api.attendance.decideCover(
                path: .init(membershipId: membershipId, sessionId: session.session.id),
                body: .json(.init(
                    absenceId: seeded.id, kind: .assigned, substituteStaffId: substitute.staffId, note: "contract test",
                    changeReason: "contract test"
                ))
            ).ok.body.json
        }
        #expect(assigned.kind == .assigned)
        let changed = try await read("decideCover(cancelled)") {
            try await director.api.attendance.decideCover(
                path: .init(membershipId: membershipId, sessionId: session.session.id),
                body: .json(.init(
                    absenceId: seeded.id, expectedDecisionId: assigned.id, kind: .cancelled, note: "contract test",
                    changeReason: "contract test"
                ))
            ).ok.body.json
        }
        #expect(changed.kind == .cancelled)
        let history = try await read("getCoverHistory") {
            try await director.api.attendance.getCoverHistory(
                path: .init(membershipId: membershipId, sessionId: session.session.id)
            ).ok.body.json
        }
        #expect(history.contains { $0.id == assigned.id } && history.contains { $0.id == changed.id })
    }

    // MARK: US3 office attendance (004)

    @Test func officeAttendanceSettingsRoundTrip() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let settings = try await read("getAttendanceSettings") {
            try await director.api.attendance.getAttendanceSettings(path: .init(membershipId: membershipId)).ok.body.json
        }
        let saved = try await read("updateAttendanceSettings") {
            try await director.api.attendance.updateAttendanceSettings(
                path: .init(membershipId: membershipId),
                body: .json(.init(
                    releasePolicy: settings.releasePolicy, correctionWindowTeachingDays: 2,
                    dailyCutoffTime: settings.dailyCutoffTime, sessionGraceMinutes: settings.sessionGraceMinutes
                ))
            ).ok.body.json
        }
        #expect(saved.correctionWindowTeachingDays == 2)
    }

    @Test func officeListsOutstandingRegistersAndRemindsATeacher() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        _ = try await read("listOutstandingRegisters(page)") {
            try await director.api.attendance.listOutstandingRegisters(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        let untouched = try await Self.untouchedRegisters(of: director, limit: 20)
        var reminded = false
        for sessionId in untouched where !reminded {
            do {
                _ = try await director.api.attendance.remindRegisterTeacher(
                    path: .init(membershipId: membershipId, sessionId: sessionId)
                ).accepted
                reminded = true
            } catch let failure as ClientError where (failure.underlyingError as? APIProblem)?.code == "forbidden" {
                continue // 061: a teacher on paper has no app to remind.
            }
        }
        #expect(reminded, "a register whose teacher can be reminded")
    }

    /// With office review on, a submitted register waits for the office; releasing it makes it visible to
    /// families. The director takes and sends one register in their own copy.
    @Test func officeReleasesASubmittedRegister() async throws {
        // A copy of its own: the release policy is school-wide, and other tests save the settings.
        let director = try await ContractHarness.shared.freshDemo(.director)
        let membershipId = director.membershipId
        let settings = try await read("getAttendanceSettings(release)") {
            try await director.api.attendance.getAttendanceSettings(path: .init(membershipId: membershipId)).ok.body.json
        }
        _ = try await read("updateAttendanceSettings(office_review)") {
            try await director.api.attendance.updateAttendanceSettings(
                path: .init(membershipId: membershipId), body: .json(.init(releasePolicy: .officeReview))
            ).ok.body.json
        }
        let sessionId = try #require(try await Self.untouchedRegisters(of: director, limit: 2).last, "a register to send")
        let client = Self.syncClient(token: director.token)
        let opened = try await read("getRegister(release)") {
            try await client.getRegister(path: .init(membershipId: membershipId, sessionId: sessionId)).ok.body.json
        }
        let now = WireTime.string(Date())
        let body = SyncBody(
            batchId: UUIDv7.string(), baseRevision: opened.revision,
            ops: opened.roster.map { MarkOp(opId: UUIDv7.string(), studentId: $0.studentId, mark: .present, markedAt: now) },
            submit: SubmitIntent(submittedAt: now, studentIds: opened.roster.map(\.studentId), lateReason: "contract test")
        )
        let sent = try await read("syncRegister(release)") {
            try await client.syncRegister(
                path: .init(membershipId: membershipId, sessionId: sessionId), body: .json(try LiveRegisterAPI.request(body))
            ).ok.body.json
        }
        #expect(sent.register.status == .submitted)

        let waiting = try await read("listAwaitingRelease") {
            try await director.api.attendance.listAwaitingRelease(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        #expect(waiting.contains { $0.session.id == sessionId })
        _ = try await read("releaseRegister") {
            try await director.api.attendance.releaseRegister(path: .init(membershipId: membershipId, sessionId: sessionId)).ok.body.json
        }
        _ = try await read("updateAttendanceSettings(restore)") {
            try await director.api.attendance.updateAttendanceSettings(
                path: .init(membershipId: membershipId), body: .json(.init(releasePolicy: settings.releasePolicy))
            ).ok.body.json
        }
    }

    /// Sessions of the last days whose register nobody has taken and the person may write.
    static func untouchedRegisters(of session: ContractSession, limit: Int) async throws -> [String] {
        let sessions = try await read("listSessions(untouched)") {
            try await session.api.scheduling.listSessions(
                path: .init(membershipId: session.membershipId),
                query: .init(from: isoDay(offset: -10), to: isoDay(offset: 1))
            ).ok.body.json
        }
        var found: [String] = []
        for item in sessions where found.count < limit {
            // A cancelled session (`409 session_cancelled`), a non-anchor session of a daily register
            // (`404 no_register_for_session`), or a tomorrow session across a timezone boundary
            // (`422 session_in_future`) has no writable register of its own yet.
            let register: Wire.RegisterView
            do {
                register = try await session.api.attendance.getRegister(
                    path: .init(membershipId: session.membershipId, sessionId: item.id)
                ).ok.body.json
            } catch let failure as ClientError
                where ["session_cancelled", "no_register_for_session", "session_in_future"].contains((failure.underlyingError as? APIProblem)?.code)
            {
                continue
            } catch {
                Issue.record("getRegister(untouched): \(describeFailure(error))")
                throw error
            }
            if register.status == .untouched, register.can.write { found.append(item.id) }
        }
        return found
    }

    // MARK: US3 absent pupils and the call to a guardian (004, 002)

    /// The pupil an absent-pupils test needs, made by the test (the school records no absence early in the
    /// day, so none can be relied on): the director sends a register of the last days with the first pupil
    /// absent, then reads that day's absent pupils. Takes the director's own copy: it submits a register.
    static func markOnePupilAbsent(in director: ContractSession) async throws -> (studentId: String, markId: String?) {
        let membershipId = director.membershipId
        let sessionId = try #require(try await untouchedRegisters(of: director, limit: 1).first, "a register to send")
        let client = syncClient(token: director.token)
        let opened = try await read("getRegister(absent)") {
            try await client.getRegister(path: .init(membershipId: membershipId, sessionId: sessionId)).ok.body.json
        }
        let pupil = try #require(opened.roster.first, "a pupil to mark")
        let now = WireTime.string(Date())
        let body = SyncBody(
            batchId: UUIDv7.string(), baseRevision: opened.revision,
            ops: opened.roster.enumerated().map { index, entry in
                MarkOp(opId: UUIDv7.string(), studentId: entry.studentId, mark: index == 0 ? .absent : .present, markedAt: now)
            },
            submit: SubmitIntent(submittedAt: now, studentIds: opened.roster.map(\.studentId), lateReason: "contract test")
        )
        _ = try await read("syncRegister(absent)") {
            try await client.syncRegister(
                path: .init(membershipId: membershipId, sessionId: sessionId), body: .json(try LiveRegisterAPI.request(body))
            ).ok.body.json
        }
        let absent = try await read("listAbsentPupils") {
            try await director.api.attendance.listAbsentPupils(
                path: .init(membershipId: membershipId), query: .init(date: opened.session.sessionDate)
            ).ok.body.json
        }
        let row = try #require(absent.items.first { $0.student.id == pupil.studentId }, "the pupil just marked absent")
        let markId: String? = row.markId
        return (pupil.studentId, markId)
    }


    @Test func officeFollowsUpAnAbsentPupil() async throws {
        let director = try await ContractHarness.shared.freshDemo(.director)
        let membershipId = director.membershipId
        let (studentId, markId) = try await Self.markOnePupilAbsent(in: director)
        let record = try await read("getStudent(call)") {
            try await director.api.students.getStudent(path: .init(membershipId: membershipId, studentId: studentId)).ok.body.json
        }
        #expect(record.permissions.canCall)
        let options = try await read("listContactAttempts") {
            try await director.api.attendance.listContactAttempts(
                path: .init(membershipId: membershipId, studentId: studentId)
            ).ok.body.json
        }
        let guardian = try #require(options.guardians.first, "a guardian to call")
        // The app sends the same client id again when a start is retried: the school answers `200` or `201`.
        let started = try await read("startContactAttempt") { () async throws -> Wire.ContactAttemptStarted in
            let output = try await director.api.attendance.startContactAttempt(
                path: .init(membershipId: membershipId, studentId: studentId),
                body: .json(.init(
                    clientId: UUIDv7.string(), guardianId: guardian.guardianId, attendanceMarkId: markId, purpose: .absenceFollowUp
                ))
            )
            switch output {
            case .created(let created): return try created.body.json
            case .ok(let ok): return try ok.body.json
            default: throw ContractError(description: "startContactAttempt answered an undocumented status")
            }
        }
        #expect(started.attempt.studentId == studentId)
        let recorded = try await read("recordContactOutcome") {
            try await director.api.attendance.recordContactOutcome(
                path: .init(membershipId: membershipId, attemptId: started.attempt.id), body: .json(.init(outcome: .reached))
            ).ok.body.json
        }
        #expect(recorded.outcome == .reached)
    }
}
