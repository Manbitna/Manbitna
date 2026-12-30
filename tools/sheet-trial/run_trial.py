#!/usr/bin/env python3
"""Offline FR-027 trial harness for 060 sheet photo reading.

Evaluates an external directory of >= 100 real teacher-filled sheets (outside the repository,
Law 18-07) using the production Swift OMR engine, reporting:
  - clear-answer accuracy (SC-001 target >= 99.0%)
  - doubtful rate (SC-003 target <= 5.0%)
  - latency median / p95 / max (SC-005 target <= 3000 ms)
  - 25% cutoff trigger count (FR-016)
  - optional cross-platform agreement against Android output (SC-007 target >= 99.5%)

Real teacher sheets must never be stored inside this repository. Pass --allow-synthetic only
when self-testing against the fictional repository fixtures in tests/fixtures/sheet-reading/.
"""
import argparse
import json
import os
import pathlib
import subprocess
import sys
import tempfile

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]


def ensure_outside_repo(target: pathlib.Path, allow_synthetic: bool) -> None:
    resolved = target.resolve()
    try:
        resolved.relative_to(REPO_ROOT)
        inside = True
    except ValueError:
        inside = False
    if inside and not allow_synthetic:
        sys.exit(
            f"REFUSED: {resolved} is inside the repository. "
            "Real teacher sheets (FR-027, Law 18-07) must stay outside the repo. "
            "Pass --allow-synthetic only for fictional fixtures."
        )


def build_swift_runner(td: pathlib.Path) -> pathlib.Path:
    models = (REPO_ROOT / "ios/Manbitna/Pages/Reading/ReadingModels.swift").read_text()
    models = models.replace("import Observation\n", "").replace("@Observable\n", "").replace("@MainActor\n", "")
    layout = (REPO_ROOT / "ios/Manbitna/Pages/Reading/LayoutSpec.swift").read_text()
    reader = (REPO_ROOT / "ios/Manbitna/Pages/Reading/SheetReader.swift").read_text()

    (td / "Models.swift").write_text("struct PaperSheetRow: Sendable { let id: String }\n" + models)
    (td / "LayoutSpec.swift").write_text(layout)
    (td / "SheetReader.swift").write_text(reader)
    (td / "main.swift").write_text(r'''
import CoreGraphics
import Foundation
import ImageIO

struct Manifest: Decodable {
    struct Entry: Decodable { let name: String; let image: String; let expected: String }
    let fixtures: [Entry]
}
struct Expected: Decodable {
    struct Answer: Decodable {
        let row: Int; let day: Int; let status: String
        let doubt_reason: String?; let proposed_value: String?
    }
    let day_count: Int; let pupil_count: Int; let page: Int?
    let expected_error: String?; let exceeds_doubt_cutoff: Bool?
    let answers: [Answer]?; let qr_corners: [[Double]]
}

func loadLuma(url: URL) throws -> LumaFrame {
    guard let src = CGImageSourceCreateWithURL(url as CFURL, nil),
          let cg = CGImageSourceCreateImageAtIndex(src, 0, nil)
    else { throw NSError(domain: "Trial", code: 1, userInfo: [NSLocalizedDescriptionKey: "cannot read \(url.path)"]) }
    let w = cg.width, h = cg.height
    var px = [UInt8](repeating: 0, count: w * h)
    guard let ctx = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0)
    else { throw NSError(domain: "Trial", code: 2) }
    ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
    return LumaFrame(width: w, height: h, y: px)
}

let args = CommandLine.arguments
let trialDir = URL(fileURLWithPath: args[1])
let specPath = URL(fileURLWithPath: args[2])
let dumpPath = args.count > 3 && !args[3].isEmpty ? args[3] : nil

let spec = try LayoutSpec.fromData(Data(contentsOf: specPath))
let manifestURL = trialDir.appendingPathComponent("manifest.json")
let entries: [Manifest.Entry]
if FileManager.default.fileExists(atPath: manifestURL.path) {
    entries = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: manifestURL)).fixtures
} else {
    let files = try FileManager.default.contentsOfDirectory(atPath: trialDir.path).sorted()
    entries = files.compactMap { name -> Manifest.Entry? in
        guard name.hasSuffix(".expected.json") else { return nil }
        let stem = String(name.dropLast(".expected.json".count))
        for ext in [".png", ".jpg", ".jpeg"] {
            if files.contains(stem + ext) {
                return Manifest.Entry(name: stem, image: stem + ext, expected: name)
            }
        }
        return nil
    }
}

var clearTotal = 0
var clearRight = 0
var doubtfulTotal = 0
var circleTotal = 0
var errorFrames = 0
var cutoffCount = 0
var latenciesMs: [Double] = []
var clearMap: [String: String] = [:]

for item in entries {
    let exp = try JSONDecoder().decode(Expected.self, from: Data(contentsOf: trialDir.appendingPathComponent(item.expected)))
    let frame = try loadLuma(url: trialDir.appendingPathComponent(item.image))
    let qr = exp.qr_corners.map { Point2D(x: $0[0], y: $0[1]) }

    let t0 = DispatchTime.now().uptimeNanoseconds
    let outcome = SheetReader.readAttendance(
        frame: frame, qrCorners: qr, spec: spec,
        dayCount: exp.day_count, pupilCount: exp.pupil_count,
        pageNumber: exp.page ?? 1, extractCrops: false
    )
    let elapsedMs = Double(DispatchTime.now().uptimeNanoseconds - t0) / 1_000_000.0
    latenciesMs.append(elapsedMs)

    if exp.expected_error != nil {
        errorFrames += 1
        continue
    }
    guard case .success(let page, _) = outcome else {
        errorFrames += 1
        continue
    }
    if page.exceedsDoubtCutoff { cutoffCount += 1 }
    var gt: [String: Expected.Answer] = [:]
    for a in exp.answers ?? [] { gt["\(a.row):\(a.day)"] = a }

    for a in page.answers {
        circleTotal += 1
        if a.status == .clear {
            clearTotal += 1
            let key = "\(item.name):\(a.row):\(a.day)"
            if let v = a.proposedValue { clearMap[key] = v }
            if let expectedAnswer = gt["\(a.row):\(a.day)"],
               expectedAnswer.status == "clear",
               expectedAnswer.proposed_value == a.proposedValue {
                clearRight += 1
            }
        } else {
            doubtfulTotal += 1
        }
    }
}

latenciesMs.sort()
let n = latenciesMs.count
let median = n == 0 ? 0.0 : latenciesMs[n / 2]
let p95 = n == 0 ? 0.0 : latenciesMs[min(n - 1, Int(Double(n) * 0.95))]
let maxMs = latenciesMs.last ?? 0.0
let acc = clearTotal == 0 ? 0.0 : Double(clearRight) * 100.0 / Double(clearTotal)
let doubtRate = circleTotal == 0 ? 0.0 : Double(doubtfulTotal) * 100.0 / Double(circleTotal)

print(String(format: "Trial sheets: %d (error/rejected frames: %d)", entries.count, errorFrames))
print(String(format: "Circles: %d | Clear: %d | Doubtful/Unread: %d", circleTotal, clearTotal, doubtfulTotal))
print(String(format: "SC-001 Clear accuracy: %.2f%% (target >= 99.0%%)", acc))
print(String(format: "SC-003 Doubtful rate:  %.2f%% (target <= 5.0%%)", doubtRate))
print(String(format: "SC-005 Latency ms:     median=%.1f p95=%.1f max=%.1f (target <= 3000)", median, p95, maxMs))
print(String(format: "FR-016 >25%% cutoff:    %d sheets", cutoffCount))

if let dumpPath {
    let data = try JSONSerialization.data(withJSONObject: clearMap, options: [.sortedKeys])
    try data.write(to: URL(fileURLWithPath: dumpPath))
}
''')
    binary = td / "trial_runner"
    subprocess.run(
        ["swiftc", "-O", "-module-cache-path", "/tmp/swift-modcache",
         str(td / "Models.swift"), str(td / "LayoutSpec.swift"), str(td / "SheetReader.swift"), str(td / "main.swift"),
         "-o", str(binary)],
        check=True, env=os.environ.copy()
    )
    return binary


def compare_agreement(mine_path: pathlib.Path, other_path: pathlib.Path) -> None:
    mine = json.loads(mine_path.read_text())
    other = json.loads(other_path.read_text())
    keys = sorted(set(mine) | set(other))
    if not keys:
        print("SC-007 Agreement: no comparable clear answers")
        return
    same = sum(1 for k in keys if mine.get(k) == other.get(k))
    pct = same * 100.0 / len(keys)
    print(f"SC-007 Cross-platform agreement: {same}/{len(keys)} ({pct:.2f}%, target >= 99.5%)")


def main() -> None:
    ap = argparse.ArgumentParser(description="Offline FR-027 sheet-photo reading trial harness")
    ap.add_argument("--dir", required=True, type=pathlib.Path, help="External directory containing sheet images and expected JSON")
    ap.add_argument("--allow-synthetic", action="store_true", help="Allow running against fictional repo fixtures")
    ap.add_argument("--dump-json", type=pathlib.Path, help="Write per-circle clear answers JSON (no images or names)")
    ap.add_argument("--compare-json", type=pathlib.Path, help="Compare clear answers JSON against Android output (SC-007)")
    args = ap.parse_args()

    ensure_outside_repo(args.dir, args.allow_synthetic)
    if not args.dir.is_dir():
        sys.exit(f"Directory not found: {args.dir}")

    spec = REPO_ROOT / "specs/060-sheet-photo-reading/contracts/layout_v1.json"
    with tempfile.TemporaryDirectory() as td:
        td_path = pathlib.Path(td)
        binary = build_swift_runner(td_path)
        dump = str(args.dump_json.resolve()) if args.dump_json else ""
        if args.compare_json and not dump:
            dump = str((td_path / "mine.json").resolve())
        subprocess.run([str(binary), str(args.dir.resolve()), str(spec), dump], check=True)
        if args.compare_json:
            compare_agreement(pathlib.Path(dump), args.compare_json)


if __name__ == "__main__":
    main()
