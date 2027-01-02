import Foundation
import Testing
@testable import Manbitna

/// 068 FR-010: the print sheet steps whole weeks. Same rows as Android `paper/PrintDayTest.kt`.
@Suite struct PaperPrintDayTests {
    @Test func stepsWholeWeeksBothWays() throws {
        let today = try #require(Calendar(identifier: .gregorian).date(from: DateComponents(year: 2027, month: 1, day: 1, hour: 12)))
        #expect(paperPrintDay(weeks: 0, from: today) == "2027-01-01")
        #expect(paperPrintDay(weeks: -1, from: today) == "2026-12-25")
        #expect(paperPrintDay(weeks: 2, from: today) == "2027-01-15")
    }
}
