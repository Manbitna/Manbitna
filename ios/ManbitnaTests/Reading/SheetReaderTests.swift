import CoreGraphics
import Foundation
import ImageIO
import XCTest
@testable import Manbitna

final class SheetReaderTests: XCTestCase {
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
        else { throw NSError(domain: "SheetReaderTests", code: 1, userInfo: [NSLocalizedDescriptionKey: "Cannot load \(url.path)"]) }
        let w = cg.width
        let h = cg.height
        var pixels = [UInt8](repeating: 0, count: w * h)
        let space = CGColorSpaceCreateDeviceGray()
        guard let ctx = CGContext(data: &pixels, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w, space: space, bitmapInfo: 0)
        else { throw NSError(domain: "SheetReaderTests", code: 2) }
        ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
        return LumaFrame(width: w, height: h, y: pixels)
    }

    private struct Manifest: Decodable {
        struct Entry: Decodable { let name: String; let image: String; let expected: String }
        let fixtures: [Entry]
    }

    private struct Expected: Decodable {
        struct Answer: Decodable {
            let row: Int; let day: Int; let status: String
            let doubt_reason: String?; let proposed_value: String?
        }
        let day_count: Int
        let pupil_count: Int
        let page: Int?
        let expected_error: String?
        let exceeds_doubt_cutoff: Bool?
        let taken: [String: Bool]?
        let answers: [Answer]?
        let qr_corners: [[Double]]
    }

    func testReadsAllThirteenSharedFixturesMatchingGroundTruth() throws {
        let fixturesDir = repoRoot().appendingPathComponent("tests/fixtures/sheet-reading")
        let spec = try loadSpec()
        let manifest = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: fixturesDir.appendingPathComponent("manifest.json")))
        XCTAssertEqual(manifest.fixtures.count, 13)

        for item in manifest.fixtures {
            let exp = try JSONDecoder().decode(Expected.self, from: Data(contentsOf: fixturesDir.appendingPathComponent(item.expected)))
            let frame = try loadLuma(url: fixturesDir.appendingPathComponent(item.image))
            let qrCorners = exp.qr_corners.map { Point2D(x: $0[0], y: $0[1]) }
            let outcome = SheetReader.readAttendance(
                frame: frame, qrCorners: qrCorners, spec: spec,
                dayCount: exp.day_count, pupilCount: exp.pupil_count, pageNumber: exp.page ?? 1
            )

            if let err = exp.expected_error {
                switch outcome {
                case .failure(let got): XCTAssertEqual(got.rawValue, err, "fixture \(item.name)")
                case .success: XCTFail("fixture \(item.name) expected error \(err)")
                }
                continue
            }

            guard case .success(let page, _) = outcome else {
                XCTFail("fixture \(item.name) expected success, got \(outcome)")
                continue
            }
            XCTAssertEqual(page.exceedsDoubtCutoff, exp.exceeds_doubt_cutoff, "cutoff \(item.name)")
            if let taken = exp.taken {
                for (k, v) in taken {
                    XCTAssertEqual(page.takenProposed[Int(k)!], v, "taken \(item.name) day \(k)")
                }
            }
            let expectedAnswers = exp.answers ?? []
            XCTAssertEqual(page.answers.count, expectedAnswers.count, "answer count \(item.name)")
            var byKey: [String: AnswerReading] = [:]
            for a in page.answers { byKey["\(a.row):\(a.day)"] = a }
            for ae in expectedAnswers {
                guard let got = byKey["\(ae.row):\(ae.day)"] else {
                    XCTFail("missing (\(ae.row),\(ae.day)) in \(item.name)"); continue
                }
                XCTAssertEqual(got.status.rawValue, ae.status, "\(item.name) (\(ae.row),\(ae.day)) status")
                XCTAssertEqual(got.doubtReason?.rawValue, ae.doubt_reason, "\(item.name) (\(ae.row),\(ae.day)) reason")
                XCTAssertEqual(got.proposedValue, ae.proposed_value, "\(item.name) (\(ae.row),\(ae.day)) proposed")
                if ae.status == "doubtful" {
                    XCTAssertEqual(got.circleCrops.count, 3, "\(item.name) crops")
                    XCTAssertNotNil(got.rowContextCrop, "\(item.name) zoom crop")
                }
            }
        }
    }

    @MainActor func testRulesBlockSendMergeOnlyUnreadAndClearSession() {
        let session = SheetReadingSession()
        session.start(sheetId: "s1", number: 412, kind: "attendance", layout: 1, totalPages: 1, nowMs: 1000)
        let a0 = AnswerReading(
            row: 0, day: 0, studentId: "p0", field: "attendance:d0",
            status: .unread, proposedValue: nil, settledValue: nil, confirmed: false,
            doubtReason: .unread, circleCrops: [], rowContextCrop: nil
        )
        let a1 = AnswerReading(
            row: 1, day: 0, studentId: "p1", field: "attendance:d0",
            status: .clear, proposedValue: "absent", settledValue: "late", confirmed: true,
            doubtReason: nil, circleCrops: [], rowContextCrop: nil
        )
        session.putPage(PageReading(pageNumber: 1, answers: [a0, a1], takenProposed: [0: true], handwritingCrops: [:], doubtfulRatio: 0.5, exceedsDoubtCutoff: true))

        XCTAssertFalse(ReadingRules.canSend(session.current!, dayIndex: 0, takenConfirmed: true))
        var fresh0 = a0
        fresh0.status = .clear; fresh0.proposedValue = "present"; fresh0.settledValue = "present"; fresh0.confirmed = true; fresh0.doubtReason = nil
        var fresh1 = a1
        fresh1.proposedValue = "present"; fresh1.settledValue = "present"
        session.putPage(PageReading(pageNumber: 1, answers: [fresh0, fresh1], takenProposed: [0: true], handwritingCrops: [:], doubtfulRatio: 0.0, exceedsDoubtCutoff: false), mergeUnreadOnly: true)

        let merged = session.current!.pages[1]!.answers
        XCTAssertEqual(merged[0].settledValue, "present")
        XCTAssertEqual(merged[1].settledValue, "late")
        XCTAssertFalse(ReadingRules.canSend(session.current!, dayIndex: 0, takenConfirmed: false))
        XCTAssertTrue(ReadingRules.canSend(session.current!, dayIndex: 0, takenConfirmed: true))

        session.clear()
        XCTAssertNil(session.current)
    }

    /// Optional FR-027 trial hook: runs only when `MANBITNA_TRIAL_DIR` points to an external sheet directory.
    func testOptionalExternalTrialDirectory() throws {
        guard let dirPath = ProcessInfo.processInfo.environment["MANBITNA_TRIAL_DIR"], !dirPath.isEmpty else { return }
        let trialDir = URL(fileURLWithPath: dirPath)
        let spec = try loadSpec()
        let manifestURL = trialDir.appendingPathComponent("manifest.json")
        let entries = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: manifestURL)).fixtures
        var clearTotal = 0
        var clearRight = 0
        var doubtfulTotal = 0
        var circleTotal = 0
        var clearMap: [String: String] = [:]
        for item in entries {
            let exp = try JSONDecoder().decode(Expected.self, from: Data(contentsOf: trialDir.appendingPathComponent(item.expected)))
            let frame = try loadLuma(url: trialDir.appendingPathComponent(item.image))
            let qr = exp.qr_corners.map { Point2D(x: $0[0], y: $0[1]) }
            let outcome = SheetReader.readAttendance(
                frame: frame, qrCorners: qr, spec: spec,
                dayCount: exp.day_count, pupilCount: exp.pupil_count, pageNumber: exp.page ?? 1, extractCrops: false
            )
            if exp.expected_error != nil { continue }
            guard case .success(let page, _) = outcome else { continue }
            var gt: [String: String?] = [:]
            for a in exp.answers ?? [] { gt["\(a.row):\(a.day)"] = a.proposed_value }
            for a in page.answers {
                circleTotal += 1
                if a.status == .clear {
                    clearTotal += 1
                    if let v = a.proposedValue { clearMap["\(item.name):\(a.row):\(a.day)"] = v }
                    if gt["\(a.row):\(a.day)"] == a.proposedValue { clearRight += 1 }
                } else {
                    doubtfulTotal += 1
                }
            }
        }
        if let outPath = ProcessInfo.processInfo.environment["MANBITNA_TRIAL_OUT"], !outPath.isEmpty {
            let data = try JSONSerialization.data(withJSONObject: clearMap, options: [.sortedKeys])
            try data.write(to: URL(fileURLWithPath: outPath))
        }
        let acc = clearTotal == 0 ? 0.0 : Double(clearRight) * 100.0 / Double(clearTotal)
        let doubt = circleTotal == 0 ? 0.0 : Double(doubtfulTotal) * 100.0 / Double(circleTotal)
        print(String(format: "FR-027 iOS trial: sheets=%d circles=%d clear=%d acc=%.2f%% doubtful=%.2f%%", entries.count, circleTotal, clearTotal, acc, doubt))
    }

    private struct MemoExpected: Decodable {
        struct Answer: Decodable {
            let row: Int; let field: String; let status: String
            let doubt_reason: String?; let proposed_value: String?
        }
        let kind: String; let pupil_count: Int; let page: Int
        let answers: [Answer]; let handwriting_keys: [String]; let qr_corners: [[Double]]
    }

    func testReadsRecitationAndStartFixturesWithHandwritingCropsAndEmptyHandwrittenFields() throws {
        let fixturesDir = repoRoot().appendingPathComponent("tests/fixtures/sheet-reading")
        let spec = try loadSpec()
        let manifest = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: fixturesDir.appendingPathComponent("memo_manifest.json")))
        XCTAssertEqual(manifest.fixtures.count, 3)

        for item in manifest.fixtures {
            let exp = try JSONDecoder().decode(MemoExpected.self, from: Data(contentsOf: fixturesDir.appendingPathComponent(item.expected)))
            let frame = try loadLuma(url: fixturesDir.appendingPathComponent(item.image))
            let qr = exp.qr_corners.map { Point2D(x: $0[0], y: $0[1]) }
            let studentIds = (0..<exp.pupil_count).map { "p\($0)" }
            let outcome = exp.kind == "start"
                ? SheetReader.readStart(frame: frame, qrCorners: qr, spec: spec, pupilCount: exp.pupil_count, pageNumber: exp.page, printedStudents: studentIds)
                : SheetReader.readRecitation(frame: frame, qrCorners: qr, spec: spec, pupilCount: exp.pupil_count, pageNumber: exp.page, printedStudents: studentIds)
            guard case .success(let page, _) = outcome else {
                XCTFail("fixture \(item.name) expected success, got \(outcome)")
                continue
            }
            var byKey: [String: AnswerReading] = [:]
            for a in page.answers { byKey["\(a.row):\(a.field)"] = a }
            for ae in exp.answers {
                guard let got = byKey["\(ae.row):\(ae.field)"] else {
                    XCTFail("missing (\(ae.row),\(ae.field)) in \(item.name)"); continue
                }
                XCTAssertEqual(got.status.rawValue, ae.status, "\(item.name) status")
                XCTAssertEqual(got.doubtReason?.rawValue, ae.doubt_reason, "\(item.name) reason")
                XCTAssertEqual(got.proposedValue, ae.proposed_value, "\(item.name) proposed")
            }
            XCTAssertEqual(Set(page.handwritingCrops.keys).sorted(), exp.handwriting_keys.sorted(), "\(item.name) handwriting crops")

            let reading = SheetReading(sheetId: "s1", number: 415, kind: exp.kind, layout: 1, totalPages: 1, pages: [1: page], createdAtMs: 1000)
            let prefill = ReadingRules.buildMemoPrefill(reading: reading, owedByStudentId: ["p0": 10, "p1": 10], isStart: exp.kind == "start")
            for fields in prefill.values {
                XCTAssertNil(fields["size"])
                XCTAssertNil(fields["surah"])
                XCTAssertNil(fields["verse"])
                XCTAssertNil(fields["other_passage"])
            }
        }
    }

    func testReadsExtrasFixturesWithHandwritingCropsAndPrefill() throws {
        let fixturesDir = repoRoot().appendingPathComponent("tests/fixtures/sheet-reading")
        let spec = try loadSpec()
        let manifest = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: fixturesDir.appendingPathComponent("extras_manifest.json")))
        XCTAssertEqual(manifest.fixtures.count, 3)

        for item in manifest.fixtures {
            let exp = try JSONDecoder().decode(MemoExpected.self, from: Data(contentsOf: fixturesDir.appendingPathComponent(item.expected)))
            let frame = try loadLuma(url: fixturesDir.appendingPathComponent(item.image))
            let qr = exp.qr_corners.map { Point2D(x: $0[0], y: $0[1]) }
            let studentIds = (0..<exp.pupil_count).map { "p\($0)" }
            let outcome: ReadOutcome
            switch exp.kind {
            case "exercises":
                outcome = SheetReader.readExercises(frame: frame, qrCorners: qr, spec: spec, pupilCount: exp.pupil_count, pageNumber: exp.page, printedStudents: studentIds)
            case "term":
                outcome = SheetReader.readTerm(frame: frame, qrCorners: qr, spec: spec, pupilCount: exp.pupil_count, pageNumber: exp.page, printedStudents: studentIds)
            default:
                outcome = SheetReader.readAvailability(frame: frame, qrCorners: qr, spec: spec, pageNumber: exp.page)
            }
            guard case .success(let page, _) = outcome else {
                XCTFail("fixture \(item.name) expected success, got \(outcome)")
                continue
            }
            var byKey: [String: AnswerReading] = [:]
            for a in page.answers { byKey["\(a.row):\(a.field)"] = a }
            for ae in exp.answers {
                guard let got = byKey["\(ae.row):\(ae.field)"] else {
                    XCTFail("missing (\(ae.row),\(ae.field)) in \(item.name)"); continue
                }
                XCTAssertEqual(got.status.rawValue, ae.status, "\(item.name) status")
                XCTAssertEqual(got.doubtReason?.rawValue, ae.doubt_reason, "\(item.name) reason")
                XCTAssertEqual(got.proposedValue, ae.proposed_value, "\(item.name) proposed")
            }
            XCTAssertEqual(Set(page.handwritingCrops.keys).sorted(), exp.handwriting_keys.sorted(), "\(item.name) handwriting crops")

            let reading = SheetReading(sheetId: "s1", number: 416, kind: exp.kind, layout: 1, totalPages: 1, pages: [1: page], createdAtMs: 1000)
            switch exp.kind {
            case "exercises":
                let pre = ReadingRules.buildExercisesPrefill(reading: reading, exerciseIds: ["e0", "e1", "e2", "e3", "e4"])
                XCTAssertEqual(pre["p0"], Set(["e0", "e2"]))
                XCTAssertNil(pre["p2"]) // faint mark must not prefill
            case "term":
                let (choices, back) = ReadingRules.buildTermPrefill(reading: reading)
                XCTAssertEqual(choices["p0"], Set([0, 3, 6]))
                XCTAssertEqual(back, Set(["p1"]))
            case "availability":
                let slots = ReadingRules.buildAvailabilityPrefill(reading: reading)
                XCTAssertTrue(slots.contains { $0.weekday == 7 && $0.hour == 8 })
                XCTAssertTrue(slots.contains { $0.weekday == 1 && $0.hour == 14 })
                XCTAssertFalse(slots.contains { $0.weekday == 2 && $0.hour == 10 })
            default: break
            }
        }
    }
}
