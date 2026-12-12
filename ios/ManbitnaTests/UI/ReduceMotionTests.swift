import Foundation
import Testing

/// Reduce Motion (017 FR-041): every file of the app that starts an animation or a moving transition reads the
/// setting, so no motion runs when the person turned it off. A new animation in a file that does not read it fails here.
@Suite struct ReduceMotionTests {
    @Test func everyFileThatAnimatesReadsReduceMotion() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Manbitna")
        let files = try #require(FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil))
        var offenders: [String] = []
        for case let url as URL in files where url.pathExtension == "swift" {
            let text = try String(contentsOf: url, encoding: .utf8)
            let moves = text.contains("withAnimation(") || text.contains(".animation(") || text.contains(".move(edge")
            // `Tokens.swift` defines the motion tokens; it starts none.
            if moves, !text.contains("accessibilityReduceMotion"), url.lastPathComponent != "Tokens.swift" {
                offenders.append(url.lastPathComponent)
            }
        }
        #expect(offenders.isEmpty, "animation without Reduce Motion: \(offenders)")
    }
}
