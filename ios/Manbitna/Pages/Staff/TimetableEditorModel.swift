import Foundation
import Observation

/// Port of Android `TimetableEditorViewModel`: the timetable versions, one version with its slots by
/// weekday in the school's week order, the draft editor (a time-ordered day list with its gaps and a
/// slot sheet in five-minute steps; no dragging on a phone), the check, the publish preview and the
/// publication's progress. Every rule (clashes, availability, terms, one-offs) is the school's: the
/// model only sends and shows what comes back (015 FR-005, FR-033).
@Observable @MainActor
final class TimetableEditorModel: Failing {
    /// A free stretch between two consecutive slots of a day.
    struct Gap: Equatable {
        var startTime: String
        var endTime: String
    }

    var loading = false
    var failure: APIError?
    private(set) var versions: [Sched.Timetable] = []
    private(set) var versionsAnswered = false
    private(set) var detail: Sched.TimetableDetail?
    private(set) var selectedWeekday = 7
    private(set) var check: Sched.Check?
    private(set) var slotSheetOpen = false
    private(set) var editingSlot: Sched.Slot?
    /// The school's refusal of the slot being saved, shown in the sheet beside the fields.
    private(set) var slotFailure: APIError?
    private(set) var lastSlotWarnings: [Sched.Warning] = []
    private(set) var preview: Sched.Preview?
    private(set) var publication: Sched.Publication?
    private(set) var weekendDays: [Int] = []
    private(set) var groups: [Sched.Ref] = []
    private(set) var teachers: [Sched.Ref] = []
    private(set) var rooms: [Sched.Ref] = []

    @ObservationIgnored private let service: any TimetableService
    /// True when the verified context already supplied the rest days, so no request is made for them.
    @ObservationIgnored private let weekendKnown: Bool

    /// `weekendDays` are the school's rest days from the verified context; nil asks the school.
    init(service: any TimetableService, weekendDays: [Int]? = nil) {
        self.service = service
        self.weekendKnown = weekendDays != nil
        self.weekendDays = weekendDays ?? []
    }

    var weekOrder: [Int] { detail?.weekOrder ?? [] }
    var isDraft: Bool { detail?.summary.status == "draft" }

    /// Slots of the selected weekday, by start time.
    var slotsForSelectedDay: [Sched.Slot] {
        (detail?.slots ?? []).filter { $0.weekday == selectedWeekday }.sorted {
            ($0.startTime, $0.endTime, $0.id) < ($1.startTime, $1.endTime, $1.id)
        }
    }

    /// Free stretches between consecutive slots of the selected weekday.
    var gapsForSelectedDay: [Gap] {
        let ordered = slotsForSelectedDay
        return zip(ordered, ordered.dropFirst()).compactMap { previous, next in
            previous.endTime < next.startTime ? Gap(startTime: previous.endTime, endTime: next.startTime) : nil
        }
    }

    func selectWeekday(_ weekday: Int) { selectedWeekday = weekday }

    func openNewSlotSheet() {
        editingSlot = nil
        slotFailure = nil
        slotSheetOpen = true
    }

    func openEditSlotSheet(_ slot: Sched.Slot) {
        editingSlot = slot
        slotFailure = nil
        slotSheetOpen = true
    }

    func closeSlotSheet() {
        slotSheetOpen = false
        editingSlot = nil
        slotFailure = nil
    }

    func clearFailure() { failure = nil }
    func clearSlotFailure() { slotFailure = nil }

    // MARK: Loading

    func loadVersions() async {
        if await attempt({ versions = try await service.listTimetables() }) { versionsAnswered = true }
    }

    func open(id: String) async {
        await attempt {
            let loaded = try await service.timetable(id: id)
            detail = loaded
            if let first = loaded.weekOrder.first { selectedWeekday = first }
            check = try await service.check(timetableId: id)
            preview = nil
        }
    }

    /// The groups, teachers and rooms the slot sheet offers, and the weekly rest days the week table shades.
    func loadChoices() async {
        await attempt {
            groups = try await service.groupChoices()
            teachers = try await service.teacherChoices()
            rooms = try await service.roomChoices()
        }
        if !weekendKnown { weekendDays = (try? await service.weekendDays()) ?? weekendDays }
    }

    // MARK: Versions

    func createDraft(kind: String, label: String, effectiveFrom: String, effectiveTo: String?, cloneFromId: String?) async -> Sched.Timetable? {
        var created: Sched.Timetable?
        await attempt {
            created = try await service.createTimetable(
                kind: kind, label: label, effectiveFrom: effectiveFrom, effectiveTo: effectiveTo, cloneFromId: cloneFromId
            )
            versions = try await service.listTimetables()
        }
        return created
    }

    // MARK: Slots

    /// Adds the slot, or saves the one being edited, on the selected weekday. A refusal stays in the sheet.
    @discardableResult
    func saveSlot(groupId: String, startTime: String, endTime: String, teacherId: String?, roomId: String?) async -> Bool {
        guard let timetableId = detail?.summary.id else { return false }
        loading = true
        slotFailure = nil
        defer { loading = false }
        do {
            let saved: Sched.SavedSlot
            if let existing = editingSlot {
                saved = try await service.updateSlot(
                    slotId: existing.id, revision: existing.revision, weekday: selectedWeekday,
                    startTime: startTime, endTime: endTime, teacherId: teacherId, roomId: roomId
                )
            } else {
                saved = try await service.addSlot(
                    timetableId: timetableId, groupId: groupId, weekday: selectedWeekday,
                    startTime: startTime, endTime: endTime, teacherId: teacherId, roomId: roomId
                )
            }
            lastSlotWarnings = saved.warnings
            try await reload(timetableId)
            closeSlotSheet()
            return true
        } catch {
            if !Task.isCancelled { slotFailure = APIError.from(error) }
            return false
        }
    }

    @discardableResult
    func removeEditingSlot() async -> Bool {
        guard let timetableId = detail?.summary.id, let existing = editingSlot else { return false }
        loading = true
        slotFailure = nil
        defer { loading = false }
        do {
            try await service.removeSlot(slotId: existing.id, revision: existing.revision)
            try await reload(timetableId)
            closeSlotSheet()
            return true
        } catch {
            if !Task.isCancelled { slotFailure = APIError.from(error) }
            return false
        }
    }

    private func reload(_ timetableId: String) async throws {
        detail = try await service.timetable(id: timetableId)
        check = try await service.check(timetableId: timetableId)
    }

    // MARK: Publishing

    @discardableResult
    func loadPreview() async -> Bool {
        guard let timetableId = detail?.summary.id else { return false }
        return await attempt { preview = try await service.previewPublish(timetableId: timetableId) }
    }

    @discardableResult
    func publish(confirmWithdrawnOneOffs: Bool = false) async -> Bool {
        guard let timetableId = detail?.summary.id else { return false }
        return await attempt {
            publication = try await service.publish(
                timetableId: timetableId, replacesId: preview?.replacesId, confirmWithdrawnOneOffs: confirmWithdrawnOneOffs
            )
            detail = try await service.timetable(id: timetableId)
            versions = try await service.listTimetables()
            preview = nil
        }
    }

    @discardableResult
    func pollPublication() async -> Bool {
        guard let id = publication?.id else { return false }
        return await attempt { publication = try await service.publication(id: id) }
    }

    /// Asks again until the sessions of the new timetable are made (the school makes them in windows of
    /// 14 days), then stops; "Continue" on the banner asks once more by hand.
    func watchPublication(every interval: Duration = .seconds(2), attempts: Int = 30) async {
        var left = attempts
        while let current = publication, !current.done, left > 0 {
            try? await Task.sleep(for: interval)
            if Task.isCancelled { return }
            await pollPublication()
            left -= 1
        }
    }

    // MARK: Week table

    /// The slots as lessons of a recurring week table: one day per entry of the school's week order.
    /// A slot on a day outside the week, or with a time that cannot be read, is left out, not guessed.
    static func lessons(slots: [Sched.Slot], weekOrder: [Int], digits: SchoolDigits) -> [MbLesson] {
        slots.compactMap { slot in
            guard let day = weekOrder.firstIndex(of: slot.weekday),
                  let start = minutesOf(slot.startTime), let end = minutesOf(slot.endTime)
            else { return nil }
            return MbLesson(
                id: slot.id, dayIndex: day, startMinute: start, endMinute: end, group: slot.groupLabel,
                timeLabel: digits.format("\(slot.startTime)–\(slot.endTime)"), room: slot.roomName, teacher: slot.teacherName
            )
        }
    }

    /// Steps `HH:MM` by `deltaMinutes`, clamped to 06:00...22:00 and snapped to five minutes.
    static func stepFiveMinutes(_ time: String, by delta: Int) -> String {
        let parts = time.split(separator: ":")
        let hours = parts.first.flatMap { Int($0) } ?? 8
        let minutes = parts.dropFirst().first.flatMap { Int($0) } ?? 0
        let total = min(max(hours * 60 + minutes + delta, 6 * 60), 22 * 60)
        let snapped = total / 5 * 5
        return String(format: "%02d:%02d", snapped / 60, snapped % 60)
    }
}
