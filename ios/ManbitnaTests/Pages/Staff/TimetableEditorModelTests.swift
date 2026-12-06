import Foundation
import Testing
@testable import Manbitna

/// The timetable editor of P29 (003 US4; 013 FR-001..FR-007; 015 FR-005, FR-033): draft slots by weekday in
/// the school's week order, the slot sheet, the publish preview and the publication's progress. Every rule
/// is the school's; these tests pin what the model sends and keeps.
@MainActor
struct TimetableEditorModelTests {
    private final class Script: TimetableService, @unchecked Sendable {
        private let lock = NSLock()
        private var _detail: Sched.TimetableDetail
        private var _slotFailure: APIError?
        private var _publications: [Sched.Publication] = []
        private var _calls: [String] = []
        private var _published: [(String?, Bool)] = []

        init(detail: Sched.TimetableDetail) { _detail = detail }

        var published: [(String?, Bool)] { lock.withLock { _published } }
        var log: [String] { lock.withLock { _calls } }

        func configure(slotFailure: APIError? = nil, publications: [Sched.Publication] = []) {
            lock.withLock {
                _slotFailure = slotFailure
                _publications = publications
            }
        }

        private func record(_ call: String) { lock.withLock { _calls.append(call) } }

        func listTimetables() async throws -> [Sched.Timetable] { [lock.withLock { _detail.summary }] }
        func timetable(id: String) async throws -> Sched.TimetableDetail { lock.withLock { _detail } }
        func createTimetable(kind: String, label: String, effectiveFrom: String, effectiveTo: String?, cloneFromId: String?) async throws -> Sched.Timetable {
            lock.withLock { _detail.summary }
        }

        func addSlot(
            timetableId: String, groupId: String, weekday: Int, startTime: String, endTime: String, teacherId: String?, roomId: String?
        ) async throws -> Sched.SavedSlot {
            record("add \(weekday) \(startTime)-\(endTime) \(teacherId ?? "-") \(roomId ?? "-")")
            if let failure = lock.withLock({ _slotFailure }) { throw failure }
            let slot = Sched.Slot(
                id: "new", groupId: groupId, groupLabel: "G", weekday: weekday, startTime: startTime, endTime: endTime,
                teacherId: teacherId, teacherName: nil, roomId: roomId, roomName: nil, revision: 1
            )
            lock.withLock { _detail.slots.append(slot) }
            return Sched.SavedSlot(slot: slot, warnings: [Sched.Warning(code: "no_room", message: "no room")])
        }

        func updateSlot(
            slotId: String, revision: Int, weekday: Int, startTime: String, endTime: String, teacherId: String?, roomId: String?
        ) async throws -> Sched.SavedSlot {
            record("update \(slotId) r\(revision) \(weekday) \(startTime)-\(endTime)")
            return lock.withLock {
                let index = _detail.slots.firstIndex { $0.id == slotId } ?? 0
                _detail.slots[index].startTime = startTime
                _detail.slots[index].endTime = endTime
                _detail.slots[index].revision += 1
                return Sched.SavedSlot(slot: _detail.slots[index], warnings: [])
            }
        }

        func removeSlot(slotId: String, revision: Int) async throws {
            record("remove \(slotId) r\(revision)")
            lock.withLock { _detail.slots.removeAll { $0.id == slotId } }
        }

        func check(timetableId: String) async throws -> Sched.Check { Sched.Check(blocking: [], warnings: []) }

        func previewPublish(timetableId: String) async throws -> Sched.Preview {
            Sched.Preview(replacesId: "old", studentCount: 3, guardianCount: 4, orphanedOneOffs: 2, blocking: [], warnings: [])
        }

        func publish(timetableId: String, replacesId: String?, confirmWithdrawnOneOffs: Bool) async throws -> Sched.Publication {
            lock.withLock { _published.append((replacesId, confirmWithdrawnOneOffs)) }
            return Sched.Publication(id: "p1", done: false, affectedFrom: "2026-12-07", materialisedUntil: nil)
        }

        func publication(id: String) async throws -> Sched.Publication {
            lock.withLock {
                _publications.isEmpty
                    ? Sched.Publication(id: id, done: true, affectedFrom: nil, materialisedUntil: nil)
                    : _publications.removeFirst()
            }
        }

        func weekendDays() async throws -> [Int] { [5, 6] }
        func groupChoices() async throws -> [Sched.Ref] { [Sched.Ref(id: "g1", name: "G")] }
        func teacherChoices() async throws -> [Sched.Ref] { [] }
        func roomChoices() async throws -> [Sched.Ref] { [] }
    }

    private static func slot(_ id: String, _ weekday: Int, _ start: String, _ end: String) -> Sched.Slot {
        Sched.Slot(
            id: id, groupId: "g1", groupLabel: "Group \(id)", weekday: weekday, startTime: start, endTime: end,
            teacherId: nil, teacherName: nil, roomId: nil, roomName: nil, revision: 1
        )
    }

    private static func draft(status: String = "draft") -> Sched.TimetableDetail {
        Sched.TimetableDetail(
            summary: Sched.Timetable(
                id: "t1", kind: "regular", label: "Autumn", status: status, effectiveFrom: "2026-12-07", effectiveTo: nil, slotCount: 3
            ),
            slots: [slot("b", 7, "10:00", "11:00"), slot("a", 7, "08:00", "09:00"), slot("c", 1, "08:00", "09:00")],
            weekOrder: [7, 1, 2, 3, 4, 5, 6]
        )
    }

    private func opened(_ script: Script) async -> TimetableEditorModel {
        let model = TimetableEditorModel(service: script)
        await model.loadChoices()
        await model.open(id: "t1")
        return model
    }

    @Test func opensOnTheFirstDayOfTheSchoolWeekWithItsSlotsInTimeOrderAndGaps() async {
        let model = await opened(Script(detail: Self.draft()))
        #expect(model.selectedWeekday == 7)
        #expect(model.slotsForSelectedDay.map(\.id) == ["a", "b"])
        #expect(model.gapsForSelectedDay == [TimetableEditorModel.Gap(startTime: "09:00", endTime: "10:00")])
        #expect(model.isDraft)
        #expect(model.weekendDays == [5, 6])
        model.selectWeekday(1)
        #expect(model.slotsForSelectedDay.map(\.id) == ["c"])
        #expect(model.gapsForSelectedDay.isEmpty)
    }

    @Test func aPublishedTimetableIsNotEditable() async {
        let model = await opened(Script(detail: Self.draft(status: "published")))
        #expect(!model.isDraft)
    }

    @Test func fiveMinuteStepsSnapAndStayInTheDay() {
        #expect(TimetableEditorModel.stepFiveMinutes("08:00", by: 5) == "08:05")
        #expect(TimetableEditorModel.stepFiveMinutes("08:03", by: 5) == "08:05")
        #expect(TimetableEditorModel.stepFiveMinutes("09:55", by: 5) == "10:00")
        #expect(TimetableEditorModel.stepFiveMinutes("06:00", by: -5) == "06:00")
        #expect(TimetableEditorModel.stepFiveMinutes("22:00", by: 5) == "22:00")
        #expect(TimetableEditorModel.stepFiveMinutes("nonsense", by: 5) == "08:05")
    }

    @Test func aNewSlotGoesToTheSelectedDayAndTheSheetCloses() async {
        let script = Script(detail: Self.draft())
        let model = await opened(script)
        model.selectWeekday(2)
        model.openNewSlotSheet()
        #expect(model.slotSheetOpen)
        let saved = await model.saveSlot(groupId: "g1", startTime: "13:00", endTime: "14:00", teacherId: nil, roomId: "r1")
        #expect(saved)
        #expect(script.log == ["add 2 13:00-14:00 - r1"])
        #expect(!model.slotSheetOpen)
        #expect(model.slotsForSelectedDay.map(\.id) == ["new"])
        #expect(model.lastSlotWarnings.map(\.code) == ["no_room"])
    }

    @Test func editingASlotSendsItsRevisionAndRemovingItDoesToo() async {
        let script = Script(detail: Self.draft())
        let model = await opened(script)
        let existing = model.slotsForSelectedDay[0]
        model.openEditSlotSheet(existing)
        await model.saveSlot(groupId: existing.groupId, startTime: "08:05", endTime: "09:05", teacherId: nil, roomId: nil)
        #expect(script.log == ["update a r1 7 08:05-09:05"])
        let changed = model.slotsForSelectedDay[0]
        #expect(changed.revision == 2)
        model.openEditSlotSheet(changed)
        #expect(await model.removeEditingSlot())
        #expect(script.log.last == "remove a r2")
        #expect(model.slotsForSelectedDay.map(\.id) == ["b"])
    }

    @Test func aRefusedSlotStaysInTheSheetWithTheSchoolsFieldMessages() async {
        let script = Script(detail: Self.draft())
        let refusal = APIProblem(status: 422, code: "slot_clash", title: "Clash", errors: ["start_time": "clash"])
        script.configure(slotFailure: .problem(refusal))
        let model = await opened(script)
        model.openNewSlotSheet()
        let saved = await model.saveSlot(groupId: "g1", startTime: "08:00", endTime: "09:00", teacherId: nil, roomId: nil)
        #expect(!saved)
        #expect(model.slotSheetOpen)
        #expect(model.slotFailure == .problem(refusal))
        #expect(model.detail?.slots.count == 3)
        model.closeSlotSheet()
        #expect(model.slotFailure == nil)
    }

    @Test func publishingSendsTheReplacedVersionAndTheConfirmationAndWatchesTheProgress() async {
        let script = Script(detail: Self.draft())
        script.configure(publications: [Sched.Publication(id: "p1", done: false, affectedFrom: nil, materialisedUntil: "2026-12-21")])
        let model = await opened(script)
        #expect(await model.loadPreview())
        #expect(model.preview?.orphanedOneOffs == 2)
        #expect(await model.publish(confirmWithdrawnOneOffs: true))
        #expect(script.published.count == 1)
        #expect(script.published[0].0 == "old")
        #expect(script.published[0].1)
        #expect(model.preview == nil)
        #expect(model.publication?.done == false)
        await model.watchPublication(every: .milliseconds(1), attempts: 5)
        #expect(model.publication?.done == true)
    }

    @Test func lessonsFollowTheSchoolsWeekOrderAndLeaveOutWhatCannotBePlaced() {
        let slots = [
            Self.slot("a", 7, "08:00", "09:00"),
            Self.slot("b", 2, "13:30", "14:30"),
            Self.slot("bad-time", 2, "8h", "9h"),
            Self.slot("off-week", 9, "08:00", "09:00"),
        ]
        let lessons = TimetableEditorModel.lessons(slots: slots, weekOrder: [7, 1, 2], digits: SchoolDigits(arabicIndic: true))
        #expect(lessons.map(\.id) == ["a", "b"])
        #expect(lessons.map(\.dayIndex) == [0, 2])
        #expect(lessons[1].startMinute == 810)
        #expect(lessons[1].endMinute == 870)
        #expect(lessons[0].timeLabel == "٠٨:٠٠–٠٩:٠٠")
    }
}
