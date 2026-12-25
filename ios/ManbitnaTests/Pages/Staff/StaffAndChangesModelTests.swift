import Foundation
import Testing
@testable import Manbitna

/// Staff (P26, P27; 003 US2 FR-005) and one-off changes (P30; 003 US5): what the models keep and send.
@MainActor
struct StaffAndChangesModelTests {
    private final class StaffScript: StaffService, @unchecked Sendable {
        private let lock = NSLock()
        private var _record: Sched.StaffRecord
        private var _replaced: [[Sched.Window]] = []

        init(record: Sched.StaffRecord) { _record = record }

        var replaced: [[Sched.Window]] { lock.withLock { _replaced } }

        func listStaff(query: String?, kind: String?, directory: Sched.StaffDirectory?) async throws -> [Sched.StaffMember] { [] }
        func staff(id: String) async throws -> Sched.StaffRecord { lock.withLock { _record } }
        func myStaff() async throws -> Sched.StaffRecord { lock.withLock { _record } }
        func createStaff(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, teaching: Bool, photo: String?, options: Sched.StaffCreationOptions) async throws -> Sched.StaffRecord {
            lock.withLock { _record }
        }

        func endStaff(id: String, effectiveOn: String, reason: String) async throws -> Sched.StaffEnd {
            Sched.StaffEnd(staff: lock.withLock { _record }, futureSessionsNeedingTeacher: 4)
        }

        func replaceAvailability(id: String, windows: [Sched.Window]) async throws -> [Sched.Window] {
            lock.withLock { _replaced.append(windows) }
            return windows
        }
    }

    private static func record(phone: String?) -> Sched.StaffRecord {
        Sched.StaffRecord(
            id: "s1", name: "Amina", kind: "regular", title: nil, startsOn: "2026-09-01", endsOn: nil, phone: phone,
            availability: [Sched.Window(weekday: 7, startTime: "08:00", endTime: "12:00")]
        )
    }

    @Test func thePhoneBlockShowsOnlyWhenTheSchoolReturnedIt() async {
        let without = StaffModel(service: StaffScript(record: Self.record(phone: nil)))
        await without.loadDetail(id: "s1")
        #expect(!without.showPhoneBlock)
        let with = StaffModel(service: StaffScript(record: Self.record(phone: "0550 12 34 56")))
        await with.loadDetail(id: "s1")
        #expect(with.showPhoneBlock)
    }

    @Test func availabilityIsEditedAsADraftAndSentWhole() async {
        let script = StaffScript(record: Self.record(phone: nil))
        let model = StaffModel(service: script)
        await model.loadDetail(id: "s1")
        #expect(!model.hasUnsavedAvailability)
        model.setAvailability([Sched.Window(weekday: 1, startTime: "14:00", endTime: "16:00")])
        #expect(model.hasUnsavedAvailability)
        model.discardAvailability()
        #expect(model.draftAvailability == [Sched.Window(weekday: 7, startTime: "08:00", endTime: "12:00")])
        model.setAvailability([Sched.Window(weekday: 1, startTime: "14:00", endTime: "16:00")])
        #expect(model.draftAvailability == [Sched.Window(weekday: 1, startTime: "14:00", endTime: "16:00")])
        #expect(script.replaced.isEmpty)
        #expect(await model.saveAvailability())
        #expect(script.replaced == [[Sched.Window(weekday: 1, startTime: "14:00", endTime: "16:00")]])
        #expect(model.notice == .availabilitySaved)
    }

    @Test func endingWorkTellsHowManyLaterSessionsNeedATeacher() async {
        let model = StaffModel(service: StaffScript(record: Self.record(phone: nil)))
        await model.loadDetail(id: "s1")
        #expect(await model.endStint(effectiveOn: "2026-12-31", reason: "Contract over"))
        #expect(model.notice == .ended(sessionsNeedingTeacher: 4))
    }

    private final class ChangesScript: ChangesService, @unchecked Sendable {
        private let lock = NSLock()
        private var _drafts: [Sched.Change] = [Sched.Change(id: "c1", kind: "cancel", reason: "Storm")]
        private var _sent: [Sched.ChangeDraft] = []
        private var _published: [([String], [String])] = []

        var sent: [Sched.ChangeDraft] { lock.withLock { _sent } }
        var published: [([String], [String])] { lock.withLock { _published } }

        func sessions(from: String, to: String) async throws -> [Sched.Session] { [] }
        func changes(draftOnly: Bool) async throws -> [Sched.Change] { lock.withLock { _drafts } }
        func exceptions(draftOnly: Bool) async throws -> [Sched.Exception] {
            [Sched.Exception(id: "e1", kind: "holiday", label: "Holiday", startsOn: "2026-12-10", endsOn: "2026-12-11", status: "draft")]
        }

        func draft(_ change: Sched.ChangeDraft) async throws -> Sched.Change {
            let created = Sched.Change(id: "c\(lock.withLock { _drafts.count + 1 })", kind: change.kind, reason: change.reason)
            lock.withLock {
                _sent.append(change)
                _drafts.append(created)
            }
            return created
        }

        func discard(changeId: String) async throws { lock.withLock { _drafts.removeAll { $0.id == changeId } } }
        func previewPublish(changeIds: [String], exceptionIds: [String]) async throws -> Sched.ChangesPreview {
            Sched.ChangesPreview(
                studentCount: 1, guardianCount: 2, created: 0, updated: 0, cancelled: changeIds.count,
                affectedFrom: "2026-12-07", affectedTo: "2026-12-14"
            )
        }

        func publish(changeIds: [String], exceptionIds: [String]) async throws {
            lock.withLock {
                _published.append((changeIds, exceptionIds))
                _drafts = []
            }
        }

        func groupChoices() async throws -> [Sched.Ref] { [] }
        func teacherChoices() async throws -> [Sched.Ref] { [] }
        func roomChoices() async throws -> [Sched.Ref] { [] }
    }

    @Test func everyDraftIsSelectedForPublishingAndPublishingSendsTheSelection() async {
        let script = ChangesScript()
        let model = ChangesModel(service: script)
        await model.load(from: "2026-12-07", to: "2026-12-14")
        #expect(model.selectedChangeIds == ["c1"])
        #expect(model.selectedExceptionIds == ["e1"])
        model.toggleException("e1")
        #expect(await model.previewPublish())
        #expect(model.preview?.cancelled == 1)
        #expect(await model.publishSelected())
        #expect(script.published.count == 1)
        #expect(script.published[0].0 == ["c1"])
        #expect(script.published[0].1.isEmpty)
        #expect(model.notice == .published)
    }

    @Test func aChangeNeedsAReasonOfThreeCharactersBeforeAnythingIsSent() async {
        let script = ChangesScript()
        let model = ChangesModel(service: script)
        await model.load(from: "2026-12-07", to: "2026-12-14")
        let short = Sched.ChangeDraft(kind: "cancel", sessionId: "x", reason: " ab ")
        #expect(!(await model.draft(short)))
        #expect(script.sent.isEmpty)
        #expect(model.failure != nil)
        let valid = Sched.ChangeDraft(kind: "cancel", sessionId: "x", reason: "Storm today")
        #expect(await model.draft(valid))
        #expect(script.sent == [valid])
        #expect(model.selectedChangeIds.contains("c2"))
    }
}
