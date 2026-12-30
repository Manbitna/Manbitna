import Foundation
import Observation

/// Highest printed layout version this app build can read (060 FR-010).
let SUPPORTED_MAX_LAYOUT = 1

struct Point2D: Equatable, Sendable {
    let x: Double
    let y: Double
}

/// 8-bit grayscale luma frame kept strictly in memory (FR-021, FR-022).
struct LumaFrame: Sendable {
    let width: Int
    let height: Int
    let y: [UInt8]

    @inline(__always) func sample(_ x: Int, _ yPos: Int) -> Int {
        Int(y[yPos * width + x])
    }
}

/// Small in-memory grayscale crop for circle previews, zoom strips, and handwriting boxes.
struct ImageCrop: Equatable, Sendable {
    let width: Int
    let height: Int
    let pixels: [UInt8]
}

enum ReadingError: String, Equatable, Sendable {
    case tooDark = "too_dark"
    case blurry
    case missingCorners = "missing_corners"
    case twoSheetsInView = "two_sheets"
    case unsupportedLayout = "unsupported_layout"
}

enum AnswerStatus: String, Equatable, Sendable {
    case clear
    case doubtful
    case unread
}

enum DoubtReason: String, Equatable, Sendable {
    case faint
    case multiple
    case multipleUnderlined = "multiple_underlined"
    case unread
}

/// One proposed answer for a printed pupil row and field (data-model.md `AnswerReading`).
/// Never persisted to disk or crash reports (FR-021, FR-022).
struct AnswerReading: Equatable, Sendable, Identifiable {
    var id: String { "\(row):\(day):\(field)" }
    let row: Int
    let day: Int
    let studentId: String?
    let field: String
    var status: AnswerStatus
    var proposedValue: String?
    var settledValue: String?
    var confirmed: Bool
    var doubtReason: DoubtReason?
    var circleCrops: [ImageCrop]
    var rowContextCrop: ImageCrop?
}

/// One scanned page of a sheet, memory-only (data-model.md `PageReading`).
struct PageReading: Equatable, Sendable {
    let pageNumber: Int
    var answers: [AnswerReading]
    var takenProposed: [Int: Bool]
    var handwritingCrops: [String: ImageCrop]
    var doubtfulRatio: Double
    var exceedsDoubtCutoff: Bool
}

/// Collected pages of one sheet reading, memory-only (data-model.md `SheetReading`).
struct SheetReading: Equatable, Sendable {
    let sheetId: String
    let number: Int
    let kind: String
    let layout: Int
    let totalPages: Int
    var pages: [Int: PageReading]
    let createdAtMs: Int64
}

enum QueuedState: Equatable, Sendable {
    case ready, needsConfirm, needsTyping, saved, failed
}

struct QueuedSheetReading: Sendable, Identifiable {
    var id: String { sheet.id }
    let sheet: PaperSheetRow
    var reading: SheetReading?
    var pendingCount: Int
    var handwritingCount: Int
    var state: QueuedState
}

/// In-memory queue for check-in pile confirmation (data-model.md `PileQueue`, FR-019, FR-020).
@MainActor
@Observable
final class PileQueue {
    private(set) var items: [QueuedSheetReading] = []

    /// Full-page sheets read and waiting for confirmation (code-only and saved sheets excluded).
    var readableItems: [QueuedSheetReading] {
        items.filter { $0.reading != nil && $0.state != .saved }
    }

    /// Sheets shown in the confirmation queue list (unconfirmed readings plus already-saved ones).
    var queueDisplayItems: [QueuedSheetReading] {
        items.filter { $0.reading != nil || $0.state == .saved }
    }

    func find(_ sheetId: String) -> QueuedSheetReading? {
        items.first { $0.sheet.id == sheetId }
    }

    func remove(_ sheetId: String) {
        items.removeAll { $0.sheet.id == sheetId }
    }

    func stateFor(pendingCount: Int, handwritingCount: Int) -> QueuedState {
        if handwritingCount > 0 { return .needsTyping }
        if pendingCount > 0 { return .needsConfirm }
        return .ready
    }

    func addOrUpdate(_ entry: QueuedSheetReading) {
        if let idx = items.firstIndex(where: { $0.sheet.id == entry.sheet.id }) {
            items[idx] = entry
        } else {
            items.append(entry)
        }
    }

    func updateReading(sheetId: String, reading: SheetReading, pendingCount: Int, handwritingCount: Int) {
        if let idx = items.firstIndex(where: { $0.sheet.id == sheetId }) {
            items[idx].reading = reading
            items[idx].pendingCount = pendingCount
            items[idx].handwritingCount = handwritingCount
            items[idx].state = stateFor(pendingCount: pendingCount, handwritingCount: handwritingCount)
        }
    }

    /// Returns the next unconfirmed sheet, skipping failed items first so one problem never holds the rest (FR-020).
    func nextUnconfirmed(afterSheetId: String? = nil) -> QueuedSheetReading? {
        let candidates = items.filter { $0.reading != nil && $0.state != .saved }
        guard !candidates.isEmpty else { return nil }
        guard let afterSheetId else {
            return candidates.first { $0.state != .failed } ?? candidates[0]
        }
        let ordered: [QueuedSheetReading]
        if let startIdx = items.firstIndex(where: { $0.sheet.id == afterSheetId }) {
            let rotated = Array(items[(startIdx + 1)...]) + Array(items[..<startIdx])
            ordered = rotated.filter { $0.sheet.id != afterSheetId && $0.reading != nil && $0.state != .saved }
        } else {
            ordered = candidates.filter { $0.sheet.id != afterSheetId }
        }
        return ordered.first { $0.state != .failed } ?? ordered.first
    }

    func markSaved(_ sheetId: String) {
        if let idx = items.firstIndex(where: { $0.sheet.id == sheetId }) {
            items[idx].state = .saved
            items[idx].reading = nil
        }
    }

    func markFailed(_ sheetId: String) {
        if let idx = items.firstIndex(where: { $0.sheet.id == sheetId }) {
            items[idx].state = .failed
        }
    }

    func clear() {
        items.removeAll()
    }
}

enum ReadOutcome: Sendable {
    case success(PageReading, cornersNormalized: [Point2D])
    case failure(ReadingError)
}

/// Lightweight Foundation-only session metadata so ReadingModels compiles standalone without SwiftUI/UIKit.
struct ReviewSession: Equatable, Sendable, Identifiable {
    let id: String
    let day: String
    let state: String
    let landing: Bool
    let students: [String]
}

/// Lightweight Foundation-only pupil metadata.
struct ReviewPupil: Equatable, Sendable, Identifiable {
    let id: String
    let name: String
}

/// One row in a day review paired with its page number so multi-page sheets settle unambiguously.
struct DayReviewRow: Equatable, Sendable, Identifiable {
    var id: String { "\(pageNumber):\(answer.id)" }
    let pageNumber: Int
    let answer: AnswerReading
}

/// Partitioned attendance review state for one session day (060 US2, FR-012..FR-017).
struct DayReviewModel: Equatable, Sendable {
    let dayIndex: Int
    let session: ReviewSession
    let takenProposed: Bool
    let unread: [DayReviewRow]
    let doubtful: [DayReviewRow]
    let joined: [ReviewPupil]
    let clear: [DayReviewRow]
    let remaining: Int
}

/// Rules from data-model.md (`Reading.canSend`, `Reading.rescanMerge`, `Reading.lifecycle`).
enum ReadingRules {
    private static func markSortOrder(_ value: String?) -> Int {
        switch value {
        case "absent": 0
        case "late": 1
        case "excused": 2
        default: 3
        }
    }

    /// False while any answer for `dayIndex` is unsettled/unconfirmed or the taken row is not confirmed.
    static func canSend(_ reading: SheetReading, dayIndex: Int, takenConfirmed: Bool) -> Bool {
        guard takenConfirmed else { return false }
        let relevant = reading.pages.values.flatMap(\.answers).filter { $0.day == dayIndex }
        return relevant.allSatisfy { $0.settledValue != nil && $0.confirmed }
    }

    /// True iff at least one scanned page has the teacher's taken row crossed for `dayIndex` (US2.8).
    static func isTakenProposed(_ reading: SheetReading, dayIndex: Int) -> Bool {
        reading.pages.values.contains { $0.takenProposed[dayIndex] == true }
    }

    /// Picks the initial open day, ignoring sent/cancelled/upcoming days (US2.9).
    static func pickInitialDayIndex(sessions: [ReviewSession], reading: SheetReading) -> Int {
        let openIndices = sessions.indices.filter { sessions[$0].state == "open" }
        guard !openIndices.isEmpty else { return 0 }
        return openIndices.first { sessions[$0].landing && isTakenProposed(reading, dayIndex: $0) }
            ?? openIndices.first { isTakenProposed(reading, dayIndex: $0) }
            ?? openIndices.first { sessions[$0].landing }
            ?? openIndices[0]
    }

    /// Derives the review screen sections for `dayIndex`:
    /// - Drops departed pupils absent from `session.students`.
    /// - Surfaces joined pupils present in `session.students` but absent from the scanned pages.
    /// - Keeps unread/doubtful rows in their card after settling so nothing jumps mid-scroll.
    /// - Sorts clear rows absent -> late -> excused -> present (US2.3, FR-014).
    static func buildDayReview(
        sessions: [ReviewSession],
        students: [ReviewPupil],
        reading: SheetReading,
        dayIndex: Int,
        joinedMarks: [String: String]
    ) -> DayReviewModel? {
        guard sessions.indices.contains(dayIndex) else { return nil }
        let session = sessions[dayIndex]
        let rosterIds = Set(session.students)
        let activeRows: [DayReviewRow] = reading.pages.values
            .sorted { $0.pageNumber < $1.pageNumber }
            .flatMap { page in
                page.answers
                    .filter { answer in
                        answer.day == dayIndex && (answer.studentId == nil || rosterIds.contains(answer.studentId!))
                    }
                    .map { DayReviewRow(pageNumber: page.pageNumber, answer: $0) }
            }
        let coveredIds = Set(activeRows.compactMap(\.answer.studentId))
        let joined = students.filter { rosterIds.contains($0.id) && !coveredIds.contains($0.id) }

        let unread = activeRows.filter { $0.answer.status == .unread }
        let doubtful = activeRows.filter { $0.answer.status == .doubtful }
        let clear = activeRows
            .filter { $0.answer.status == .clear }
            .sorted { lhs, rhs in
                let lo = markSortOrder(lhs.answer.settledValue ?? lhs.answer.proposedValue)
                let ro = markSortOrder(rhs.answer.settledValue ?? rhs.answer.proposedValue)
                if lo != ro { return lo < ro }
                if lhs.pageNumber != rhs.pageNumber { return lhs.pageNumber < rhs.pageNumber }
                return lhs.answer.row < rhs.answer.row
            }
        let remainingAnswers = activeRows.filter { !$0.answer.confirmed || $0.answer.settledValue == nil }.count
        let remainingJoined = joined.filter { joinedMarks[$0.id] == nil }.count

        return DayReviewModel(
            dayIndex: dayIndex,
            session: session,
            takenProposed: isTakenProposed(reading, dayIndex: dayIndex),
            unread: unread,
            doubtful: doubtful,
            joined: joined,
            clear: clear,
            remaining: remainingAnswers + remainingJoined
        )
    }

    /// Settles one answer unambiguously by page, row, and day, keeping its status card stable.
    static func settleAnswer(_ reading: SheetReading, pageNumber: Int, row: Int, day: Int, value: String) -> SheetReading {
        guard var page = reading.pages[pageNumber] else { return reading }
        page.answers = page.answers.map { answer in
            guard answer.row == row && answer.day == day else { return answer }
            var copy = answer
            copy.settledValue = value
            copy.confirmed = true
            return copy
        }
        let unresolved = page.answers.filter { $0.status != .clear && !$0.confirmed }.count
        let total = max(1, page.answers.count)
        page.doubtfulRatio = Double(unresolved) / Double(total)
        page.exceedsDoubtCutoff = unresolved * 4 > page.answers.count
        var updated = reading
        updated.pages[pageNumber] = page
        return updated
    }

    /// Settles one recitation/start circle group unambiguously by page, row, and field.
    static func settleMemoAnswer(_ reading: SheetReading, pageNumber: Int, row: Int, field: String, value: String) -> SheetReading {
        guard var page = reading.pages[pageNumber] else { return reading }
        page.answers = page.answers.map { answer in
            guard answer.row == row && answer.field == field else { return answer }
            var copy = answer
            copy.settledValue = value
            copy.confirmed = true
            return copy
        }
        let unresolved = page.answers.filter { $0.status != .clear && !$0.confirmed }.count
        let total = max(1, page.answers.count)
        page.doubtfulRatio = Double(unresolved) / Double(total)
        page.exceedsDoubtCutoff = unresolved * 4 > page.answers.count
        var updated = reading
        updated.pages[pageNumber] = page
        return updated
    }

    /// Unresolved doubtful/unread circle groups across all pages of a recitation/start reading.
    static func unresolvedMemoAnswers(_ reading: SheetReading) -> [(Int, AnswerReading)] {
        reading.pages.values
            .sorted { $0.pageNumber < $1.pageNumber }
            .flatMap { page in
                page.answers
                    .filter { $0.status != .clear && !$0.confirmed }
                    .map { (page.pageNumber, $0) }
            }
    }

    /// Converts confirmed circle answers on a recitation/start reading into prefilled row values.
    /// Handwritten fields (`size`, `surah`, `verse`, other passage) are ALWAYS left empty (FR-008).
    static func buildMemoPrefill(
        reading: SheetReading,
        owedByStudentId: [String: Int],
        isStart: Bool
    ) -> [String: [String: String]] {
        var out: [String: [String: String]] = [:]
        for page in reading.pages.values.sorted(by: { $0.pageNumber < $1.pageNumber }) {
            for answer in page.answers {
                guard let studentId = answer.studentId, answer.confirmed,
                      let value = answer.settledValue, !value.isEmpty
                else { continue }
                var fields = out[studentId] ?? [:]
                if isStart {
                    if answer.field == "unit" { fields["unit"] = value }
                } else {
                    switch answer.field {
                    case "owed":
                        if let asked = owedByStudentId[studentId] {
                            fields["done"] = String(value == "all" ? asked : asked / 2)
                        }
                    case "new_grade": fields["new"] = value
                    case "review_grade": fields["review"] = value
                    case "next_repeat": fields["repeat"] = value
                    default: break
                    }
                }
                out[studentId] = fields
            }
        }
        return out
    }

    private static let availDays = [7, 1, 2, 3, 4, 5, 6]

    /// Confirmed exercise hand-in circles mapped to `studentId -> set of exerciseId` (FR-008).
    static func buildExercisesPrefill(reading: SheetReading, exerciseIds: [String]) -> [String: Set<String>] {
        var out: [String: Set<String>] = [:]
        for page in reading.pages.values.sorted(by: { $0.pageNumber < $1.pageNumber }) {
            for answer in page.answers {
                guard let studentId = answer.studentId, answer.confirmed, answer.settledValue == "1",
                      answer.field.hasPrefix("ex_"), let idx = Int(answer.field.dropFirst(3)), idx < exerciseIds.count
                else { continue }
                var set = out[studentId] ?? []
                set.insert(exerciseIds[idx])
                out[studentId] = set
            }
        }
        return out
    }

    /// Confirmed end-of-term circles mapped to `(choicesByStudentId, studentsWithBackNote)`.
    /// Handwritten feedback, home activity, and goal fields are always left empty (FR-008).
    static func buildTermPrefill(reading: SheetReading) -> ([String: Set<Int>], Set<String>) {
        var choices: [String: Set<Int>] = [:]
        var backNotes: Set<String> = []
        for page in reading.pages.values.sorted(by: { $0.pageNumber < $1.pageNumber }) {
            for answer in page.answers {
                guard let studentId = answer.studentId, answer.confirmed, answer.settledValue == "1" else { continue }
                if answer.field.hasPrefix("ch_"), let idx = Int(answer.field.dropFirst(3)), (0...8).contains(idx) {
                    var set = choices[studentId] ?? []
                    set.insert(idx)
                    choices[studentId] = set
                } else if answer.field == "back_note" {
                    backNotes.insert(studentId)
                }
            }
        }
        return (choices, backNotes)
    }

    /// Confirmed availability circles mapped to `(weekday, hour)` pairs.
    static func buildAvailabilityPrefill(reading: SheetReading) -> [(weekday: Int, hour: Int)] {
        var out: [(weekday: Int, hour: Int)] = []
        for page in reading.pages.values.sorted(by: { $0.pageNumber < $1.pageNumber }) {
            for answer in page.answers {
                guard answer.confirmed, answer.settledValue == "1", answer.field.hasPrefix("h_"),
                      let hour = Int(answer.field.dropFirst(2)), answer.row < availDays.count
                else { continue }
                out.append((weekday: availDays[answer.row], hour: hour))
            }
        }
        return out
    }

    /// True only when `dayIndex` is open, every active/joined pupil is settled, and taken is confirmed.
    static func canSendDay(
        sessions: [ReviewSession],
        students: [ReviewPupil],
        reading: SheetReading,
        dayIndex: Int,
        joinedMarks: [String: String],
        takenConfirmed: Bool
    ) -> Bool {
        guard takenConfirmed else { return false }
        guard let model = buildDayReview(sessions: sessions, students: students, reading: reading, dayIndex: dayIndex, joinedMarks: joinedMarks) else {
            return false
        }
        return model.session.state == "open" && model.remaining == 0
    }

    /// Non-present marks for active `session.students` only (omits present and departed pupils).
    static func exceptionMarksForDay(
        sessions: [ReviewSession],
        reading: SheetReading,
        dayIndex: Int,
        joinedMarks: [String: String]
    ) -> [String: String] {
        guard sessions.indices.contains(dayIndex) else { return [:] }
        let rosterIds = Set(sessions[dayIndex].students)
        var result: [String: String] = [:]
        for page in reading.pages.values.sorted(by: { $0.pageNumber < $1.pageNumber }) {
            for answer in page.answers where answer.day == dayIndex {
                guard let studentId = answer.studentId, rosterIds.contains(studentId),
                      let mark = answer.settledValue, mark != "present"
                else { continue }
                result[studentId] = mark
            }
        }
        for (studentId, mark) in joinedMarks where rosterIds.contains(studentId) && mark != "present" {
            result[studentId] = mark
        }
        return result
    }

    /// Re-reading fills only `unread` rows and keeps every settled or confirmed answer intact (FR-017).
    static func mergeRescan(existing: PageReading, fresh: PageReading) -> PageReading {
        var byKey: [String: AnswerReading] = [:]
        for a in fresh.answers { byKey["\(a.row):\(a.day)"] = a }
        let merged = existing.answers.map { old in
            if old.status == .unread && !old.confirmed {
                return byKey["\(old.row):\(old.day)"] ?? old
            }
            return old
        }
        let unresolved = merged.filter { $0.status != .clear && !$0.confirmed }.count
        let total = max(1, merged.count)
        return PageReading(
            pageNumber: existing.pageNumber,
            answers: merged,
            takenProposed: existing.takenProposed,
            handwritingCrops: existing.handwritingCrops,
            doubtfulRatio: Double(unresolved) / Double(total),
            exceedsDoubtCutoff: unresolved * 4 > merged.count
        )
    }
}

/// In-memory holder cleared on save, drop, sheet switch, or backgrounding (FR-022).
@MainActor
@Observable
final class SheetReadingSession {
    private(set) var current: SheetReading?

    func start(sheetId: String, number: Int, kind: String, layout: Int, totalPages: Int, nowMs: Int64) {
        if current?.sheetId != sheetId {
            current = SheetReading(
                sheetId: sheetId, number: number, kind: kind, layout: layout,
                totalPages: totalPages, pages: [:], createdAtMs: nowMs
            )
        }
    }

    func putPage(_ page: PageReading, mergeUnreadOnly: Bool = false) {
        guard var existing = current else { return }
        if mergeUnreadOnly, let prior = existing.pages[page.pageNumber] {
            existing.pages[page.pageNumber] = ReadingRules.mergeRescan(existing: prior, fresh: page)
        } else {
            existing.pages[page.pageNumber] = page
        }
        current = existing
    }

    func replace(_ updated: SheetReading) {
        current = updated
    }

    func clear() {
        current = nil
    }
}
