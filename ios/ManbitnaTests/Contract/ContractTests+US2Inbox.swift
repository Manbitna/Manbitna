import Foundation
import OpenAPIRuntime
import Testing
import Attendance004
import Inbox005
import Scheduling003
import Students002
import Workspace001
@testable import Manbitna

private typealias Wire = Inbox005.Components.Schemas

/// US2 (T058): every 005 inbox operation the app calls (`Pages/Inbox`, `Inbox/PushRegistrations.swift`)
/// and every family read (`Pages/Family`, the family home). A person's writes go to their own demo copy,
/// and each test creates what it writes to (a draft, a thread, a device) or only changes the receipts
/// of one notice, so no other test depends on them. Demo copies are separate schools: a thread that a
/// guardian starts is not in the administrator's copy, so the office thread operations run on the
/// thread the demo school seeds for the administrator.
extension ContractTests {
    // MARK: US2 inbox, guardian (005)

    @Test func guardianReadsOpensAndAcknowledgesANotice() async throws {
        let guardian = try await ContractHarness.shared.demo(.guardian)
        let membershipId = guardian.membershipId
        let page = try await read("listInboxNotices(received)") {
            try await guardian.api.inbox.listInboxNotices(
                path: .init(membershipId: membershipId), query: .init(view: .received)
            ).ok.body.json
        }
        let item = try #require(page.items.first { $0.flags.requestAcknowledgement }, "a notice that asks for an acknowledgement")
        let detail = try await read("getInboxNotice") {
            try await guardian.api.inbox.getInboxNotice(path: .init(membershipId: membershipId, noticeId: item.id)).ok.body.json
        }
        #expect(detail.item.id == item.id)
        #expect(detail.canAcknowledge)
        _ = try await read("listInboxNoticeHistory") {
            try await guardian.api.inbox.listInboxNoticeHistory(
                path: .init(membershipId: membershipId, noticeId: item.id), query: .init()
            ).ok.body.json
        }
        _ = try await read("listInboxNotices(archived)") {
            try await guardian.api.inbox.listInboxNotices(
                path: .init(membershipId: membershipId), query: .init(view: .archived)
            ).ok.body.json
        }
        let opened = try await read("openInboxNotice") {
            try await guardian.api.inbox.openInboxNotice(
                path: .init(membershipId: membershipId, noticeId: item.id),
                headers: .init(idempotencyKey: UUIDv7.string()), body: .json(.init(sequence: detail.item.sequence))
            ).ok.body.json
        }
        #expect(opened.sequence == detail.item.sequence)
        let acknowledged = try await read("acknowledgeInboxNotice") {
            try await guardian.api.inbox.acknowledgeInboxNotice(
                path: .init(membershipId: membershipId, noticeId: item.id),
                headers: .init(idempotencyKey: UUIDv7.string()), body: .json(.init(sequence: detail.item.sequence))
            ).ok.body.json
        }
        #expect(acknowledged.state == .acknowledged)
    }

    @Test func guardianTalksToTheOffice() async throws {
        // A copy of its own: a reply names the notice, and the test above changes that notice's receipts.
        let guardian = try await ContractHarness.shared.freshDemo(.guardian)
        let membershipId = guardian.membershipId
        let threads = try await read("listInboxThreads(mine)") {
            try await guardian.api.inbox.listInboxThreads(
                path: .init(membershipId: membershipId), query: .init(view: .mine)
            ).ok.body.json
        }
        let children = try #require(threads.questionChildren?.isEmpty == false ? threads.questionChildren : nil, "a child to ask about")
        let notices = try await read("listInboxNotices(reply)") {
            try await guardian.api.inbox.listInboxNotices(path: .init(membershipId: membershipId)).ok.body.json
        }
        // A reply is about a child its notice concerns, as the app offers them; the newest notice may take none.
        var about: (notice: String, children: [Wire.PersonOption])?
        for item in notices.items where about == nil {
            let detail = try await read("getInboxNotice(reply)") {
                try await guardian.api.inbox.getInboxNotice(path: .init(membershipId: membershipId, noticeId: item.id)).ok.body.json
            }
            if !detail.replyChildren.isEmpty { about = (item.id, detail.replyChildren) }
        }
        let reply = try #require(about, "a notice that takes a private reply")

        // The school keeps one thread per kind, notice and child, and the demo seeds one for one of the
        // children: a second one for that child is refused (`409`), so a thread goes to the first child
        // without one.
        func start(
            _ operation: String, about children: [Wire.PersonOption], _ input: @Sendable (Wire.PersonOption) -> Wire.ThreadInput
        ) async throws -> Wire.ThreadRef {
            for candidate in children {
                do {
                    return try await guardian.api.inbox.createInboxThread(
                        path: .init(membershipId: membershipId), headers: .init(idempotencyKey: UUIDv7.string()),
                        body: .json(input(candidate))
                    ).created.body.json
                } catch let failure as ClientError where (failure.underlyingError as? APIProblem)?.status == 409 {
                    continue
                } catch {
                    Issue.record("\(operation): \(describeFailure(error))")
                    throw error
                }
            }
            throw ContractError(description: "\(operation): every child already has such a thread")
        }
        let started = try await start("createInboxThread(notice_reply)", about: reply.children) {
            .init(kind: .noticeReply, noticeId: reply.notice, childId: $0.id, body: "contract test reply")
        }
        let enquiry = try await start("createInboxThread(office_enquiry)", about: children) {
            .init(kind: .officeEnquiry, childId: $0.id, body: "contract test enquiry")
        }
        #expect(started.id != enquiry.id)
        let posted = try await read("postInboxMessage") {
            try await guardian.api.inbox.postInboxMessage(
                path: .init(membershipId: membershipId, threadId: enquiry.id),
                headers: .init(idempotencyKey: UUIDv7.string()), body: .json(.init(body: "contract test follow-up"))
            ).created.body.json
        }
        #expect(posted.id == enquiry.id)
        let thread = try await read("getInboxThread(guardian)") {
            try await guardian.api.inbox.getInboxThread(
                path: .init(membershipId: membershipId, threadId: enquiry.id), query: .init()
            ).ok.body.json
        }
        #expect(thread.thread.id == enquiry.id)
        #expect(thread.items.contains { $0.kind == .message })
    }

    @Test func guardianNotificationPreferencesAndDevice() async throws {
        let guardian = try await ContractHarness.shared.demo(.guardian)
        let membershipId = guardian.membershipId
        let before = try await read("getInboxPreferences") {
            try await guardian.api.inbox.getInboxPreferences(path: .init(membershipId: membershipId)).ok.body.json
        }
        _ = try await read("setInboxEmailPreference") {
            try await guardian.api.inbox.setInboxEmailPreference(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(enabled: !before.emailEnabled))
            ).noContent
        }
        let after = try await read("getInboxPreferences(after)") {
            try await guardian.api.inbox.getInboxPreferences(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(after.emailEnabled == !before.emailEnabled)

        // The demo build registers a fake device (010): nothing is ever sent to it.
        let registration = try await read("registerInboxDevice(demo)") {
            try await guardian.api.inbox.registerInboxDevice(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.case4(.init(kind: "demo")))
            ).created.body.json
        }
        let registered = try await read("getInboxPreferences(device)") {
            try await guardian.api.inbox.getInboxPreferences(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(registered.pushRegistered)
        _ = try await read("revokeInboxDevice") {
            try await guardian.api.inbox.revokeInboxDevice(
                path: .init(membershipId: membershipId, registrationId: registration.registrationId),
                headers: .init(idempotencyKey: UUIDv7.string())
            ).noContent
        }
    }

    // MARK: US2 inbox, office (005)

    @Test func directorComposesPublishesAndFollowsANotice() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        for kind in [Operations.GetInboxOptions.Input.Query.KindPayload.groups, .staff] {
            let options = try await read("getInboxOptions(\(kind.rawValue))") {
                try await director.api.inbox.getInboxOptions(
                    path: .init(membershipId: membershipId), query: .init(kind: kind)
                ).ok.body.json
            }
            #expect(!options.schoolName.isEmpty)
        }

        let content = Wire.DraftContent(
            body: "contract test notice",
            selection: .init(mode: .allStaff),
            flags: .init(important: false, requestAcknowledgement: true)
        )
        let draft = try await read("createInboxDraft") {
            try await director.api.inbox.createInboxDraft(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: UUIDv7.string()), body: .json(content)
            ).created.body.json
        }
        let drafts = try await read("listInboxDrafts") {
            try await director.api.inbox.listInboxDrafts(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        #expect(drafts.items.contains { $0.id == draft.id })
        _ = try await read("getInboxDraft") {
            try await director.api.inbox.getInboxDraft(path: .init(membershipId: membershipId, draftId: draft.id)).ok.body.json
        }
        var edited = content
        edited.body = "contract test notice, edited"
        let saved = try await read("saveInboxDraft") {
            try await director.api.inbox.saveInboxDraft(
                path: .init(membershipId: membershipId, draftId: draft.id), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(expectedRevision: draft.revision, content: edited))
            ).ok.body.json
        }
        #expect(saved.revision > draft.revision)
        let preview = try await read("previewInboxAudience") {
            try await director.api.inbox.previewInboxAudience(path: .init(membershipId: membershipId, draftId: draft.id)).ok.body.json
        }
        #expect(preview.recipientCount > 0)
        let notice = try await read("publishInboxNotice") {
            try await director.api.inbox.publishInboxNotice(
                path: .init(membershipId: membershipId, draftId: draft.id), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(draftRevision: preview.draftRevision, audienceDigest: preview.audienceDigest))
            ).created.body.json
        }

        let sent = try await read("listInboxNotices(sent)") {
            try await director.api.inbox.listInboxNotices(
                path: .init(membershipId: membershipId), query: .init(view: .sent)
            ).ok.body.json
        }
        #expect(sent.items.contains { $0.id == notice.id })
        let detail = try await read("getInboxNotice(sent)") {
            try await director.api.inbox.getInboxNotice(path: .init(membershipId: membershipId, noticeId: notice.id)).ok.body.json
        }
        #expect(detail.canViewStatus == true)
        let status = try await read("listInboxRecipientStatus") {
            try await director.api.inbox.listInboxRecipientStatus(
                path: .init(membershipId: membershipId, noticeId: notice.id), query: .init()
            ).ok.body.json
        }
        #expect(status.items.count == preview.recipientCount)

        // The alert's link names the person's own membership and notice (005 delivery, 015 FR-017): the
        // locator is the membership and the recipient row, as `delivery::locator` writes it.
        let own = try #require(status.items.first { $0.role == .director }, "the director is a recipient of an all-staff notice")
        let locator = try Self.linkLocator(membershipId: membershipId, recipientId: own.id)
        let target = try await read("resolveInboxLink") {
            try await director.api.inbox.resolveInboxLink(path: .init(locator: locator)).ok.body.json
        }
        #expect(target.membershipId == membershipId)
        #expect(target.noticeId == notice.id)

        let reminder = try await read("remindInboxRecipients") {
            try await director.api.inbox.remindInboxRecipients(
                path: .init(membershipId: membershipId, noticeId: notice.id),
                headers: .init(idempotencyKey: UUIDv7.string()), body: .json(.init(sequence: notice.sequence))
            ).created.body.json
        }
        #expect(reminder.targetCount >= 0)
        let correction = try await read("correctInboxNotice") {
            try await director.api.inbox.correctInboxNotice(
                path: .init(membershipId: membershipId, noticeId: notice.id), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(
                    sequence: notice.sequence, kind: .minorCorrection, body: "contract test notice, corrected",
                    reason: "contract test", freshAcknowledgement: false
                ))
            ).created.body.json
        }
        #expect(correction.sequence > notice.sequence)
        let history = try await read("listInboxNoticeHistory(corrected)") {
            try await director.api.inbox.listInboxNoticeHistory(
                path: .init(membershipId: membershipId, noticeId: notice.id), query: .init()
            ).ok.body.json
        }
        #expect(history.items.contains { $0.kind == .minorCorrection })
        _ = try await read("archiveInboxNotice") {
            try await director.api.inbox.archiveInboxNotice(
                path: .init(membershipId: membershipId, noticeId: notice.id), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(sequence: correction.sequence, reason: "contract test"))
            ).ok.body.json
        }
    }

    @Test func directorInboxSettings() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let settings = try await read("getInboxSettings") {
            try await director.api.inbox.getInboxSettings(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(!settings.studentQuestionAges.isEmpty)
        let saved = try await read("setInboxSettings") {
            try await director.api.inbox.setInboxSettings(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: UUIDv7.string()), body: .json(settings)
            ).ok.body.json
        }
        #expect(saved.senderCorrections == settings.senderCorrections)
    }

    /// The office follow-up of a family question: the administrator is the demo school's office desk, so
    /// the thread the school seeds is in the administrator's queue. The school seeds one such thread per
    /// copy and a handed-over thread leaves the sender's queue, so each ending of it has a copy of its own.
    @Test func officeAnswersAndResolvesAThread() async throws {
        let office = try await ContractHarness.shared.freshDemo(.administrator)
        let membershipId = office.membershipId
        for view in [Operations.ListInboxThreads.Input.Query.ViewPayload.office, .handover] {
            _ = try await read("listInboxThreads(\(view.rawValue))") {
                try await office.api.inbox.listInboxThreads(path: .init(membershipId: membershipId), query: .init(view: view)).ok.body.json
            }
        }
        let mine = try await read("listInboxThreads(mine, office)") {
            try await office.api.inbox.listInboxThreads(path: .init(membershipId: membershipId), query: .init(view: .mine)).ok.body.json
        }
        let summary = try #require(mine.items.first, "the seeded family question")
        let thread = try await read("getInboxThread(office)") {
            try await office.api.inbox.getInboxThread(
                path: .init(membershipId: membershipId, threadId: summary.id), query: .init()
            ).ok.body.json
        }
        #expect(thread.thread.canResolve)
        _ = try await read("reviewInboxThread") {
            try await office.api.inbox.reviewInboxThread(
                path: .init(membershipId: membershipId, threadId: summary.id), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(reason: "contract test"))
            ).ok.body.json
        }
        _ = try await read("postInboxMessage(office)") {
            try await office.api.inbox.postInboxMessage(
                path: .init(membershipId: membershipId, threadId: summary.id), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(body: "contract test answer"))
            ).created.body.json
        }
        _ = try await read("resolveInboxThread") {
            try await office.api.inbox.resolveInboxThread(
                path: .init(membershipId: membershipId, threadId: summary.id), headers: .init(idempotencyKey: UUIDv7.string())
            ).ok.body.json
        }
    }

    @Test func officeHandsAThreadToAColleague() async throws {
        let office = try await ContractHarness.shared.freshDemo(.administrator)
        let membershipId = office.membershipId
        let mine = try await read("listInboxThreads(mine, handover)") {
            try await office.api.inbox.listInboxThreads(path: .init(membershipId: membershipId), query: .init(view: .mine)).ok.body.json
        }
        let summary = try #require(mine.items.first, "the seeded family question")
        let staff = try await read("getInboxOptions(staff, office)") {
            try await office.api.inbox.getInboxOptions(
                path: .init(membershipId: membershipId), query: .init(kind: .staff)
            ).ok.body.json
        }
        let colleague = try #require(staff.staff.first { $0.membershipId != membershipId }, "a colleague to hand the thread to")
        _ = try await read("assignInboxThread") {
            try await office.api.inbox.assignInboxThread(
                path: .init(membershipId: membershipId, threadId: summary.id), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(membershipId: colleague.membershipId))
            ).ok.body.json
        }
    }

    /// Only a teacher can write to a family (005 `teacher_contact`): the choices are the families of
    /// their groups.
    @Test func teacherWritesToAFamily() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let membershipId = teacher.membershipId
        let options = try await read("getInboxOptions(families)") {
            try await teacher.api.inbox.getInboxOptions(
                path: .init(membershipId: membershipId), query: .init(kind: .families)
            ).ok.body.json
        }
        let family = try #require(options.families.first, "a family in the teacher's groups")
        let created = try await read("createInboxThread(teacher_contact)") {
            try await teacher.api.inbox.createInboxThread(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: UUIDv7.string()),
                body: .json(.init(kind: .teacherContact, childId: family.child.id, guardianId: family.guardian.id, body: "contract test"))
            ).created.body.json
        }
        let mine = try await read("listInboxThreads(teacher)") {
            try await teacher.api.inbox.listInboxThreads(path: .init(membershipId: membershipId), query: .init(view: .mine)).ok.body.json
        }
        #expect(mine.items.contains { $0.id == created.id })
    }

    // MARK: US2 family (002, 003, 004, 001)

    @Test func guardianReadsTheirChildren() async throws {
        let guardian = try await ContractHarness.shared.demo(.guardian)
        let membershipId = guardian.membershipId
        let children = try await read("listChildren(family)") {
            try await guardian.api.workspace.listChildren(path: .init(membershipId: membershipId)).ok.body.json
        }
        let child = try #require(children.first)
        let profile = try await read("getChildProfile") {
            try await guardian.api.students.getChildProfile(
                path: .init(membershipId: membershipId, studentId: child.studentId)
            ).ok.body.json
        }
        #expect(profile.studentId == child.studentId)
        let attendance = try await read("getChildAttendance") {
            try await guardian.api.attendance.getChildAttendance(
                path: .init(membershipId: membershipId, studentId: child.studentId)
            ).ok.body.json
        }
        #expect(attendance.student.id == child.studentId)
        let sessions = try await read("listStudentSessions") {
            try await guardian.api.scheduling.listStudentSessions(
                path: .init(membershipId: membershipId, studentId: child.studentId),
                query: .init(from: Self.isoDay(), to: Self.isoDay(offset: 7))
            ).ok.body.json
        }
        #expect(sessions.allSatisfy { !$0.sessionDate.isEmpty })
        let context = try await read("getContext(family)") {
            try await guardian.api.workspace.getContext(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(context.settings.weekendDays.allSatisfy { (1...7).contains($0) }, "the week table shades the rest days")
    }

    @Test func studentReadsTheirOwnRecord() async throws {
        let student = try await ContractHarness.shared.demo(.student)
        let membershipId = student.membershipId
        let profile = try await read("getMyStudentProfile") {
            try await student.api.students.getMyStudentProfile(path: .init(membershipId: membershipId)).ok.body.json
        }
        let attendance = try await read("getMyAttendance") {
            try await student.api.attendance.getMyAttendance(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(attendance.student.id == profile.studentId)
        _ = try await read("listStudentSessions(own)") {
            try await student.api.scheduling.listStudentSessions(
                path: .init(membershipId: membershipId, studentId: profile.studentId),
                query: .init(from: Self.isoDay(), to: Self.isoDay(offset: 7))
            ).ok.body.json
        }
    }

    /// 005 alert links are `base64url(membership ‖ recipient)`, 43 characters without padding.
    private static func linkLocator(membershipId: String, recipientId: String) throws -> String {
        func bytes(_ id: String) throws -> [UInt8] {
            let uuid = try #require(UUID(uuidString: id), "\(id) is a UUID").uuid
            return withUnsafeBytes(of: uuid) { Array($0) }
        }
        let data = Data(try bytes(membershipId) + bytes(recipientId))
        return data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }
}

extension ContractFixturesTests {
    // MARK: US2 a guardian of a fixture school (the second membership of Amina, `seed ids::MEMBERSHIP_*`)

    @Test func aGuardianReadsOnlyTheirOwnChild() async throws {
        let amina = try await ContractHarness.shared.fixture(.amina)
        let guardianMembership = "01930000-0000-7000-8000-000000003003"
        let children = try await read("listChildren(amina)") {
            try await amina.api.workspace.listChildren(path: .init(membershipId: guardianMembership)).ok.body.json
        }
        let child = try #require(children.first, "a linked child")
        let profile = try await read("getChildProfile(amina)") {
            try await amina.api.students.getChildProfile(
                path: .init(membershipId: guardianMembership, studentId: child.studentId)
            ).ok.body.json
        }
        #expect(profile.studentId == child.studentId)
        let attendance = try await read("getChildAttendance(amina)") {
            try await amina.api.attendance.getChildAttendance(
                path: .init(membershipId: guardianMembership, studentId: child.studentId)
            ).ok.body.json
        }
        #expect(attendance.student.id == child.studentId)
        _ = try await read("listStudentSessions(amina)") {
            try await amina.api.scheduling.listStudentSessions(
                path: .init(membershipId: guardianMembership, studentId: child.studentId),
                query: .init(from: ContractTests.isoDay(), to: ContractTests.isoDay(offset: 7))
            ).ok.body.json
        }
        _ = try await read("listInboxNotices(amina, child)") {
            try await amina.api.inbox.listInboxNotices(
                path: .init(membershipId: guardianMembership), query: .init(childId: child.studentId, view: .received)
            ).ok.body.json
        }
        _ = try await read("getInboxPreferences(amina)") {
            try await amina.api.inbox.getInboxPreferences(path: .init(membershipId: guardianMembership)).ok.body.json
        }
    }
}
