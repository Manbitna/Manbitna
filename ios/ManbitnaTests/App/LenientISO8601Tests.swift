import Foundation
import Testing
@testable import Manbitna

struct LenientISO8601Tests {
    @Test func acceptsBothServerTimestampShapes() throws {
        let t = LenientISO8601()
        let a = try t.decode("2026-12-05T08:00:00.123+00:00")
        let b = try t.decode("2026-12-05T08:00:00Z")
        #expect(abs(a.timeIntervalSince(b) - 0.123) < 0.001)
        #expect(throws: (any Error).self) { try t.decode("05/12/2026") }
    }
}
