import CoreGraphics
import Foundation
import ImageIO
import Sentry
import Testing
@testable import Manbitna

/// 060 T019 (SC-006, FR-021, FR-022): verifies zero disk image writes during reading,
/// strict in-memory session clearing, review/roster-drift/blocking rules, and Sentry scrubbing.
struct ReadingPrivacyTests {
    private func repoRoot() -> URL {
        URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent() // Reading
            .deletingLastPathComponent() // ManbitnaTests
            .deletingLastPathComponent() // ios
            .deletingLastPathComponent() // repo root
    }

    private func loadSpec() throws -> LayoutSpec {
        let data = try Data(contentsOf: repoRoot().appendingPathComponent("specs/060-sheet-photo-reading/contracts/layout_v1.json"))
        return try LayoutSpec.fromData(data)
    }

    private func loadLuma(url: URL) throws -> LumaFrame {
        guard let src = CGImageSourceCreateWithURL(url as CFURL, nil),
              let cg = CGImageSourceCreateImageAtIndex(src, 0, nil)
        else { throw NSError(domain: "ReadingPrivacyTests", code: 1) }
        let w = cg.width
        let h = cg.height
        var pixels = [UInt8](repeating: 0, count: w * h)
        let space = CGColorSpaceCreateDeviceGray()
        guard let ctx = CGContext(data: &pixels, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w, space: space, bitmapInfo: 0)
        else { throw NSError(domain: "ReadingPrivacyTests", code: 2) }
        ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
        return LumaFrame(width: w, height: h, y: pixels)
    }

    private struct Expected: Decodable {
        let day_count: Int
        let pupil_count: Int
        let qr_corners: [[Double]]
    }

    @MainActor @Test func zeroImageFilesWrittenDuringReadingAndLifecycle() throws {
        let fixturesDir = repoRoot().appendingPathComponent("tests/fixtures/sheet-reading")
        let spec = try loadSpec()
        let fm = FileManager.default
        let tmp = fm.temporaryDirectory
        let before = Set((try? fm.contentsOfDirectory(atPath: tmp.path)) ?? [])

        let session = SheetReadingSession()
        session.start(sheetId: "s1", number: 412, kind: "attendance", layout: 1, totalPages: 1, nowMs: 1000)

        for name in ["attendance_underlined", "attendance_folded"] {
            let exp = try JSONDecoder().decode(Expected.self, from: Data(contentsOf: fixturesDir.appendingPathComponent("\(name).expected.json")))
            let frame = try loadLuma(url: fixturesDir.appendingPathComponent("\(name).png"))
            let qr = exp.qr_corners.map { Point2D(x: $0[0], y: $0[1]) }
            let pupils = (0..<exp.pupil_count).map { ReviewPupil(id: "p\($0)", name: "Pupil \($0)") }
            let sessionIds = (0..<exp.day_count).map { "d\($0)" }
            let outcome = SheetReader.readAttendance(
                frame: frame, qrCorners: qr, spec: spec,
                dayCount: exp.day_count, pupilCount: exp.pupil_count, pageNumber: 1,
                printedStudents: pupils.map(\.id), sessionIds: sessionIds, extractCrops: true
            )
            guard case .success(let page, _) = outcome else {
                Issue.record("expected success for \(name)")
                continue
            }
            session.putPage(page, mergeUnreadOnly: name == "attendance_folded")
            let sessions = sessionIds.enumerated().map { idx, id in
                ReviewSession(id: id, day: "Day \(idx)", state: "open", landing: idx == 0, students: pupils.map(\.id))
            }
            _ = ReadingRules.buildDayReview(sessions: sessions, students: pupils, reading: session.current!, dayIndex: 0, joinedMarks: [:])
            _ = ReadingRules.exceptionMarksForDay(sessions: sessions, reading: session.current!, dayIndex: 0, joinedMarks: [:])
        }

        session.clear()
        #expect(session.current == nil)

        let after = Set((try? fm.contentsOfDirectory(atPath: tmp.path)) ?? [])
        let imageExts: Set<String> = ["png", "jpg", "jpeg", "heic", "heif", "webp", "bmp", "tif", "tiff", "gif", "raw"]
        let newImages = after.subtracting(before).filter { name in
            imageExts.contains((name as NSString).pathExtension.lowercased())
        }
        #expect(newImages.isEmpty)
    }

    @MainActor @Test func sessionClearsOnSwitchAndEnforcesReviewDriftAndBlockingRules() {
        let session = SheetReadingSession()
        session.start(sheetId: "s1", number: 412, kind: "attendance", layout: 1, totalPages: 1, nowMs: 1000)

        let answers: [AnswerReading] = [
            AnswerReading(row: 0, day: 1, studentId: "p0", field: "attendance:d1", status: .clear, proposedValue: "present", settledValue: "present", confirmed: true, doubtReason: nil, circleCrops: [], rowContextCrop: nil),
            AnswerReading(row: 1, day: 1, studentId: "p1", field: "attendance:d1", status: .clear, proposedValue: "excused", settledValue: "excused", confirmed: true, doubtReason: nil, circleCrops: [], rowContextCrop: nil),
            AnswerReading(row: 2, day: 1, studentId: "p2", field: "attendance:d1", status: .clear, proposedValue: "late", settledValue: "late", confirmed: true, doubtReason: nil, circleCrops: [], rowContextCrop: nil),
            AnswerReading(row: 3, day: 1, studentId: "p3", field: "attendance:d1", status: .clear, proposedValue: "absent", settledValue: "absent", confirmed: true, doubtReason: nil, circleCrops: [], rowContextCrop: nil),
            AnswerReading(row: 4, day: 1, studentId: "p_gone", field: "attendance:d1", status: .doubtful, proposedValue: nil, settledValue: nil, confirmed: false, doubtReason: .faint, circleCrops: [], rowContextCrop: nil),
            AnswerReading(row: 5, day: 1, studentId: "p5", field: "attendance:d1", status: .doubtful, proposedValue: "absent", settledValue: nil, confirmed: false, doubtReason: .multipleUnderlined, circleCrops: [], rowContextCrop: nil),
            AnswerReading(row: 6, day: 1, studentId: "p6", field: "attendance:d1", status: .unread, proposedValue: nil, settledValue: nil, confirmed: false, doubtReason: .unread, circleCrops: [], rowContextCrop: nil),
        ]
        session.putPage(PageReading(pageNumber: 1, answers: answers, takenProposed: [0: true, 1: true], handwritingCrops: [:], doubtfulRatio: 3.0 / 7.0, exceedsDoubtCutoff: true))

        let pupils = [
            ReviewPupil(id: "p0", name: "A"), ReviewPupil(id: "p1", name: "B"), ReviewPupil(id: "p2", name: "C"),
            ReviewPupil(id: "p3", name: "D"), ReviewPupil(id: "p5", name: "E"), ReviewPupil(id: "p6", name: "F"),
            ReviewPupil(id: "p_joined", name: "Joined"),
        ]
        let activeIds = pupils.map(\.id)
        let sessions = [
            ReviewSession(id: "d0", day: "Sun", state: "sent", landing: true, students: activeIds),
            ReviewSession(id: "d1", day: "Mon", state: "open", landing: false, students: activeIds),
        ]

        #expect(ReadingRules.pickInitialDayIndex(sessions: sessions, reading: session.current!) == 1)

        let initial = ReadingRules.buildDayReview(sessions: sessions, students: pupils, reading: session.current!, dayIndex: 1, joinedMarks: [:])!
        #expect(initial.clear.compactMap(\.answer.studentId) == ["p3", "p2", "p1", "p0"])
        #expect(initial.doubtful.compactMap(\.answer.studentId) == ["p5"])
        #expect(initial.unread.compactMap(\.answer.studentId) == ["p6"])
        #expect(initial.joined.map(\.id) == ["p_joined"])
        #expect(initial.remaining == 3)
        #expect(!ReadingRules.canSendDay(sessions: sessions, students: pupils, reading: session.current!, dayIndex: 1, joinedMarks: [:], takenConfirmed: true))

        var updated = ReadingRules.settleAnswer(session.current!, pageNumber: 1, row: 5, day: 1, value: "absent")
        updated = ReadingRules.settleAnswer(updated, pageNumber: 1, row: 6, day: 1, value: "present")
        session.replace(updated)
        #expect(!ReadingRules.canSendDay(sessions: sessions, students: pupils, reading: session.current!, dayIndex: 1, joinedMarks: [:], takenConfirmed: true))
        #expect(!ReadingRules.canSendDay(sessions: sessions, students: pupils, reading: session.current!, dayIndex: 1, joinedMarks: ["p_joined": "late"], takenConfirmed: false))
        #expect(ReadingRules.canSendDay(sessions: sessions, students: pupils, reading: session.current!, dayIndex: 1, joinedMarks: ["p_joined": "late"], takenConfirmed: true))

        let exceptions = ReadingRules.exceptionMarksForDay(sessions: sessions, reading: session.current!, dayIndex: 1, joinedMarks: ["p_joined": "late"])
        #expect(exceptions == ["p1": "excused", "p2": "late", "p3": "absent", "p5": "absent", "p_joined": "late"])

        session.start(sheetId: "s2", number: 413, kind: "attendance", layout: 1, totalPages: 1, nowMs: 2000)
        #expect(session.current?.sheetId == "s2")
        #expect(session.current?.pages.isEmpty == true)
        session.clear()
        #expect(session.current == nil)
    }

    @Test func sentryScrubberStripsReadingCropAndMarkPayload() throws {
        let cropMarker = "CROP-BASE64-GRAYSCALE-0xFFAA"
        let markMarker = "PUPIL-MARK-ABSENT-ZAKARIA"
        let event = Event(level: .error)
        let exception = Exception(value: "\(cropMarker) \(markMarker)", type: "SheetReaderError")
        exception.stacktrace = nil
        event.exceptions = [exception]
        event.message = SentryMessage(formatted: cropMarker)
        event.extra = ["row_context_crop": cropMarker, "answer_marks": markMarker]
        event.tags = ["school": "s1", "sheet_photo": cropMarker]
        let crumb = Breadcrumb(level: .info, category: "omr")
        crumb.message = markMarker
        event.breadcrumbs = [crumb]

        let scrubbed = try #require(TelemetryScrubber.scrub(event))
        let json = try JSONSerialization.data(withJSONObject: scrubbed.serialize())
        let flat = String(decoding: json, as: UTF8.self)
        #expect(!flat.contains(cropMarker))
        #expect(!flat.contains(markMarker))
        #expect(scrubbed.tags == ["school": "s1"])
    }

    @MainActor @Test func pileQueueSequentialSaveFailureIsolationAndAppCloseClearing() {
        let queue = PileQueue()
        func row(_ id: String, _ num: Int, _ name: String) -> PaperSheetRow {
            PaperSheetRow(
                id: id, number: num, name: name, teacher: "سعيد قدّور", when: "الثلاثاء",
                state: "returned", chip: .init(kind: "waiting", label: "بانتظار"),
                day: nil, kind: "attendance", layout: 1, pages: 1,
                replaced_by: nil, replaced_by_number: nil, replaced_on: nil
            )
        }
        let s1 = row("s1", 412, "الحضور · الثالثة أ")
        let s2 = row("s2", 413, "الحضور · الأولى ب")
        let s3 = row("s3", 414, "الحفظ · حلقة القرآن")
        let r1 = SheetReading(sheetId: "s1", number: 412, kind: "attendance", layout: 1, totalPages: 1, pages: [:], createdAtMs: 1000)
        let r2 = SheetReading(sheetId: "s2", number: 413, kind: "attendance", layout: 1, totalPages: 1, pages: [:], createdAtMs: 1000)

        queue.addOrUpdate(QueuedSheetReading(sheet: s1, reading: r1, pendingCount: 0, handwritingCount: 0, state: queue.stateFor(pendingCount: 0, handwritingCount: 0)))
        queue.addOrUpdate(QueuedSheetReading(sheet: s2, reading: r2, pendingCount: 2, handwritingCount: 0, state: queue.stateFor(pendingCount: 2, handwritingCount: 0)))
        queue.addOrUpdate(QueuedSheetReading(sheet: s3, reading: nil, pendingCount: 0, handwritingCount: 0, state: .ready))

        #expect(queue.readableItems.map(\.sheet.id) == ["s1", "s2"])
        #expect(queue.find("s1")?.state == .ready)
        #expect(queue.find("s2")?.state == .needsConfirm)
        #expect(queue.stateFor(pendingCount: 2, handwritingCount: 1) == .needsTyping)

        queue.markSaved("s1")
        #expect(queue.find("s1")?.state == .saved)
        #expect(queue.find("s1")?.reading == nil)
        #expect(queue.nextUnconfirmed(afterSheetId: "s1")?.sheet.id == "s2")

        let s4 = row("s4", 415, "الحضور · الثانية ج")
        let r4 = SheetReading(sheetId: "s4", number: 415, kind: "attendance", layout: 1, totalPages: 1, pages: [:], createdAtMs: 1000)
        queue.addOrUpdate(QueuedSheetReading(sheet: s4, reading: r4, pendingCount: 0, handwritingCount: 0, state: .ready))
        queue.markFailed("s2")
        #expect(queue.nextUnconfirmed(afterSheetId: "s1")?.sheet.id == "s4")

        queue.remove("s3")
        #expect(queue.find("s3") == nil)

        queue.clear()
        #expect(queue.items.isEmpty)
        #expect(queue.readableItems.isEmpty)
    }
}
