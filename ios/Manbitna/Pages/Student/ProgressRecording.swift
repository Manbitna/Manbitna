import Foundation
import Observation

/// Why a save did not go through, when no single field is to blame.
enum SaveProblem: Equatable {
    /// No answer from the school: it may have been recorded, and sending again with the same id is safe (029 FR-035).
    case notSaved
    /// The id already stands for a lesson with other values.
    case reused
    case refused(StudentFailure)
}

/// What the teacher typed for one lesson, correction, void or practice, with the id that names it. Everything stays
/// until the school has answered yes; nothing is queued in the background (029 FR-035, FR-036). Port of Android
/// `LessonDraft`.
@MainActor @Observable
final class LessonDraft {
    private(set) var id = LessonDraft.newId()
    var date: String
    var kind = "new"
    var choice: ProgressWire.PassageChoice?
    /// The page and verse fields are open.
    var choosing: Bool
    var page = ""
    var surah = ""
    var from = ""
    var to = ""
    var mark = ""
    var errors = ""
    var prompts = ""
    var target = ""
    var count = ""
    var reason = ""
    private(set) var saving = false
    /// The server's words for each refused field.
    private(set) var refused: [String: String] = [:]
    private(set) var problem: SaveProblem?

    init(date: String = "", choice: ProgressWire.PassageChoice? = nil) {
        self.date = date
        self.choice = choice
        choosing = choice == nil
    }

    private static func newId() -> String { UUID().uuidString.lowercased() }

    /// A page or verses typed in the open chooser replace the proposed passage.
    var typedPassage: Bool {
        choosing && [page, surah, from, to].contains { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
    }

    func fill(_ values: ProgressWire.LessonValues) {
        date = values.date
        kind = values.kind
        mark = values.mark.map(String.init) ?? ""
        errors = String(values.errors)
        prompts = String(values.prompts)
        target = String(values.target)
    }

    /// A typed number; -1 for text that is none, which the school refuses at its field.
    static func number(_ text: String) -> Int? {
        let text = text.trimmingCharacters(in: .whitespaces)
        return text.isEmpty ? nil : Int(text).flatMap { Int32(exactly: $0) }.map(Int.init) ?? -1
    }

    func input(on day: String? = nil) -> ProgressWire.LessonInput {
        let typed = typedPassage
        func place(_ text: String) -> Int? { typed ? Self.number(text) : nil }
        return .init(
            date: day ?? date, kind: kind, passage: typed ? nil : choice?.passage,
            page: place(page), surah: place(surah), from: place(from), to: place(to),
            mark: Self.number(mark), errors: Self.number(errors), prompts: Self.number(prompts), target: Self.number(target)
        )
    }

    /// Moves to a neighbour at once, then asks the school for what lies around it.
    func step(to next: ProgressWire.PassageRef, studentId: String, service: StudentProgressService) async {
        let before = choice
        let back = before.map { ProgressWire.PassageRef(passage: $0.passage, label: $0.label) }
        let moved = ProgressWire.PassageChoice(
            passage: next.passage, label: next.label,
            previous: before?.next == next ? back : nil, next: before?.previous == next ? back : nil
        )
        choice = moved
        // Without an answer the way back is known; the school names the other neighbour on the next step.
        guard let around = try? await service.passages(studentId, passage: next.passage).selected, choice == moved else { return }
        choice = around
    }

    /// Sends under this draft's id; true once the school has it.
    func send(_ write: (String) async throws(StudentFailure) -> Void) async -> Bool {
        guard !saving else { return false }
        saving = true
        refused = [:]
        problem = nil
        defer { saving = false }
        do throws(StudentFailure) {
            try await write(id)
            return true
        } catch {
            if error.problem?.status == 422, !error.fieldErrors.isEmpty {
                refused = error.fieldErrors
            } else if error.problem?.status == 409 {
                id = Self.newId()
                problem = .reused
            } else if case .transport = error.api {
                problem = .notSaved
            } else {
                problem = .refused(error)
            }
            return false
        }
    }
}

/// The class sheet (029 FR-032 to FR-036): each pupil has a draft of their own, so one refusal touches no other. Port
/// of Android `RecitationViewModel`.
@MainActor @Observable
final class RecitationModel {
    let service: StudentProgressService
    private let groupId: String
    private let onFailure: (StudentFailure) -> Void

    private(set) var sheet: ProgressWire.RecitationSheet?
    private(set) var failure: StudentFailure?
    /// The pupil whose fields are on show.
    private(set) var open: String?
    /// The pupil a save led to: their mark takes the keyboard.
    private(set) var advancedTo: String?
    private(set) var drafts: [String: LessonDraft] = [:]
    /// The unit about to be given to the pupils who have none, and how many verses when it counts them.
    var groupUnit = ""
    var groupSize = ""
    private(set) var groupSaving = false
    /// Nil is today.
    private var date: String?
    private var asked = 0

    init(service: StudentProgressService, groupId: String, onFailure: @escaping (StudentFailure) -> Void = { _ in }) {
        self.service = service
        self.groupId = groupId
        self.onFailure = onFailure
    }

    func load() async {
        asked += 1
        let mine = asked
        failure = nil
        do throws(StudentFailure) {
            let answer = try await service.recitation(groupId, date: date)
            guard mine == asked else { return }
            let first = sheet?.date != answer.date
            sheet = answer
            if first { show(answer.pupils.first(where: waiting)?.studentId) }
        } catch {
            guard mine == asked, !error.cancelled else { return }
            failure = error
            onFailure(error)
        }
    }

    /// What was typed stays with its pupil and goes to the new date.
    func setDate(_ day: String) async {
        date = day
        await load()
    }

    func toggle(_ studentId: String) {
        advancedTo = nil
        show(open == studentId ? nil : studentId)
    }

    /// No fields for an absent pupil, unless the refusal has to stand beside what was typed.
    func writable(_ pupil: ProgressWire.RecitationPupil) -> Bool {
        !pupil.absent || !(drafts[pupil.studentId]?.refused.isEmpty ?? true)
    }

    func applyGroupUnit() async {
        guard !groupUnit.isEmpty, !groupSaving else { return }
        groupSaving = true
        defer { groupSaving = false }
        do throws(StudentFailure) {
            try await service.setGroupUnit(groupId, unit: groupUnit, size: groupUnit == "verses" ? Int(groupSize) : nil)
            await load()
        } catch {
            failure = error
            onFailure(error)
        }
    }

    func save(_ studentId: String) async {
        guard let draft = drafts[studentId], let day = sheet?.date else { return }
        let label = draft.typedPassage ? "" : draft.choice?.label ?? ""
        let id = draft.id
        let input = draft.input(on: day)
        let service = service
        guard await draft.send({ id throws(StudentFailure) in try await service.record(studentId, lessonId: id, input) }) else {
            if case .refused(let failure) = draft.problem { onFailure(failure) }
            // The pupil was marked absent meanwhile, or the lesson is there with other values: show it.
            if draft.refused["date"] != nil || draft.problem == .reused { await load() }
            return
        }
        drafts[studentId] = nil
        if sheet?.date == day, let at = sheet?.pupils.firstIndex(where: { $0.studentId == studentId }) {
            sheet?.pupils[at].recorded.insert(.init(lessonId: id, label: label), at: 0)
        }
        if open == studentId {
            let pupils = sheet?.pupils ?? []
            let next = pupils.drop { $0.studentId != studentId }.dropFirst().first(where: waiting)?.studentId
            show(next)
            advancedTo = next
        }
        // The school's own line for what was recorded, and the pupil's next passage.
        await load()
    }

    private func waiting(_ pupil: ProgressWire.RecitationPupil) -> Bool {
        writable(pupil) && (pupil.recorded.isEmpty || drafts[pupil.studentId] != nil)
    }

    private func show(_ studentId: String?) {
        open = studentId
        guard let pupil = sheet?.pupils.first(where: { $0.studentId == studentId }), writable(pupil), drafts[pupil.studentId] == nil else { return }
        drafts[pupil.studentId] = LessonDraft(choice: pupil.suggested)
    }
}

/// One sheet over a pupil's progress: a new lesson, or the correction, void or practice of `lesson`.
@MainActor @Observable
final class RecordTask {
    enum Kind { case record, correct, void, practise }

    let kind: Kind
    let draft: LessonDraft
    let lesson: String?
    let about: String
    /// The lesson has repetitions to do.
    let assigned: Bool
    /// The kinds and surahs of the lesson fields; nil until the school has answered.
    var options: ProgressWire.PassageOptions?
    var failure: StudentFailure?
    fileprivate(set) var passage: String?

    init(_ kind: Kind, draft: LessonDraft, lesson: String? = nil, about: String = "", assigned: Bool = false, passage: String? = nil) {
        self.kind = kind
        self.draft = draft
        self.lesson = lesson
        self.about = about
        self.assigned = assigned
        self.passage = passage
    }

    var writesLesson: Bool { kind == .record || kind == .correct }
}

/// What an assigned teacher records on a pupil's page (029 FR-031).
extension StudentProgressModel {
    /// A new recitation, at `passage` or at the one the school proposes.
    func record(at passage: String? = nil) async {
        await start(RecordTask(.record, draft: LessonDraft(), passage: passage))
    }

    /// A row of the report: the lesson as it was typed, to correct.
    func correct(_ lessonId: String) async {
        guard let lesson = report?.lessons.first(where: { $0.lessonId == lessonId }), let values = lesson.values else { return }
        let draft = LessonDraft()
        draft.fill(values)
        await start(RecordTask(.correct, draft: draft, lesson: lessonId, about: lesson.passage, assigned: values.target > 0, passage: values.passage))
    }

    func void(_ lessonId: String, about: String) {
        task = RecordTask(.void, draft: LessonDraft(), lesson: lessonId, about: about)
    }

    func practise(_ lessonId: String, about: String, today: String) {
        task = RecordTask(.practise, draft: LessonDraft(date: today), lesson: lessonId, about: about)
    }

    private func start(_ next: RecordTask) async {
        task = next
        await prepare(next)
    }

    /// Reads what the lesson fields offer; again after a failure.
    func prepare(_ next: RecordTask) async {
        next.failure = nil
        do throws(StudentFailure) {
            let options = try await service.passages(studentId, passage: next.passage)
            next.draft.choice = options.selected
            next.draft.choosing = options.selected == nil
            if next.draft.date.isEmpty { next.draft.date = options.today }
            next.options = options
        } catch {
            next.failure = error
        }
    }

    /// True once the school has it: the sheet closes and the page reads again.
    func save(_ saved: RecordTask) async -> Bool {
        let (draft, service, student) = (saved.draft, service, studentId)
        let lesson = saved.lesson ?? ""
        let reason = draft.reason.trimmingCharacters(in: .whitespacesAndNewlines)
        let done = await draft.send { id throws(StudentFailure) in
            switch saved.kind {
            case .record: try await service.record(student, lessonId: id, draft.input())
            case .correct: try await service.correct(student, lessonId: lesson, id: id, reason: reason, draft.input())
            case .void: try await service.void(student, lessonId: lesson, id: id, reason: reason)
            case .practise:
                // Zero is refused, as a count that is not a number is.
                let count = Int32(draft.count.trimmingCharacters(in: .whitespaces)).map(Int.init) ?? 0
                try await service.practise(student, lessonId: lesson, id: id, count: count, date: draft.date, reason: reason)
            }
        }
        if done {
            if task === saved { task = nil }
            await readAgain()
        }
        return done
    }

    func closeTask() async {
        // A save without an answer may have reached the school.
        let unsure = task?.draft.problem != nil
        task = nil
        if unsure { await readAgain() }
    }
}
